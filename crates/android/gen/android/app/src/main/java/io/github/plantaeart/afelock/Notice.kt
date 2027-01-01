package io.github.plantaeart.afelock

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.util.Log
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
  /** Whether the service is in the foreground, as it is while apps are locked. */
  private var held = false

  /** `words` are the face, title, text and channel name, as Rust says them. */
  fun show(context: BlockService, locked: Boolean, words: JSONObject) {
    val manager = context.getSystemService(NotificationManager::class.java)
    val title = words.getString("title")
    val text = words.getString("text")
    val face = words.getString("face")
    val now = "$face\n$title\n$text"
    val shown = !manager.areNotificationsEnabled() || manager.activeNotifications.any { it.id == ID }
    if (now == said && held == locked && shown) return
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
    if (Build.VERSION.SDK_INT >= 31) {
      builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
    }
    val notification = builder.setSmallIcon(icon).setContentTitle(title).setContentText(text)
      .setStyle(Notification.DecoratedCustomViewStyle()).setCustomContentView(view)
      .setContentIntent(open).setOngoing(true).setOnlyAlertOnce(true).setShowWhen(false)
      .build()
    if (locked) {
      held = hold(context, notification)
      if (held) return
    } else if (held) {
      context.stopForeground(Service.STOP_FOREGROUND_DETACH)
      held = false
    }
    manager.notify(ID, notification)
  }

  /** In the foreground; false if this Android refuses it now, to be tried again. */
  private fun hold(service: Service, notification: Notification): Boolean = try {
    if (Build.VERSION.SDK_INT >= 34) {
      service.startForeground(ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
    } else {
      service.startForeground(ID, notification)
    }
    true
  } catch (refused: IllegalStateException) {
    Log.w("afe-lock", "not in the foreground: $refused")
    false
  }

  /** Blocking is off: nothing says AFE lock runs. */
  fun clear(service: Service) {
    said = null
    held = false
    service.stopForeground(Service.STOP_FOREGROUND_REMOVE)
    service.getSystemService(NotificationManager::class.java).cancel(ID)
  }
}
