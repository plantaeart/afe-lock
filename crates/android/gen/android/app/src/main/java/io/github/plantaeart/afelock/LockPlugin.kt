package io.github.plantaeart.afelock

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.nfc.NfcAdapter
import android.provider.Settings
import android.widget.Toast
import androidx.activity.result.ActivityResult
import android.graphics.Color
import android.view.View
import androidx.appcompat.app.AlertDialog
import androidx.core.view.WindowCompat
import app.tauri.PermissionState
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import app.tauri.plugin.PluginManager
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanIntentResult
import com.journeyapps.barcodescanner.ScanOptions
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

@InvokeArg
class Told {
  var permission: String? = null
  var content: String? = null
  var text: String? = null
  var nfc: Boolean = false
  /** The code read pairs with a computer: the local network is asked for first. */
  var local: Boolean = false
  var prompt: String? = null
  /** What the NFC dialog says, and what to say once a backup is saved or is not. */
  var hold: String? = null
  var cancel: String? = null
  var written: String? = null
  var failed: String? = null
  var color: Int = 0
  var dark: Boolean = false
}

/** The colour of the system bars, kept for the screen Android makes next. */
object Bars {
  var color: Int? = null
  var dark = false

  fun dress(activity: Activity) {
    val color = color ?: return
    // The bars are clear: what is behind them, around the screens, shows.
    activity.findViewById<View>(android.R.id.content).setBackgroundColor(color)
    WindowCompat.getInsetsController(activity.window, activity.window.decorView).run {
      isAppearanceLightStatusBars = !dark
      isAppearanceLightNavigationBars = !dark
    }
  }
}

/** What the screens ask of Android. */
@TauriPlugin(
  permissions = [
    Permission(strings = [Manifest.permission.CAMERA], alias = "camera"),
    Permission(strings = [Manifest.permission.ACCESS_LOCAL_NETWORK], alias = "local"),
  ]
)
class LockPlugin(private val first: Activity) : Plugin(first) {
  private var backup = ""

  /** The screen there is now: the plugin outlives the one it was made with. */
  private val activity: Activity get() = PluginManager.activity ?: first

  @Command
  fun allow(invoke: Invoke) {
    when (invoke.parseArgs(Told::class.java).permission) {
      "local" -> {
        requestPermissionForAlias("local", invoke, "localAllowed")
        return
      }
      "accessibility" -> activity.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
      "battery" -> activity.startActivity(
        Intent(
          Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
          Uri.parse("package:" + activity.packageName)
        )
      )
      // The brand's own switch, and a permission to take back, are reached from the app's page.
      "startup", "page" -> appPage()
    }
    invoke.resolve()
  }

  private fun appPage() = activity.startActivity(
    Intent(
      Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
      Uri.parse("package:" + activity.packageName)
    )
  )

  /** Refused for good, Android shows nothing: the app's page is where it is turned on. */
  @PermissionCallback
  fun localAllowed(invoke: Invoke) {
    if (Watch.localOff()) appPage()
    invoke.resolve()
  }

  /** The system bars take the screens' colour, and icons that show on it. */
  @Command
  fun bars(invoke: Invoke) {
    val told = invoke.parseArgs(Told::class.java)
    Bars.color = Color.rgb(Color.red(told.color), Color.green(told.color), Color.blue(told.color))
    Bars.dark = told.dark
    activity.runOnUiThread { Bars.dress(activity) }
    invoke.resolve()
  }

  /** Back to the home page the blocked app was opened from. */
  @Command
  fun leave(invoke: Invoke) {
    if (!Watch.uncover()) activity.moveTaskToBack(true)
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
      val told = invoke.parseArgs(Told::class.java)
      answer.put("text", if (written.isSuccess) told.written else told.failed)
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

  /** Reads the barcode with the camera, or the number of an NFC tag. */
  @Command
  fun read(invoke: Invoke) {
    val told = invoke.parseArgs(Told::class.java)
    if (told.nfc) {
      tap(invoke)
    } else if (told.local && Watch.localOff()) {
      requestPermissionForAlias("local", invoke, "localAsked")
    } else {
      camera(invoke)
    }
  }

  /** Refused, it pairs all the same, by way of the relay. */
  @PermissionCallback
  fun localAsked(invoke: Invoke) {
    camera(invoke)
  }

  private fun camera(invoke: Invoke) {
    if (getPermissionState("camera") != PermissionState.GRANTED) {
      requestPermissionForAlias("camera", invoke, "cameraAsked")
    } else {
      scan(invoke)
    }
  }

  @PermissionCallback
  fun cameraAsked(invoke: Invoke) {
    if (getPermissionState("camera") == PermissionState.GRANTED) {
      scan(invoke)
    } else {
      invoke.resolve(JSObject().put("trouble", "camera_refused"))
    }
  }

  private fun scan(invoke: Invoke) {
    val options = ScanOptions()
      .setPrompt(invoke.parseArgs(Told::class.java).prompt.orEmpty())
      .setBeepEnabled(false)
      .setOrientationLocked(false)
    startActivityForResult(invoke, ScanContract().createIntent(activity, options), "scanned")
  }

  @ActivityCallback
  fun scanned(invoke: Invoke, result: ActivityResult) {
    val answer = JSObject()
    ScanIntentResult.parseActivityResult(result.resultCode, result.data).contents
      ?.let { answer.put("code", it) }
    invoke.resolve(answer)
  }

  private fun tap(invoke: Invoke) {
    val adapter = NfcAdapter.getDefaultAdapter(activity)
    if (adapter == null || !adapter.isEnabled) {
      invoke.resolve(JSObject().put("trouble", if (adapter == null) "no_nfc" else "nfc_off"))
      return
    }
    val told = invoke.parseArgs(Told::class.java)
    activity.runOnUiThread {
      var dialog: AlertDialog? = null
      var done = false
      fun finish(answer: JSObject) {
        if (done) return
        done = true
        adapter.disableReaderMode(activity)
        dialog?.dismiss()
        invoke.resolve(answer)
      }
      dialog = AlertDialog.Builder(activity)
        .setMessage(told.hold.orEmpty())
        .setNegativeButton(told.cancel ?: activity.getString(android.R.string.cancel)) { _, _ ->
          finish(JSObject())
        }
        .setOnCancelListener { finish(JSObject()) }
        .show()
      val kinds = NfcAdapter.FLAG_READER_NFC_A or NfcAdapter.FLAG_READER_NFC_B or
        NfcAdapter.FLAG_READER_NFC_F or NfcAdapter.FLAG_READER_NFC_V or
        NfcAdapter.FLAG_READER_SKIP_NDEF_CHECK
      adapter.enableReaderMode(activity, { tag ->
        val code = tag.id.joinToString("") { "%02x".format(it) }
        activity.runOnUiThread { finish(JSObject().put("code", code)) }
      }, kinds, null)
    }
  }

  /** Where the latest release's address leads names its version (S-UI-005). */
  @Command
  fun latest(invoke: Invoke) {
    val address = invoke.parseArgs(Told::class.java).content.orEmpty()
    thread {
      val found = runCatching {
        val connection = URL(address).openConnection() as HttpURLConnection
        connection.instanceFollowRedirects = false
        connection.connectTimeout = 10_000
        connection.readTimeout = 10_000
        connection.getHeaderField("Location").also { connection.disconnect() }
      }.getOrNull()
      invoke.resolve(JSObject().put("url", found.orEmpty()))
    }
  }

  /** Obtainium installs the update; without it, the release page offers the file. */
  @Command
  fun update(invoke: Invoke) {
    val page = invoke.parseArgs(Told::class.java).content.orEmpty()
    val obtainium = listOf("dev.imranr.obtainium", "dev.imranr.obtainium.fdroid")
      .firstNotNullOfOrNull { activity.packageManager.getLaunchIntentForPackage(it) }
    activity.startActivity(obtainium ?: Intent(Intent.ACTION_VIEW, Uri.parse(page)))
    invoke.resolve()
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
