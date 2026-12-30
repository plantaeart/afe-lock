package io.github.plantaeart.afelock

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.text.format.DateFormat
import org.json.JSONArray
import java.util.Date

/**
 * The app's one notification: that AFE lock runs, and what is locked until when. Silent, and
 * posted again when it is swiped away, which Android 14 allows for any notification.
 */
object Notice {
  private const val ID = 1
  private const val CHANNEL = "state"
  private var said: String? = null

  fun show(context: Context, locked: JSONArray, freeAt: Long) {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (!manager.areNotificationsEnabled()) return
    val names = (0 until locked.length()).joinToString(", ") { locked.getString(it) }
    val title = if (names.isEmpty()) "AFE lock is on" else "Locked: $names"
    val text = when {
      names.isEmpty() -> "Nothing is locked"
      freeAt == 0L -> "Until you stop it"
      else -> "Free at " + DateFormat.getTimeFormat(context).format(Date(freeAt * 1000))
    }
    val now = "$title\n$text"
    if (now == said && manager.activeNotifications.any { it.id == ID }) return
    said = now
    val builder = if (Build.VERSION.SDK_INT >= 26) {
      manager.createNotificationChannel(
        NotificationChannel(CHANNEL, "What is locked", NotificationManager.IMPORTANCE_LOW)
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
    val icon = if (names.isEmpty()) R.drawable.ic_free else R.drawable.ic_locked
    manager.notify(
      ID,
      builder.setSmallIcon(icon).setContentTitle(title).setContentText(text)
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
