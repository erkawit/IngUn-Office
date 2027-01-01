
// IngUn: IngUn Office updates the IngUn apps on Android.
//
// IngUn Office downloads each app's new APK from the project's own GitHub releases
// (crates/ingun-office-app/src-tauri/src/updater.rs checks its size and SHA-256), then
// hands it to Android's own installer here. Android always asks the user to tap Install,
// and the first time to allow IngUn Office to install apps; no app can skip that. The
// page reaches this through window.IngUnAndroidUpdate (added in MainActivity for IngUn
// Office only), which answers in JSON.
//
// The build puts this file next to MainActivity.kt, after its package line.

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.JavascriptInterface
import androidx.core.content.FileProvider
import java.io.File
import org.json.JSONObject

class IngUnUpdateBridge(private val activity: Activity) {
  private val packages = listOf("kean", "kid", "kui", "office")

  /** Installed version of each IngUn app: {"kean": "0.1.8", ...}. */
  @JavascriptInterface
  fun installed(): String {
    val out = JSONObject()
    for (id in packages) {
      try {
        val info = activity.packageManager.getPackageInfo("com.ingunsofttech.$id", 0)
        out.put(id, info.versionName ?: "")
      } catch (_: Exception) {
        // not installed
      }
    }
    return out.toString()
  }

  /** Opens Android's installer for a downloaded IngUn APK. */
  @JavascriptInterface
  fun install(path: String): String {
    return try {
      val cache = File(activity.cacheDir, "updates").apply { mkdirs() }
      var apk = File(path).canonicalFile
      if (!apk.name.startsWith("IngUn-") || !apk.name.endsWith(".apk") || !apk.isFile) {
        return JSONObject().put("error", "ไม่ใช่ไฟล์อัปเดตของ IngUn").toString()
      }
      // The installer reads the file through our FileProvider, which serves only
      // cache/updates; copy it there if the download was kept elsewhere.
      if (apk.parentFile?.canonicalPath != cache.canonicalPath) {
        val copy = File(cache, apk.name)
        apk.copyTo(copy, overwrite = true)
        apk = copy
      }
      if (Build.VERSION.SDK_INT >= 26 && !activity.packageManager.canRequestPackageInstalls()) {
        activity.runOnUiThread {
          activity.startActivity(
            Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${activity.packageName}"))
          )
        }
        return JSONObject().put("needs_permission", true).toString()
      }
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.updates", apk)
      val intent = Intent(Intent.ACTION_VIEW)
        .setDataAndType(uri, "application/vnd.android.package-archive")
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
      activity.runOnUiThread { activity.startActivity(intent) }
      JSONObject().put("ok", true).toString()
    } catch (e: Exception) {
      JSONObject().put("error", e.message ?: e.toString()).toString()
    }
  }
}
