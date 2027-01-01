
// IngUn: printing on Android with the phone's own print screen.
//
// Android's WebView has no window.print(), so the page asks through
// window.IngUnAndroidPrint (added in MainActivity). The print screen lets the user pick
// a printer, or "Save as PDF" and then where to save the file. What prints is the
// page's print stylesheet, the same as on a computer.
//
// The build puts this file next to MainActivity.kt, after its package line.

import android.app.Activity
import android.content.Context
import android.print.PrintAttributes
import android.print.PrintManager
import android.webkit.JavascriptInterface
import android.webkit.WebView

class IngUnPrintBridge(private val activity: Activity, private val webView: WebView) {
  /** Opens the print screen for the page. `title` names the print job and the PDF. */
  @JavascriptInterface
  fun print(title: String, landscape: Boolean) {
    val name = title.trim().take(120).ifEmpty { "IngUn" }
    activity.runOnUiThread {
      val manager = activity.getSystemService(Context.PRINT_SERVICE) as? PrintManager ?: return@runOnUiThread
      val media = if (landscape) PrintAttributes.MediaSize.ISO_A4.asLandscape() else PrintAttributes.MediaSize.ISO_A4
      val attributes = PrintAttributes.Builder().setMediaSize(media).build()
      manager.print(name, webView.createPrintDocumentAdapter(name), attributes)
    }
  }
}
