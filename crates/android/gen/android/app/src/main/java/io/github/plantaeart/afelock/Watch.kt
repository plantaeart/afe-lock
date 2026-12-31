package io.github.plantaeart.afelock

import android.Manifest
import android.content.pm.PackageManager
import android.accessibilityservice.AccessibilityService
import android.app.ActivityManager
import android.app.KeyguardManager
import android.app.usage.UsageStatsManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.telecom.TelecomManager
import android.util.Log
import android.view.accessibility.AccessibilityWindowInfo
import android.view.inputmethod.InputMethodManager
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Tells Rust what Android sees, once a second and at each new screen, and carries out what it
 * answers. Started by whichever comes first: the accessibility service or the app.
 */
object Watch {
  private val handler = Handler(Looper.getMainLooper())
  private lateinit var app: Context
  private var started = false
  private var front: String? = null
  private var leaving: String? = null

  /** The accessibility service while the permission is on. */
  var service: BlockService? = null

  /** Every second while the screen is on; once when it goes off, so that counting stops. */
  private val everySecond = object : Runnable {
    override fun run() {
      look()
      if (awake()) handler.postDelayed(this, 1000)
    }
  }

  private val screen = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      handler.removeCallbacks(everySecond)
      everySecond.run()
    }
  }

  private fun awake() = app.getSystemService(PowerManager::class.java).isInteractive

  /** The countdown's close button. */
  fun dismiss() {
    Core.call(JSONObject().put("op", "dismiss").toString())
    service?.warn(null)
  }

  /**
   * The screens have been left: a block screen is not shown again, unless it is on its way.
   * A screen going dark leaves nothing: the block screen stays over the locked app.
   */
  fun away() {
    if (leaving != null || !awake()) return
    covering = false
    Core.call(JSONObject().put("op", "away").toString())
  }

  /** A window changed; with the screen off, nothing is looked at. */
  fun changedWindows() {
    if (awake()) look()
  }

  private val changed = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = apps()
  }

  fun start(context: Context) {
    if (started) return
    started = true
    app = context.applicationContext
    apps()
    val filter = IntentFilter().apply {
      addAction(Intent.ACTION_PACKAGE_ADDED)
      addAction(Intent.ACTION_PACKAGE_REMOVED)
      addAction(Intent.ACTION_PACKAGE_CHANGED)
      addDataScheme("package")
    }
    app.registerReceiver(changed, filter)
    app.registerReceiver(screen, IntentFilter(Intent.ACTION_SCREEN_ON).apply {
      addAction(Intent.ACTION_SCREEN_OFF)
    })
    everySecond.run()
  }

  /**
   * The app of the window that is used, or else of the top one. Events would miss an app
   * brought back as it was.
   */
  private fun see() {
    val apps = service?.windows?.filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION }
    val window = apps?.firstOrNull { it.isFocused || it.isActive } ?: apps?.firstOrNull()
    // Unreadable for a moment while screens change: what was there stays.
    window?.root?.packageName?.let { front = it.toString() }
  }

  private fun clock() = JSONObject()
    .put("boot", Settings.Global.getInt(app.contentResolver, Settings.Global.BOOT_COUNT, 0))
    .put("mono", SystemClock.elapsedRealtime() / 1000)

  fun look() {
    see()
    val power = app.getSystemService(PowerManager::class.java)
    val keyguard = app.getSystemService(KeyguardManager::class.java)
    val seen = JSONObject()
      .put("front", front ?: JSONObject.NULL)
      .put("screen_off", !power.isInteractive || keyguard.isKeyguardLocked)
      .put("seeing", service != null)
    val answer = Core.call(
      JSONObject().put("op", "look").put("seen", seen).put("clock", clock()).toString()
    )
    if (answer == "null") return
    val orders = JSONObject(answer)
    service?.warn(orders.optJSONObject("countdown"))
    // Only while locks can hold: the service is what closes apps.
    if (service != null) {
      Notice.show(app, orders.getJSONArray("locked").length() > 0, orders.getJSONObject("notice"))
    }
    if (!orders.isNull("leave")) leave(orders.getString("leave"))
  }

  /** Whether a block screen lies over a locked app, which would show again under it. */
  private var covering = false

  private fun leave(name: String) {
    if (service == null || leaving == name) return
    leaving = name
    covering = true
    Log.i("afe-lock", "leaving $name")
    // The block screen, one of the app's own, goes over it at once. No Back is pressed first:
    // Android holds one sent while an app is still starting and gives it to the next screen,
    // the block screen, which then closed itself.
    app.startActivity(
      Intent(app, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    )
    // The look repeats until the screen is up.
    handler.postDelayed({ leaving = null }, 1000)
  }

  /** The user is done with a block screen over an app: Home. False if none is over one. */
  fun uncover(): Boolean {
    if (!covering) return false
    covering = false
    return service?.performGlobalAction(AccessibilityService.GLOBAL_ACTION_HOME) == true
  }

  private fun kept(context: Context) =
    context.getSharedPreferences("needs", Context.MODE_PRIVATE)

  private fun boots(context: Context) =
    Settings.Global.getInt(context.contentResolver, Settings.Global.BOOT_COUNT, 0)

  /** The phone started afe-lock with it: the brand's own switch, which nothing reads, allows it. */
  fun booted(context: Context) {
    // Since Android 15, opening a force-stopped app sends it this message then: no proof.
    if (Build.VERSION.SDK_INT >= 35) {
      val starts = context.getSystemService(ActivityManager::class.java)
        .getHistoricalProcessStartReasons(1)
      if (starts.firstOrNull()?.wasForceStopped() == true) return
    }
    kept(context).edit().putInt("booted", boots(context)).apply()
  }

  /** Whether the phone restarts, or has put afe-lock to sleep, without it: null if not known yet. */
  private fun startsByItself(): Boolean? {
    val asleep = Build.VERSION.SDK_INT >= 30 &&
      app.getSystemService(UsageStatsManager::class.java).appStandbyBucket >=
      UsageStatsManager.STANDBY_BUCKET_RESTRICTED
    if (asleep) return false
    if (kept(app).getInt("booted", -1) == boots(app)) return true
    val installed = app.packageManager.getPackageInfo(app.packageName, 0).lastUpdateTime
    val started = System.currentTimeMillis() - SystemClock.elapsedRealtime()
    return if (installed < started) false else null
  }

  /** Android 17 keeps the local network from an app until the user allows it. */
  fun localOff(): Boolean = Build.VERSION.SDK_INT >= 37 &&
    app.checkSelfPermission(Manifest.permission.ACCESS_LOCAL_NETWORK) !=
    PackageManager.PERMISSION_GRANTED

  /** The permissions not given or not known, told to the screens. */
  fun permissions() {
    val missing = JSONArray()
    val own = ComponentName(app, BlockService::class.java).flattenToString()
    val on = Settings.Secure.getString(
      app.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES
    ).orEmpty()
    val enabled = on.split(':')
      .any { ComponentName.unflattenFromString(it)?.flattenToString() == own }
    // Turned on is not enough: Android leaves a crashed service turned on.
    if (!enabled || service == null) missing.put("accessibility")
    val power = app.getSystemService(PowerManager::class.java)
    val restricted = Build.VERSION.SDK_INT >= 28 &&
      app.getSystemService(ActivityManager::class.java).isBackgroundRestricted
    if (!power.isIgnoringBatteryOptimizations(app.packageName) || restricted) {
      missing.put("battery")
    }
    // OnePlus and Samsung have a switch of their own.
    val unsure = JSONArray()
    val brand = Build.MANUFACTURER.lowercase()
    if (brand in setOf("oneplus", "samsung")) {
      when (startsByItself()) {
        false -> missing.put("startup")
        null -> unsure.put("startup")
        true -> {}
      }
    }
    Log.i("afe-lock", "phone: off $missing to check $unsure")
    Core.call(
      JSONObject().put("op", "missing").put("permissions", missing).put("unsure", unsure)
        .put("brand", brand).put("android", Build.VERSION.SDK_INT)
        .put("local_off", localOff()).toString()
    )
  }

  private fun launchable(category: String) = app.packageManager.queryIntentActivities(
    Intent(Intent.ACTION_MAIN).addCategory(category), 0
  )

  /** The apps of the launcher, and those never to be touched. */
  private fun apps() {
    val pm = app.packageManager
    val icons = File(app.cacheDir, "icons").apply { mkdirs() }
    val apps = JSONArray()
    for (info in launchable(Intent.CATEGORY_LAUNCHER).distinctBy { it.activityInfo.packageName }) {
      val name = info.activityInfo.packageName
      if (name == app.packageName) continue
      val icon = File(icons, "$name.png")
      val updated = pm.getPackageInfo(name, 0).lastUpdateTime
      if (icon.lastModified() < updated) {
        val bitmap = Bitmap.createBitmap(96, 96, Bitmap.Config.ARGB_8888)
        val drawable = info.loadIcon(pm)
        drawable.setBounds(0, 0, 96, 96)
        drawable.draw(Canvas(bitmap))
        icon.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
      }
      // Only Android 8 and later sorts apps.
      val category =
        if (Build.VERSION.SDK_INT >= 26) info.activityInfo.applicationInfo.category else -1
      apps.put(
        JSONObject().put("id", name).put("name", info.loadLabel(pm).toString())
          .put("icon", icon.path).put("category", category)
      )
    }

    val protected = mutableSetOf(app.packageName)
    val telecom = app.getSystemService(TelecomManager::class.java)
    telecom.defaultDialerPackage?.let(protected::add)
    if (Build.VERSION.SDK_INT >= 29) telecom.systemDialerPackage?.let(protected::add)
    launchable(Intent.CATEGORY_HOME).forEach { protected.add(it.activityInfo.packageName) }
    pm.queryIntentActivities(Intent(Settings.ACTION_SETTINGS), 0)
      .forEach { protected.add(it.activityInfo.packageName) }
    app.getSystemService(InputMethodManager::class.java).enabledInputMethodList
      .forEach { protected.add(it.packageName) }

    Core.call(
      JSONObject().put("op", "apps")
        // The name the user gave the phone, else its model.
        .put("name", Settings.Global.getString(app.contentResolver, "device_name") ?: Build.MODEL)
        .put("brand", Build.MANUFACTURER).put("model", Build.MODEL)
        .put("dir", File(app.filesDir, "data").path)
        .put("apps", apps).put("protected", JSONArray(protected)).put("clock", clock())
        .toString()
    )
  }
}
