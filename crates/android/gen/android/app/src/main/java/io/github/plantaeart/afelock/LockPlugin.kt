package io.github.plantaeart.afelock

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.widget.Toast
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class Told {
  var permission: String? = null
  var content: String? = null
  var text: String? = null
}

/** What the screens ask of Android. */
@TauriPlugin
class LockPlugin(private val activity: Activity) : Plugin(activity) {
  private var backup = ""

  @Command
  fun allow(invoke: Invoke) {
    when (invoke.parseArgs(Told::class.java).permission) {
      "accessibility" -> activity.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
      "battery" -> activity.startActivity(
        Intent(
          Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
          Uri.parse("package:" + activity.packageName)
        )
      )
      "notifications" -> if (Build.VERSION.SDK_INT >= 33) {
        activity.requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 1)
      }
    }
    invoke.resolve()
  }

  /** Back to the home page the blocked app was opened from. */
  @Command
  fun leave(invoke: Invoke) {
    activity.moveTaskToBack(true)
    invoke.resolve()
  }

  @Command
  fun save(invoke: Invoke) {
    backup = invoke.parseArgs(Told::class.java).content.orEmpty()
    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("application/json")
      .putExtra(Intent.EXTRA_TITLE, "afe-lock-backup.json")
    startActivityForResult(invoke, intent, "saved")
  }

  @ActivityCallback
  fun saved(invoke: Invoke, result: ActivityResult) {
    val answer = JSObject()
    val uri = result.data?.data
    if (uri != null) {
      val written = runCatching {
        activity.contentResolver.openOutputStream(uri, "wt")!!.use {
          it.write(backup.toByteArray())
        }
      }
      answer.put("text", if (written.isSuccess) "Backup written" else "It could not be written")
    }
    backup = ""
    invoke.resolve(answer)
  }

  @Command
  fun open(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("*/*")
    startActivityForResult(invoke, intent, "opened")
  }

  @ActivityCallback
  fun opened(invoke: Invoke, result: ActivityResult) {
    val answer = JSObject()
    val uri = result.data?.data
    if (uri != null) {
      runCatching {
        activity.contentResolver.openInputStream(uri)!!.use { it.readBytes().decodeToString() }
      }.onSuccess { answer.put("content", it) }
    }
    invoke.resolve(answer)
  }

  @Command
  fun tell(invoke: Invoke) {
    val text = invoke.parseArgs(Told::class.java).text
    if (text != null) {
      activity.runOnUiThread { Toast.makeText(activity, text, Toast.LENGTH_LONG).show() }
    }
    invoke.resolve()
  }
}
