package io.github.plantaeart.afelock

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.widget.RemoteViews
import org.json.JSONObject

/**
 * The app's one notification: that AFE lock runs, and what is locked until when. Silent, and
 * posted again when it is swiped away, which Android 14 allows for any notification.
 */
object Notice {
  private const val ID = 1
  private const val CHANNEL = "state"
  private var said: String? = null

  /** `words` are the face, title, text and channel name, as Rust says them. */
  fun show(context: Context, locked: Boolean, words: JSONObject) {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (!manager.areNotificationsEnabled()) return
    val title = words.getString("title")
    val text = words.getString("text")
    val face = words.getString("face")
    val now = "$face\n$title\n$text"
    if (now == said && manager.activeNotifications.any { it.id == ID }) return
    said = now
    val builder = if (Build.VERSION.SDK_INT >= 26) {
      manager.createNotificationChannel(
        NotificationChannel(CHANNEL, words.getString("channel"), NotificationManager.IMPORTANCE_LOW)
          .apply { setShowBadge(false) }
      )
      Notification.Builder(context, CHANNEL)
    } else {
      @Suppress("DEPRECATION")
      Notification.Builder(context).setPriority(Notification.PRIORITY_LOW)
    }
    val open = PendingIntent.getActivity(
      context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE
    )
    val icon = if (locked) R.drawable.ic_locked else R.drawable.ic_free
    // Beside the words, not as the app's icon: some phones always draw that one there.
    val view = RemoteViews(context.packageName, R.layout.notice)
    view.setImageViewResource(
      R.id.notice_face,
      when (face) {
        "locked" -> R.drawable.notice_locked
        "focused" -> R.drawable.notice_focused
        "open" -> R.drawable.notice_open
        else -> R.drawable.notice_happy
      }
    )
    view.setTextViewText(R.id.notice_title, title)
    view.setTextViewText(R.id.notice_text, text)
    manager.notify(
      ID,
      builder.setSmallIcon(icon).setContentTitle(title).setContentText(text)
        .setStyle(Notification.DecoratedCustomViewStyle()).setCustomContentView(view)
        .setContentIntent(open).setOngoing(true).setOnlyAlertOnce(true).setShowWhen(false)
        .build()
    )
  }

  /** Blocking is off: nothing says AFE lock runs. */
  fun clear(context: Context) {
    said = null
    context.getSystemService(NotificationManager::class.java).cancel(ID)
  }
}
