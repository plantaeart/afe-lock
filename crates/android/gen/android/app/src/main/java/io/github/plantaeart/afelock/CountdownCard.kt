package io.github.plantaeart.afelock

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

/** The warning over the app in front: the guard, the app's name, the time left and a close. */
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

  // Two lines: a narrow phone, or large text, has no room for it on one.
  private val name = label(14f, text).apply {
    maxLines = 2
    ellipsize = TextUtils.TruncateAt.END
    setPadding(dp(12), 0, dp(8), 0)
  }
  private val time = label(20f, text).apply {
    typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
  }
  // The faces of assets/mascot/, drawn at 192 px: Android reads no SVG.
  private val face = ImageView(context)
  private val cross = label(18f, muted)

  init {
    orientation = HORIZONTAL
    gravity = Gravity.CENTER_VERTICAL
    setPadding(dp(16), dp(8), dp(8), dp(8))
    // Taller only when the text needs it.
    minimumHeight = dp(60)
    background = GradientDrawable().apply {
      setColor(surface)
      setStroke(dp(1), accent)
      cornerRadius = dp(16).toFloat()
    }
    addView(face, LayoutParams(dp(40), dp(40)))
    addView(name, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
    addView(time)
    cross.apply {
      this.text = "✕"
      gravity = Gravity.CENTER
      setOnClickListener { close() }
    }
    addView(cross, LayoutParams(dp(44), dp(44)))
  }

  private fun label(size: Float, color: Int) = TextView(context).apply {
    textSize = size
    setTextColor(color)
  }

  fun show(app: String, seconds: Long, expression: String, closes: String, close: String) {
    cross.contentDescription = close
    face.setImageResource(
      when (expression) {
        "red" -> R.drawable.face_red
        "glare" -> R.drawable.face_glare
        else -> R.drawable.face_suspicious
      }
    )
    val left = "%d:%02d".format(seconds / 60, seconds % 60)
    if (time.text.toString() != left) time.text = left
    if (name.text.toString() != closes) name.text = closes
  }
}
