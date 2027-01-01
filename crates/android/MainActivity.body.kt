
import android.os.Bundle
import android.view.View
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

// IngUn: Android 15+ always draws apps under the status and navigation bars,
// and the Android WebView does not report those areas to CSS. Pad the content
// view by the system bar, cutout and keyboard sizes so nothing sits under them.
class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { v, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  // IngUn: fonts shared by IngUn Office (IngUnFonts.kt) and printing (IngUnPrint.kt).
  // Added before the page loads.
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(IngUnFontsBridge(this), "IngUnAndroidFonts")
    // Printing and "Save as PDF" through the phone's print screen (IngUnPrint.kt).
    webView.addJavascriptInterface(IngUnPrintBridge(this, webView), "IngUnAndroidPrint")
    // IngUn Office installs the other apps' updates (IngUnUpdate.kt).
    if (packageName.endsWith(".office")) {
      webView.addJavascriptInterface(IngUnUpdateBridge(this), "IngUnAndroidUpdate")
    }
  }
}
