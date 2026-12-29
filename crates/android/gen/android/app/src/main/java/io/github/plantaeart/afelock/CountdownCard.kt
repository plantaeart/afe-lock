package io.github.plantaeart.afelock

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView

/** The warning over the app in front: a padlock, the app's name, the time left and a close. */
@SuppressLint("ViewConstructor", "SetTextI18n")
class CountdownCard(context: Context, close: () -> Unit) : LinearLayout(context) {
  private val density = resources.displayMetrics.density
  private fun dp(value: Int) = (value * density).toInt()

  // The app's default colours: the screens may never have been opened since the phone started.
  private val dark = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK ==
    Configuration.UI_MODE_NIGHT_YES
  private fun colour(light: String, night: String) = Color.parseColor(if (dark) night else light)
  private val surface = colour("#fbf8f0", "#24201b")
  private val text = colour("#181512", "#d9cfbd")
  private val muted = colour("#5b5346", "#a89d88")
  private val accent = colour("#d9391f", "#ff7058")

  private val name = label(14f, text).apply {
    maxLines = 1
    ellipsize = TextUtils.TruncateAt.END
    setPadding(dp(12), 0, dp(8), 0)
  }
  private val time = label(20f, text).apply {
    typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
  }

  init {
    orientation = HORIZONTAL
    gravity = Gravity.CENTER_VERTICAL
    setPadding(dp(16), 0, dp(8), 0)
    background = GradientDrawable().apply {
      setColor(surface)
      setStroke(dp(1), accent)
      cornerRadius = dp(16).toFloat()
    }
    addView(Padlock(context), LayoutParams(dp(22), dp(22)))
    addView(name, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
    addView(time)
    val cross = label(18f, muted).apply {
      this.text = "✕"
      contentDescription = "Close"
      gravity = Gravity.CENTER
      setOnClickListener { close() }
    }
    addView(cross, LayoutParams(dp(44), dp(44)))
  }

  private fun label(size: Float, color: Int) = TextView(context).apply {
    textSize = size
    setTextColor(color)
  }

  fun show(app: String, seconds: Long) {
    val left = "%d:%02d".format(seconds / 60, seconds % 60)
    if (time.text.toString() != left) time.text = left
    val closing = "$app closes in"
    if (name.text.toString() != closing) name.text = closing
  }

  private inner class Padlock(context: Context) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
      color = text
      style = Paint.Style.STROKE
    }
    private val box = RectF()

    override fun onDraw(canvas: Canvas) {
      val unit = width / 24f
      paint.strokeWidth = 2 * unit
      box.set(4 * unit, 11 * unit, 20 * unit, 21 * unit)
      canvas.drawRoundRect(box, 2 * unit, 2 * unit, paint)
      // The shackle.
      box.set(8 * unit, 3 * unit, 16 * unit, 11 * unit)
      canvas.drawArc(box, 180f, 180f, false, paint)
      canvas.drawLine(8 * unit, 7 * unit, 8 * unit, 11 * unit, paint)
      canvas.drawLine(16 * unit, 7 * unit, 16 * unit, 11 * unit, paint)
    }
  }
}
