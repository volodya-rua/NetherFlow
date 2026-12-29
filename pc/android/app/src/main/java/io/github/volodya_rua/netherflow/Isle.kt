// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.provider.Settings
import org.json.JSONObject

// The song in the phone's own island, the pill round its camera or beside its clock. Most makers' take it from the player
// PlaybackService shows, by themselves (ALONE). vivo's and iQOO's Origin Island goes by a list of apps: phones for China
// (Android 17) let its owner add one — Settings › Player asks for that. Everywhere else there's Android 16's Live Update: a
// second, silent notification with the song and its buttons while it plays and NetherFlow's out of sight. Where the maker's
// own comes, never that too: the song would stand there twice.
object Isle {
    private const val ID = 3
    private const val CHANNEL = "island"
    private const val PAUSED = 60_000L // (a paused song stays in it so long)
    private val ALONE = setOf("xiaomi", "oppo", "oneplus", "realme", "honor", "samsung", "motorola", "huawei", "meizu", "infinix", "tecno", "itel")
    val vivo = Build.MANUFACTURER.equals("vivo", true) // (iQOO's too)
    private val road = when {
        vivo && "_EX_" !in Build.DISPLAY -> if (Build.VERSION.SDK_INT >= 37) "ask" else "" // (its phones for the rest of the world say _EX_)
        Build.VERSION.SDK_INT < 36 || Build.MANUFACTURER.lowercase(java.util.Locale.ROOT) in ALONE -> ""
        else -> "live"
    }
    @Volatile var test = false // (a test build's `--ez nfIsle true`: as on a phone with Live Updates)
    /** How the song gets there: "live", the Live Update; "ask", its owner lets NetherFlow in; "", by itself or not at all. */
    val way get() = if (Core.tv) "" else if (test) "live" else road

    @Volatile private var sight = false // (NetherFlow's on the screen)
    @Volatile private var away = false // (swiped away: not again till NetherFlow's been opened)
    private var left = 0L // (when it went out of sight)
    @Volatile private var up = true // (as the app starts: one an ended app left there goes with the first look)
    private var said: List<Any?>? = null
    @Volatile private var ends = 0L // (when Android takes it away by itself)

    fun seen(c: Context, on: Boolean) {
        if (way != "live") return
        sight = on; left = SystemClock.elapsedRealtime()
        if (on) { away = false; PlaybackService.work.post { hide(c) } }
        else PlaybackService.work.postDelayed({ if (!sight) PlaybackService.allowed(c) }, WAIT + 100)
    }
    private const val WAIT = 1900L // (vivo's own comes in that time, where it does)

    /** It's gone, not by us: swiped away, or its time was over. */
    fun swiped() { if (SystemClock.elapsedRealtime() < ends) away = true else up = false }

    fun hide(c: Context) { if (up) { up = false; c.getSystemService(NotificationManager::class.java).cancel(ID) } }

    /** The song as it is now, `press` its buttons (PlaybackService.show, on its thread). */
    fun show(s: PlaybackService, press: List<Notification.Action>) {
        if (way != "live") return
        val p = PlaybackService
        val nm = s.getSystemService(NotificationManager::class.java)
        if (p.status == 0 || sight || away || !Ui.look.isle || p.status == 1 && (!up || said == null) || SystemClock.elapsedRealtime() - left < WAIT || theirs(s) ||
            Build.VERSION.SDK_INT >= 36 && !nm.canPostPromotedNotifications()) return hide(s)
        val now = listOf(p.title, p.by, p.status, p.cover, p.told)
        if (up && now == said) return
        said = now
        // (Android's own clock takes it away, a sleeping phone's too: a paused song's after a minute; should the app be ended
        // meanwhile, a playing one's soon after the song would be over)
        val stay = if (p.status == 1) PAUSED else p.rest + PAUSED
        ends = SystemClock.elapsedRealtime() + stay
        nm.createNotificationChannel(NotificationChannel(CHANNEL, "Song in the island", NotificationManager.IMPORTANCE_LOW))
        val b = Notification.Builder(s, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat).setContentTitle(p.title).setContentText(p.by).setLargeIcon(p.cover)
            .setContentIntent(s.open).setDeleteIntent(PendingIntent.getBroadcast(s, 0, Intent(s, IsleGone::class.java), PendingIntent.FLAG_IMMUTABLE))
            .setOngoing(true).setOnlyAlertOnce(true).setShowWhen(false)
            .setGroup(CHANNEL) // (by itself: Android would put it and the player's under one heading)
            .setVisibility(if (vivo) Notification.VISIBILITY_PUBLIC else Notification.VISIBILITY_SECRET) // (a locked screen has the player itself)
            .setTimeoutAfter(stay)
            .addExtras(Bundle().apply { putBoolean("android.requestPromotedOngoing", true) })
        press.forEach { b.addAction(it) }
        if (Build.VERSION.SDK_INT >= 36) b.setShortCriticalText(short(p.title))
        nm.notify(ID, b.build())
        up = true
    }

    // (vivo's own island has a song up already)
    private fun theirs(c: Context) = vivo && runCatching {
        val o = JSONObject(Settings.Secure.getString(c.contentResolver, "island_state_json"))
        o.optString("sourcePackageName") == "com.vivo.musicwidgetmix" && o.optInt("islandBaseState").let { it == 2 || it == 4 }
    }.getOrDefault(false)

    /** As much of a name as the pill holds: its first words, else the beginning of a long one. */
    private fun short(name: String): String {
        val t = name.trim()
        if (t.length <= 7) return t
        val cut = t.lastIndexOf(' ', 7)
        return if (cut >= 3) t.substring(0, cut) else t.substring(0, if (t[5].isHighSurrogate()) 5 else 6).trimEnd() + "…"
    }
}

/** Told when it's gone (not the service: any app may start that one). Its time over with the song still on (a station; one
 *  that's waited for): there again at once. */
class IsleGone : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { Isle.swiped(); PlaybackService.allowed(c) } }
