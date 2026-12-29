package io.github.plantaeart.afelock

import android.accessibilityservice.AccessibilityService
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.widget.TextView
import org.json.JSONObject

/** Android starts it with the phone while the permission is on. */
class BlockService : AccessibilityService() {
  private var warning: TextView? = null

  override fun onServiceConnected() {
    Watch.service = this
    Watch.start(this)
  }

  // A window changed: look now rather than at the next second.
  override fun onAccessibilityEvent(event: AccessibilityEvent) = Watch.changedWindows()

  override fun onInterrupt() {}

  override fun onUnbind(intent: Intent?): Boolean {
    warn(null)
    Watch.service = null
    return false
  }

  /** The countdown above the app in front; it takes no touches. */
  fun warn(countdown: JSONObject?) {
    val manager = getSystemService(WindowManager::class.java)
    if (countdown == null) {
      warning?.let(manager::removeView)
      warning = null
      return
    }
    val shown = warning ?: TextView(this).also {
      val density = resources.displayMetrics.density
      val pad = (12 * density).toInt()
      it.setPadding(pad * 2, pad, pad * 2, pad)
      it.setTextColor(Color.WHITE)
      it.textSize = 15f
      it.background = GradientDrawable().apply {
        setColor(Color.argb(230, 24, 24, 27))
        cornerRadius = 24 * density
      }
      val params = WindowManager.LayoutParams(
        WindowManager.LayoutParams.WRAP_CONTENT,
        WindowManager.LayoutParams.WRAP_CONTENT,
        WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
        WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
          WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
        PixelFormat.TRANSLUCENT
      ).apply {
        gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
        y = (48 * density).toInt()
      }
      manager.addView(it, params)
      warning = it
    }
    val seconds = countdown.getLong("seconds")
    val text = "${countdown.getString("name")} closes in $seconds s"
    if (shown.text.toString() != text) shown.text = text
  }
}
