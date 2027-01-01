package io.github.plantaeart.afelock

import android.accessibilityservice.AccessibilityService
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.os.Build
import android.view.Gravity
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.widget.TextView
import org.json.JSONObject

/** Told once the phone has restarted, unless the phone keeps afe-lock from starting. */
class BootReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    if (intent.action == Intent.ACTION_BOOT_COMPLETED) Watch.booted(context)
  }
}

/** Its process starting is what matters: Android then restarts a killed service at once. */
class WakeReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) = Watch.woken(context)
}

/** Android starts it with the phone while the permission is on. */
class BlockService : AccessibilityService() {
  private var warning: CountdownCard? = null
  private val covers = mutableListOf<TextView>()

  override fun onServiceConnected() {
    Watch.service = this
    Watch.start(this)
    Watch.arm()
    // The list may be on screen: it says the service runs now.
    Watch.permissions()
  }

  // A window changed: look now rather than at the next second.
  override fun onAccessibilityEvent(event: AccessibilityEvent) = Watch.changedWindows()

  override fun onInterrupt() {}

  override fun onUnbind(intent: Intent?): Boolean {
    warn(null)
    cover(emptyList())
    Notice.clear(this)
    Watch.disarm()
    Watch.service = null
    return false
  }

  /** One cover over each window of a blocked app; a tap on it asks to `open` that app. */
  fun cover(windows: List<Covered>) {
    val manager = getSystemService(WindowManager::class.java)
    while (covers.size > windows.size) manager.removeView(covers.removeAt(covers.lastIndex))
    windows.forEachIndexed { index, window ->
      val params = WindowManager.LayoutParams(
        window.bounds.width(),
        window.bounds.height(),
        window.bounds.left,
        window.bounds.top,
        WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
        WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
          WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
          WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
        PixelFormat.OPAQUE
      ).apply { gravity = Gravity.TOP or Gravity.LEFT }
      if (Build.VERSION.SDK_INT >= 30) params.fitInsetsTypes = 0
      val shown = covers.getOrNull(index)
      val view = shown ?: TextView(this).apply {
        setBackgroundColor(Color.rgb(0x1A, 0x17, 0x14))
        setTextColor(Color.rgb(0xE6, 0xDC, 0xC8))
        gravity = Gravity.CENTER
        textSize = 16f
      }
      view.text = window.words
      view.setOnClickListener { Watch.open(window.app) }
      if (shown == null) {
        manager.addView(view, params)
        covers.add(view)
      } else {
        manager.updateViewLayout(view, params)
      }
    }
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
