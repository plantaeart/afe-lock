package io.github.plantaeart.afelock

import android.content.Intent
import android.os.Bundle
import android.view.View
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    Watch.start(this)
    super.onCreate(savedInstanceState)
    // Android draws apps under its bars: the screens stay between them and above the keyboard.
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
    picture(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    picture(intent)
  }

  /** A debug build shows a made-up screen asked for by name, to be pictured. */
  private fun picture(intent: Intent) {
    if (!BuildConfig.DEBUG) return
    val name = intent.getStringExtra("picture") ?: return
    Core.call(JSONObject().put("op", "picture").put("name", name).toString())
  }

  override fun onResume() {
    super.onResume()
    Watch.permissions()
  }
}
