package io.github.plantaeart.afelock

import android.accessibilityservice.AccessibilityService
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.view.Gravity
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import org.json.JSONObject

/** Told once the phone has restarted, unless the phone keeps afe-lock from starting. */
class BootReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    if (intent.action == Intent.ACTION_BOOT_COMPLETED) Watch.booted(context)
  }
}

/** Android starts it with the phone while the permission is on. */
class BlockService : AccessibilityService() {
  private var warning: CountdownCard? = null

  override fun onServiceConnected() {
    Watch.service = this
    Watch.start(this)
    // The list may be on screen: it says the service runs now.
    Watch.permissions()
  }

  // A window changed: look now rather than at the next second.
  override fun onAccessibilityEvent(event: AccessibilityEvent) = Watch.changedWindows()

  override fun onInterrupt() {}

  override fun onUnbind(intent: Intent?): Boolean {
    warn(null)
    Notice.clear(this)
    Watch.service = null
    return false
  }

  /** The countdown above the app in front; only its own surface takes touches. */
  fun warn(countdown: JSONObject?) {
    val manager = getSystemService(WindowManager::class.java)
    if (countdown == null) {
      warning?.let(manager::removeView)
      warning = null
      return
    }
    val shown = warning ?: CountdownCard(this, Watch::dismiss).also {
      val screen = resources.displayMetrics
      val density = screen.density
      // Wide, with a margin, and no wider on its side than a phone is upright.
      val width = minOf(screen.widthPixels - (32 * density).toInt(), (400 * density).toInt())
      val params = WindowManager.LayoutParams(
        width,
        WindowManager.LayoutParams.WRAP_CONTENT,
        WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
        WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
        PixelFormat.TRANSLUCENT
      ).apply {
        gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
        y = (48 * density).toInt()
      }
      manager.addView(it, params)
      warning = it
    }
    shown.show(
      countdown.getString("name"),
      countdown.getLong("seconds"),
      countdown.getString("face"),
      countdown.getString("closes"),
      countdown.getString("close")
    )
  }
}
