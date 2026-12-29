// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.database.ContentObserver
import android.graphics.Bitmap
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Build
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.provider.Settings
import android.util.Log
import android.widget.RemoteViews
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.Executors

// What the phone itself does of Settings' pages This phone and In the car (pc/src/phone/own.rs): what the sound comes out
// of and whether a car's there, told as it changes; whether the net is paid by the megabyte; the vibration; the widget
// put on the home screen; a notification; the phone's own settings opened.
object Phone {
    private const val AUTO = "com.google.android.projection.gearhead"
    private val CAR = Uri.parse("content://androidx.car.app.connection")
    private val aside = Executors.newSingleThreadExecutor()
    private lateinit var c: Context
    private var primed = false
    private var said = ""
    private var paid = ""
    private var online = ""
    private var proxy = ""
    private var vol = Float.NaN
    @Volatile var car = false // (in the car: a phone in its holder, nothing vibrates)

    /** Once, as the app starts. */
    fun start(ctx: Context) {
        c = ctx
        val h = Core.main
        c.getSystemService(AudioManager::class.java)?.registerAudioDeviceCallback(object : AudioDeviceCallback() {
            // (the first call: what was there already, not just connected)
            override fun onAudioDevicesAdded(add: Array<out AudioDeviceInfo>) { tell(if (primed) add.filter { it.isSink }.map(::kind).lastOrNull { it.isNotEmpty() }.orEmpty() else ""); primed = true }
            override fun onAudioDevicesRemoved(gone: Array<out AudioDeviceInfo>) = tell()
        }, h)
        // (Android Auto starting or ending: its provider's change, and the word it sends apps — nothing's taken from it)
        try { c.contentResolver.registerContentObserver(CAR, true, object : ContentObserver(h) { override fun onChange(self: Boolean) = tell() }) } catch (e: Exception) { Log.i("NetherFlow", "no car to watch: $e") }
        ContextCompat.registerReceiver(c, object : BroadcastReceiver() { override fun onReceive(x: Context, i: Intent) { h.postDelayed({ tell() }, 500) } },
            IntentFilter("androidx.car.app.connection.action.CAR_CONNECTION_UPDATED"), ContextCompat.RECEIVER_EXPORTED)
        try {
            val nets = c.getSystemService(ConnectivityManager::class.java)
            nets?.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
                override fun onCapabilitiesChanged(n: Network, k: NetworkCapabilities) {
                    val p = if (k.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)) "0" else "1"
                    if (p != paid) { paid = p; Core.nativeSend("metered", p) }
                    net("1")
                }
                // (offline only when the network's gone, not when Android hasn't proved it: a portal or a slow one)
                override fun onAvailable(n: Network) = net("1")
                override fun onLost(n: Network) = net("0")
                private fun net(on: String) { if (on != online) { online = on; Core.nativeSend("net", on) } }
                // (the network's own proxy, as the old app's web view used it; a PAC script isn't followed)
                override fun onLinkPropertiesChanged(n: Network, l: LinkProperties) {
                    val p = l.httpProxy?.takeIf { it.pacFileUrl == Uri.EMPTY && !it.host.isNullOrEmpty() }?.let { "${it.host}:${it.port}|${it.exclusionList.joinToString(",")}" }.orEmpty()
                    if (p != proxy) { proxy = p; Core.nativeSend("proxy", p) }
                }
            })
            if (nets != null && nets.activeNetwork == null) { online = "0"; Core.nativeSend("net", "0") } // (opened with none: that says nothing)
        } catch (e: Exception) { Log.w("NetherFlow", "the net: $e") }
        aside.execute { NowPlayingWidget.refresh(c) } // (just begun: a song from before the app was ended isn't on any more)
        c.contentResolver.registerContentObserver(Settings.System.CONTENT_URI, true, object : ContentObserver(h) { override fun onChange(self: Boolean) = loud() })
        loud()
    }

    // (the phone's own music volume, in dB, to Rust where it changed: Loudness at low volume follows it — the phone's
    // own curve from Android 9 on, Android's usual one before)
    private fun loud() = aside.execute {
        val m = c.getSystemService(AudioManager::class.java) ?: return@execute
        val (i, top) = m.getStreamVolume(AudioManager.STREAM_MUSIC) to m.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        val f = 100f * i / top
        val told = if (i > 0 && Build.VERSION.SDK_INT >= 28) try { m.getStreamVolumeDb(AudioManager.STREAM_MUSIC, i, AudioDeviceInfo.TYPE_WIRED_HEADPHONES) } catch (e: Exception) { Float.NaN } else Float.NaN
        val db = if (i <= 0) -96f else if (told.isFinite()) told.coerceIn(-96f, 0f) else when {
            f <= 1f -> -58f
            f <= 20f -> -58f + (f - 1f) * 18f / 19f
            f <= 60f -> -40f + (f - 20f) * 23f / 40f
            else -> -17f + (f - 60f) * 17f / 40f
        }
        if (db != vol) { vol = db; Core.nativeSend("sysvol", "%.1f".format(java.util.Locale.ROOT, db)) }
    }

    private fun kind(d: AudioDeviceInfo) = when (d.type) {
        AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, 26, 27 -> "bt" // (26, 27: Bluetooth LE's headset and speaker)
        AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_LINE_ANALOG, AudioDeviceInfo.TYPE_AUX_LINE -> "wired"
        AudioDeviceInfo.TYPE_USB_HEADSET, AudioDeviceInfo.TYPE_USB_DEVICE -> "usb"
        else -> ""
    }

    /** What's connected, to Rust, where it changed; `added`: what was just connected. */
    fun tell(added: String = "") = aside.execute {
        val bt = c.getSystemService(AudioManager::class.java)?.getDevices(AudioManager.GET_DEVICES_OUTPUTS)?.lastOrNull { kind(it) == "bt" }?.productName?.toString().orEmpty()
        val auto = try { c.contentResolver.query(CAR, arrayOf("CarConnectionState"), null, null, null)?.use { it.moveToNext() && it.getInt(0) != 0 } ?: false } catch (e: Exception) { false }
        val s = JSONObject().put("auto", auto).put("bt", bt).put("alone", Settings.canDrawOverlays(c)).put("notes", c.getSystemService(NotificationManager::class.java).areNotificationsEnabled()).put("isle", Isle.way).put("vivo", Isle.vivo).put("added", added).toString()
        if (s != said || added.isNotEmpty()) { said = s; Core.nativeSend("route", s) }
    }

    /** A button of those pages pressed: what only the phone can do. */
    fun ask(a: MainActivity, w: String) {
        val app = Uri.fromParts("package", a.packageName, null)
        fun open(vararg all: Intent?) = all.filterNotNull().any { try { a.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); true } catch (e: Exception) { false } }
        when (w) {
            "widget" -> AppWidgetManager.getInstance(a)?.run {
                if (!(isRequestPinAppWidgetSupported && requestPinAppWidget(ComponentName(a, NowPlayingWidget::class.java), null, null))) Ui.toast = Toast("Hold your home screen, then Widgets › NetherFlow", "${System.nanoTime()}")
            }
            // (Update notifications turned on: Android asks once; said no to before, its own page for it)
            "notes" -> { aside.execute { said = "" }; asks = again(a); if (Build.VERSION.SDK_INT >= 33) a.requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), NOTES) else notes(a) }
            "alone" -> open(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, app), Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app))
            // (vivo's own settings of its island, where the phone's owner lets an app in)
            "isle" -> if (!open(Intent("vivo.settings.MUSIC_WIDGET_MIX_SETTINGS"))) Ui.toast = Toast("Hold the music card in Control centre, then its settings", "${System.nanoTime()}")
            "auto" -> {
                val here = try { a.packageManager.getPackageInfo(AUTO, 0); true } catch (e: Exception) { false }
                if (!here || !open(Intent(Intent.ACTION_APPLICATION_PREFERENCES).setPackage(AUTO), a.packageManager.getLaunchIntentForPackage(AUTO), Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", AUTO, null))))
                    Ui.toast = Toast("Android Auto isn't on this phone", "${System.nanoTime()}")
            }
        }
    }

    const val NOTES = 7
    const val PLAYER = 8
    private var asks = false // (said no to once, Android still shows its question)
    private var once = false
    /** The first song of a start: from Android 13 on an app's notifications stay off till it has asked, and some phones
     *  hide the player with them. Said no to twice, Android asks no more; Settings › Player has the way back (own.rs). */
    fun player(a: MainActivity) {
        if (once || Core.tv || Build.VERSION.SDK_INT < 33 || !a.lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.STARTED)) return
        once = true
        if (!a.getSystemService(NotificationManager::class.java).areNotificationsEnabled()) a.requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), PLAYER)
    }
    private fun notes(a: MainActivity) = try { a.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, a.packageName)) } catch (e: Exception) { Log.w("NetherFlow", "notifications: $e") }
    private fun again(a: MainActivity) = Build.VERSION.SDK_INT >= 33 && a.shouldShowRequestPermissionRationale(android.Manifest.permission.POST_NOTIFICATIONS)
    /** Android's answer; a no it gave without asking (said no to twice): its page. */
    fun answered(a: MainActivity, ok: Boolean, page: Boolean) { if (ok) PlaybackService.allowed(a) else if (page && !asks && !again(a)) notes(a); tell() }

    /** MobiVib: a kick of the song, as strong as it is — as music's, so the phone's own Media vibration has the last word. */
    fun kick(k: Float) {
        if (car) return
        val v = (if (Build.VERSION.SDK_INT >= 31) c.getSystemService(VibratorManager::class.java)?.defaultVibrator else c.getSystemService(Vibrator::class.java)) ?: return
        if (!v.hasVibrator()) return
        val e = VibrationEffect.createOneShot((24 + 26 * k).toLong(), if (v.hasAmplitudeControl()) (255 * k).toInt().coerceIn(40, 255) else VibrationEffect.DEFAULT_AMPLITUDE)
        if (Build.VERSION.SDK_INT >= 33) v.vibrate(e, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_MEDIA))
        else @Suppress("DEPRECATION") v.vibrate(e, AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
    }

    /** A notification of the app's own (a newer NetherFlow is out): tapped, Settings. */
    fun notify(ctx: Context, json: String) {
        val j = JSONObject(json)
        val nm = ctx.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel("updates", "App updates", NotificationManager.IMPORTANCE_DEFAULT))
        val open = Intent(ctx, MainActivity::class.java).putExtra("nfOpen", j.optString("tag")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        nm.notify(j.optString("tag").hashCode(), Notification.Builder(ctx, "updates").setSmallIcon(R.drawable.ic_stat).setContentTitle(j.optString("t"))
            .setContentText(if (j.optString("tag") == "update") "Tap to see it in Settings" else j.optString("s")).setAutoCancel(true)
            .setContentIntent(PendingIntent.getActivity(ctx, j.optString("tag").hashCode(), open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)).build())
    }

    /** The line being sung (Lyrics on the lock screen), and whether it's the car now: `[line, car]`. */
    fun line(ctx: Context, json: String) { val a = JSONArray(json); car = a.optBoolean(1); PlaybackService.sung(ctx, a.optString(0)) }
}

// The home screen's widget: what's playing — its cover, its name, its artist or the line being sung — and its three
// buttons. PlaybackService keeps it up to date; with nothing loaded a tap opens the app.
class NowPlayingWidget : AppWidgetProvider() {
    override fun onUpdate(c: Context, m: AppWidgetManager, ids: IntArray) { shown = ""; refresh(c) }

    companion object {
        private var shown = ""

        @Synchronized fun refresh(c: Context) {
            val m = AppWidgetManager.getInstance(c) ?: return // (a device with no widgets)
            val me = ComponentName(c, NowPlayingWidget::class.java)
            if (m.getAppWidgetIds(me).isEmpty()) return
            val s = PlaybackService
            val on = s.status != 0
            val now = "$on ${s.title}|${s.by}|${s.status}|${s.cover?.generationId}"
            if (now == shown) return
            shown = now
            val open = PendingIntent.getActivity(c, 10, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE)
            fun press(act: String) = if (!on) open else PendingIntent.getForegroundService(c, act.hashCode(), Intent(c, PlaybackService::class.java).setAction(act), PendingIntent.FLAG_IMMUTABLE)
            val v = RemoteViews(c.packageName, R.layout.widget_now_playing)
            v.setOnClickPendingIntent(R.id.w_root, open)
            v.setTextViewText(R.id.w_title, if (on) s.title else "NetherFlow")
            v.setTextViewText(R.id.w_sub, if (on) s.by else "Tap to open")
            val art = s.cover?.takeIf { on }
            if (art != null) v.setImageViewBitmap(R.id.w_art, round(art)) else v.setImageViewResource(R.id.w_art, R.drawable.logo)
            v.setImageViewResource(R.id.w_toggle, if (s.status == 2) R.drawable.ic_nf_pause else R.drawable.ic_nf_play)
            for ((id, act) in listOf(R.id.w_prev to "prev", R.id.w_toggle to "play", R.id.w_next to "next")) v.setOnClickPendingIntent(id, press(act))
            m.updateAppWidget(me, v)
        }

        // (the cover small, its corners round)
        private fun round(b: Bitmap): Bitmap {
            val n = 192
            val out = Bitmap.createBitmap(n, n, Bitmap.Config.ARGB_8888)
            val k = n.toFloat() / minOf(b.width, b.height)
            val sh = android.graphics.BitmapShader(b, android.graphics.Shader.TileMode.CLAMP, android.graphics.Shader.TileMode.CLAMP)
            sh.setLocalMatrix(android.graphics.Matrix().apply { setTranslate(-b.width / 2f, -b.height / 2f); postScale(k, k); postTranslate(n / 2f, n / 2f) })
            android.graphics.Canvas(out).drawRoundRect(0f, 0f, n.toFloat(), n.toFloat(), 34f, 34f, android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG or android.graphics.Paint.FILTER_BITMAP_FLAG).apply { shader = sh })
            return out
        }
    }
}
