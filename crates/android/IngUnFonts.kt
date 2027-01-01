
// IngUn: fonts imported in IngUn Office on Android, shared with Kean, Kid and Kui.
//
// Android keeps each app's files to itself, so IngUn Office keeps the fonts in its
// own storage and lends them, read-only, through IngUnFontProvider. Only the three
// IngUn apps may read them: the provider checks the calling package, which Android
// itself vouches for. The page of each app reaches this through
// window.IngUnAndroidFonts (added in MainActivity), which answers in JSON.
//
// The build puts this file next to MainActivity.kt, after its package line.

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.util.Base64
import android.webkit.JavascriptInterface
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileNotFoundException

object IngUnFontStore {
  const val OFFICE = "com.ingunsofttech.office"
  const val AUTHORITY = "com.ingunsofttech.office.fonts"
  val READERS = setOf("com.ingunsofttech.kean", "com.ingunsofttech.kid", "com.ingunsofttech.kui")
  const val MAX_BYTES = 40L * 1024 * 1024
  private val EXTENSION = Regex("(?i)\\.(ttf|otf|ttc|woff|woff2)$")

  fun dir(c: Context): File = File(c.filesDir, "shared-fonts").apply { mkdirs() }

  fun validName(name: String): Boolean =
    name.isNotBlank() && name.length <= 200 && !name.startsWith(".") &&
      name.none { it == '/' || it == '\\' || it.code < 32 } && EXTENSION.containsMatchIn(name)

  fun files(c: Context): List<File> =
    (dir(c).listFiles() ?: emptyArray()).filter { it.isFile && validName(it.name) }.sortedBy { it.name.lowercase() }

  /** The same signatures as ingun-core's fonts.rs: TrueType, OpenType, collections, WOFF. */
  fun isFont(b: ByteArray): Boolean {
    if (b.size < 12) return false
    val m = ((b[0].toInt() and 255) shl 24) or ((b[1].toInt() and 255) shl 16) or
      ((b[2].toInt() and 255) shl 8) or (b[3].toInt() and 255)
    return m == 0x00010000 || m == 0x4F54544F || m == 0x74727565 || m == 0x74746366 ||
      m == 0x774F4646 || m == 0x774F4632
  }

  private fun extensionFor(b: ByteArray): String = when (String(b, 0, 4, Charsets.ISO_8859_1)) {
    "OTTO" -> "otf"
    "ttcf" -> "ttc"
    "wOFF" -> "woff"
    "wOF2" -> "woff2"
    else -> "ttf"
  }

  /** Stores a font under a free name, or returns the name of the same file already there. */
  fun add(c: Context, wanted: String, bytes: ByteArray): File {
    require(bytes.size <= MAX_BYTES) { "ไฟล์ใหญ่เกิน 40 MB" }
    require(isFont(bytes)) { "ไม่ใช่ไฟล์แบบอักษร" }
    var base = wanted.substringAfterLast('/').substringAfterLast('\\').trim()
      .filter { it.code >= 32 }.trimStart('.')
    if (!EXTENSION.containsMatchIn(base)) base = "${base.ifBlank { "font" }}.${extensionFor(bytes)}"
    if (base.length > 200) base = base.takeLast(200)
    val stem = base.substringBeforeLast('.')
    val ext = base.substringAfterLast('.')
    val folder = dir(c)
    var name = base
    var n = 2
    while (true) {
      val f = File(folder, name)
      if (!f.exists()) break
      if (f.length() == bytes.size.toLong() && f.readBytes().contentEquals(bytes)) return f
      name = "$stem-$n.$ext"
      n++
    }
    val tmp = File(folder, ".incoming-$name")
    tmp.writeBytes(bytes)
    val dest = File(folder, name)
    if (!tmp.renameTo(dest)) {
      tmp.delete()
      throw IllegalStateException("บันทึกไฟล์ไม่ได้")
    }
    return dest
  }
}

/** Lends IngUn Office's fonts, read-only, to IngUn Kean, Kid and Kui. */
class IngUnFontProvider : ContentProvider() {
  override fun onCreate(): Boolean = true

  private fun checkCaller() {
    val caller = callingPackage
    if (caller == null || (caller !in IngUnFontStore.READERS && caller != context?.packageName)) {
      throw SecurityException("Only the IngUn apps can read these fonts")
    }
  }

  override fun query(
    uri: Uri, projection: Array<out String>?, selection: String?,
    selectionArgs: Array<out String>?, sortOrder: String?
  ): Cursor {
    checkCaller()
    val cursor = MatrixCursor(arrayOf("file", "size"))
    val c = context ?: return cursor
    for (f in IngUnFontStore.files(c)) cursor.addRow(arrayOf<Any>(f.name, f.length()))
    return cursor
  }

  override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
    checkCaller()
    if (mode != "r") throw SecurityException("These fonts are read-only")
    val name = uri.lastPathSegment ?: throw FileNotFoundException()
    val c = context ?: throw FileNotFoundException()
    if (!IngUnFontStore.validName(name)) throw FileNotFoundException()
    val f = File(IngUnFontStore.dir(c), name)
    if (!f.isFile) throw FileNotFoundException()
    return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
  }

  override fun getType(uri: Uri): String = "application/octet-stream"
  override fun insert(uri: Uri, values: ContentValues?): Uri? = throw UnsupportedOperationException()
  override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?): Int =
    throw UnsupportedOperationException()
  override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?): Int =
    throw UnsupportedOperationException()
}

/** What the app's page sees as window.IngUnAndroidFonts. Every answer is JSON. */
class IngUnFontsBridge(context: Context) {
  private val c = context.applicationContext
  private val own = c.packageName == IngUnFontStore.OFFICE
  private val base = Uri.parse("content://${IngUnFontStore.AUTHORITY}/fonts")

  private fun error(e: Throwable) = JSONObject().put("error", e.message ?: e.javaClass.simpleName).toString()

  @JavascriptInterface
  fun list(): String = try {
    val out = JSONArray()
    if (own) {
      for (f in IngUnFontStore.files(c)) out.put(JSONObject().put("file", f.name).put("size", f.length()))
    } else {
      c.contentResolver.query(base, null, null, null, null)?.use { cur ->
        while (cur.moveToNext()) {
          val name = cur.getString(0)
          if (IngUnFontStore.validName(name)) out.put(JSONObject().put("file", name).put("size", cur.getLong(1)))
        }
      }
    }
    out.toString()
  } catch (e: Exception) {
    // IngUn Office is not installed, or is an older version without shared fonts.
    "[]"
  }

  @JavascriptInterface
  fun read(file: String): String = try {
    require(IngUnFontStore.validName(file)) { "ชื่อไฟล์ไม่ถูกต้อง" }
    val bytes = if (own) {
      File(IngUnFontStore.dir(c), file).readBytes()
    } else {
      val uri = base.buildUpon().appendPath(file).build()
      c.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: throw FileNotFoundException(file)
    }
    require(bytes.size <= IngUnFontStore.MAX_BYTES && IngUnFontStore.isFont(bytes)) { "ไม่ใช่ไฟล์แบบอักษร" }
    JSONObject().put("data", Base64.encodeToString(bytes, Base64.NO_WRAP)).toString()
  } catch (e: Exception) {
    error(e)
  }

  @JavascriptInterface
  fun add(name: String, dataB64: String): String = try {
    check(own) { "นำเข้าได้ในแอป IngUn Office" }
    val f = IngUnFontStore.add(c, name, Base64.decode(dataB64, Base64.DEFAULT))
    JSONObject().put("file", f.name).put("size", f.length()).toString()
  } catch (e: Exception) {
    error(e)
  }

  @JavascriptInterface
  fun remove(file: String): String = try {
    check(own) { "ลบได้ในแอป IngUn Office" }
    require(IngUnFontStore.validName(file)) { "ชื่อไฟล์ไม่ถูกต้อง" }
    val f = File(IngUnFontStore.dir(c), file)
    if (f.exists() && !f.delete()) throw IllegalStateException("ลบไฟล์ไม่ได้")
    "{}"
  } catch (e: Exception) {
    error(e)
  }
}
