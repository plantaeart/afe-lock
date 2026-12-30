package io.github.plantaeart.afelock

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.Looper
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.activity.OnBackPressedCallback
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import app.tauri.gpui.GpuiView
import org.json.JSONObject

class MainActivity : TauriActivity() {
  /** The screens' view; a screen made again after the last was destroyed has a new one. */
  private val screens: GpuiView?
    get() = findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as? GpuiView

  /**
   * Since Android 16, Back is no longer a key press: it is handed to the view as one, which
   * steps back in the screens or leaves the app, and never destroys them.
   */
  private val back = object : OnBackPressedCallback(true) {
    override fun handleOnBackPressed() {
      val view = screens ?: run {
        moveTaskToBack(true)
        return
      }
      // Said here: the screens may ask for it before there is a view to tell.
      view.setBackEnabled(true)
      val released = KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_BACK)
      view.onKeyUp(released.keyCode, released)
    }
  }

  /**
   * A Back key is also handed to `back` by Android: the view must not get it too, or one press
   * would step back twice.
   */
  @SuppressLint("GestureBackNavigation")
  override fun dispatchKeyEvent(event: KeyEvent): Boolean =
    if (event.keyCode == KeyEvent.KEYCODE_BACK) {
      event.dispatch(this, window.decorView.keyDispatcherState, this)
    } else {
      super.dispatchKeyEvent(event)
    }

  /** Whether the screens were told they are in front. */
  private var told = false

  /**
   * The host says so at resume, which on a first start comes before there is a window to hear
   * it: a selection stays unpainted until the app is left once. Said again at the first touch.
   */
  override fun dispatchTouchEvent(event: MotionEvent): Boolean {
    if (!told) {
      told = true
      screens?.lifecycle(GpuiView.LIFECYCLE_ACTIVE)
    }
    return super.dispatchTouchEvent(event)
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // Right after an update Android can replace this screen with a new one at once. The
    // libraries talk to the screen with the lowest number (wry's `first_activity_id`, read
    // from this extra by WryActivity): numbered downwards, that is always the newest one.
    intent.putExtra("__wryActivityId", (-SystemClock.uptimeMillis()).toInt())
    Watch.start(this)
    super.onCreate(savedInstanceState)
    askNotifications()
    // The app is set up once Android has nothing more waiting, a replaced screen included.
    Looper.myQueue().addIdleHandler {
      Core.call(JSONObject().put("op", "settled").toString())
      false
    }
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
    asked(intent)
  }

  /** Android 13 asks before any notification: once, and the app works the same without it. */
  private fun askNotifications() {
    if (Build.VERSION.SDK_INT < 33) return
    val kept = getSharedPreferences("needs", MODE_PRIVATE)
    if (kept.getBoolean("asked_notifications", false)) return
    kept.edit().putBoolean("asked_notifications", true).apply()
    requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    asked(intent)
  }

  /**
   * A debug build does what `adb` asks of it: `picture` shows a made-up screen by name, `dev`
   * locks the app of that package, or with `unlock` ends that lock.
   */
  private fun asked(intent: Intent) {
    if (!BuildConfig.DEBUG) return
    // shortcut: a "dev" sent on a cold start is dropped, the service is not there yet; send it again.
    intent.getStringExtra("picture")?.let {
      Core.call(JSONObject().put("op", "picture").put("name", it).toString())
    }
    intent.getStringExtra("dev")?.let {
      val app = if (it == "unlock") JSONObject.NULL else it
      Core.call(JSONObject().put("op", "dev").put("app", app).toString())
    }
  }

  override fun onStop() {
    super.onStop()
    if (!isChangingConfigurations) Watch.away()
  }

  override fun onResume() {
    super.onResume()
    // Added again each time, so that it comes before those the libraries add.
    back.remove()
    onBackPressedDispatcher.addCallback(this, back)
    Bars.dress(this)
    Watch.permissions()
  }
}
