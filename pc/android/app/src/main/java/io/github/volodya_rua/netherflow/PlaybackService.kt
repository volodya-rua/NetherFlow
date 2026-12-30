// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.media.browse.MediaBrowser
import android.os.Bundle
import android.service.media.MediaBrowserService
import android.util.Log
import android.view.KeyEvent
import org.json.JSONObject

// The music playing on with the app out of sight: a foreground service while a song is loaded, its media session
// (the notification's and the lock screen's controls: play/pause, next, previous, the song's name, artist and cover)
// and the phone's audio focus (a call or another app's sound pauses it; back after a short one). The song and its
// state come from the Rust app's sound engine (android.rs, media); every press goes back to it as a media key.
// And Android Auto: the library on the car's screen (Car.kt), a song picked there or asked for by voice played here.
class PlaybackService : MediaBrowserService() {
    companion object {
        private const val CHANNEL = "playing"
        private const val ID = 1
        @Volatile var title = ""; private set
        @Volatile var artist = ""; private set
        @Volatile private var album = ""
        @Volatile var cover: Bitmap? = null; private set
        @Volatile var status = 0; private set // (0 nothing, 1 paused, 2 playing)
        @Volatile private var t = 0.0
        @Volatile private var d = 0.0
        @Volatile var running: PlaybackService? = null; private set
        var told = 0L; private set // (when the song's place was said)
        /** What's left of the song, ms (a station: hours). */
        val rest get() = if (d > 0) ((d - t).coerceAtLeast(0.0) * 1000).toLong() else 6 * 3_600_000L
        // (the engine's emptied while the next song's sound is looked for: the service, its notification and what keeps the
        // phone awake stay for it — with the screen off, Android 12 and later let no new one start, and the music ended there)
        @Volatile var waiting = false; private set
        @Volatile private var stayed = false // (paused in that wait, till the song's tried again)
        @Volatile private var fresh = false // (another song named since the engine last spoke)
        @Volatile private var again = 0L // (when a wait was said with the broken song's last seconds still sounding)
        @Volatile private var asleep = false // (the wait's for the internet: the phone may sleep till it's back)
        @Volatile private var tv = false // (a TV plays it: nothing sounds here)
        private val gone = Runnable { waiting = false; status = 0; running?.show() }
        @Volatile private var sung = "" // (the line being sung: Settings › Lyrics on the lock screen)
        @Volatile private var asked: String? = null // (what a car asked for with the app closed: it opened itself for it)
        /** What's under the song's name: the line being sung, else its artist. */
        val by get() = sung.ifEmpty { artist }

        fun key(k: String) = Core.nativeSend("key", k)

        // (Core.fromRust: "meta" its JSON, "state" "status t d" — "1 t d stays": paused in the wait, main.rs's stay;
        // "1 t d waits": nothing sounds, the song will be tried again by itself, its song_failed — "1 t d offline": once the
        // internet's back: the app itself lets go after an hour and a half, radio_tick, so the service stays a little longer;
        // "2 t d tv": a TV plays it, cast.rs — the engine, empty meanwhile, isn't heeded till another word comes; "tv" after
        // another word: that wait is the TV's)
        fun meta(ctx: Context, json: String) {
            val j = JSONObject(json)
            val first = j.optString("first")
            if (first.isNotEmpty() && status != 0) return // (the first song after the app opened, as it's pressed: android.rs)
            // (its cover first: what's told between a name and its cover would show the last song's)
            val pic = j.optString("art").let { if (it.isEmpty()) null else BitmapFactory.decodeFile(it) }
            // (another song that's looked for: not at the last one's place — nor when the engine says it's empty a moment after)
            if (title != j.optString("title") || artist != j.optString("artist")) { fresh = true; if (waiting || stayed) { t = 0.0; d = 0.0 } }
            title = j.optString("title"); artist = j.optString("artist"); album = j.optString("album")
            again = 0L
            if (pic == null || cover?.sameAs(pic) != true) cover = pic // (a song tried again: nothing new to tell)
            // (said at each try of a song: while it's tried, however long, the ten minutes till the service goes start over)
            if (waiting || stayed) {
                waiting = true; stayed = false; asleep = false; status = 2
                work.removeCallbacks(gone)
                work.postDelayed(gone, 10 * 60_000L)
            }
            if (first.isEmpty()) refresh(ctx) else state(ctx, first)
        }

        fun state(ctx: Context, s: String) {
            val v = s.split(' ')
            val now = android.os.SystemClock.elapsedRealtime()
            val (s2, t2, d2) = Triple(v.getOrNull(0)?.toIntOrNull() ?: 0, v.getOrNull(1)?.toDoubleOrNull() ?: 0.0, v.getOrNull(2)?.toDoubleOrNull() ?: 0.0)
            val word = v.getOrNull(3)
            if (word == null && tv) return
            val there = word == "tv" || v.getOrNull(4) == "tv"
            val same = tv == there; tv = there
            work.removeCallbacks(gone)
            // (said with the song's last two seconds still sounding: the engine's word as they end isn't the wait's end)
            val said = word == "waits" || word == "offline"
            if (word != null) again = if (said && same && status == 2 && !waiting) now else 0L
            if (word != null || s2 == 2) asleep = word == "offline"
            val waits = said || word == null && s2 == 1 && now - again < 3000
            stayed = word == "stays"
            if (stayed && status == 0) return // (nothing's shown yet, and nothing plays)
            val other = fresh; fresh = false
            if (waits || s2 == 0 && running?.started == true) { // (waits: the first song after the app opened too)
                // (the same song looked for again part-way: at the place it got to)
                if (waits) { status = 2; t = t2; d = d2; running?.note = null } else if (other) { t = 0.0; d = 0.0 } else if (status == 2 && !waiting) t += (now - told) / 1000.0
                waiting = true
                refresh(ctx)
                work.postDelayed(gone, (if (asleep) 100 else 10) * 60_000L)
                return
            }
            val waited = waiting
            waiting = false
            // (said once a second: where the phone would have it by itself, nothing's to be made again — but while Android
            // hasn't let it be the one that sounds, in a call say: asked again)
            val r = running
            if (!waited && same && r != null && r.started && (r.focused || tv || s2 != 2) && s2 == status && d2 == d && kotlin.math.abs(t2 - t - (if (status == 2) (now - told) / 1000.0 else 0.0)) < 1.0) {
                if (s2 == 2) r.hold(true) // (the wake lock's half hour starts over: one long song or episode outlasted it)
                return
            }
            status = s2; t = t2; d = d2; told = now
            if (status != 0) running?.note = null // (the app's here, and says what's playing)
            refresh(ctx)
        }

        /** Android has just let its notification in (Phone.player): there at once, not at the next song. */
        fun allowed(ctx: Context) { if (status != 0) refresh(ctx) }

        // (Core.fromRust, "lyric")
        fun sung(ctx: Context, line: String) { if (line != sung) { sung = line; if (status != 0) refresh(ctx) } }

        // (the app's up: what a car asked for, before it was)
        fun opened() { asked?.let { asked = null; Core.nativeSend("car", it) } }

        // (Core.fromRust, "library": the car's copy of it)
        fun library(ctx: Context, json: String) {
            Car.keep(ctx, json)
            main.post { running?.let { s -> Car.lists(ctx).forEach { s.notifyChildrenChanged(it) } } }
        }

        private val main = android.os.Handler(android.os.Looper.getMainLooper())

        // (the notification, the lock screen and the widget made off the screen's own thread: 15 ms of it at each song, they were)
        val work = android.os.Handler(android.os.HandlerThread("playing").apply { start() }.looper)
        private fun refresh(ctx: Context) = work.post {
            val s = running
            if (s != null && (s.started || status == 0)) s.show()
            else if (status != 0) main.post { // (or only a car looking at it: started now, so it outlives the car's look; from
                // the thread it starts on: asked for while that one's held up, Android ends an app whose service is late)
                Core.act?.let { Phone.player(it) }
                try {
                    ctx.startForegroundService(Intent(ctx, PlaybackService::class.java))
                } catch (e: Exception) { // (out of sight with nothing playing: Android won't start one then)
                    Log.w("NetherFlow", "playback service: $e")
                }
            }
        }
    }

    private lateinit var session: MediaSession
    private lateinit var audio: AudioManager
    private lateinit var focus: AudioFocusRequest
    @Volatile private var focused = false
    @Volatile private var lostAt = 0L // (when another app took the sound for good, our song playing: 0 once its pause is through)
    private var sounding = false // (as last shown: a song playing)
    @Volatile private var focusPaused = false // (paused by a short loss of focus: played again when it comes back)
    private var noisyOn = false
    private val noisy = object : BroadcastReceiver() { // (headphones out: paused, as phones' players do)
        override fun onReceive(c: Context, i: Intent) { focusPaused = false; key("pause") } // (also in a call: not played out loud after it)
    }

    @Volatile private var started = false // (by a song loaded: a car or the phone's controls may only be looking at it)
    private var note: String? = null // (what the car's told meanwhile: open the app first)

    override fun onGetRoot(client: String, uid: Int, hints: Bundle?): BrowserRoot? {
        val ok = Car.trusted(this, client, uid)
        Log.i("NetherFlow", "browse: $client ${if (ok) "the library" else "the controls alone"}")
        if (!ok && Build.VERSION.SDK_INT < 28) return null // (Android 8 can't say later who's asking for a list)
        // (its lists as lists; search by voice and in the car's own search)
        return BrowserRoot(if (ok) Car.ROOT else "none", if (!ok) null else Bundle().apply {
            putBoolean("android.media.browse.SEARCH_SUPPORTED", true)
            putBoolean("android.media.browse.CONTENT_STYLE_SUPPORTED", true)
            putInt("android.media.browse.CONTENT_STYLE_BROWSABLE_HINT", 1)
            putInt("android.media.browse.CONTENT_STYLE_PLAYABLE_HINT", 1)
        })
    }

    // (an app let in to the controls can ask for any list by its name: who's asking is looked at here, not at the door alone)
    override fun onLoadChildren(parent: String, result: Result<MutableList<MediaBrowser.MediaItem>>) {
        val ok = Build.VERSION.SDK_INT < 28 || currentBrowserInfo.let { Car.trusted(this, it.packageName, it.uid) }
        result.sendResult(if (ok) Car.children(this, parent) else mutableListOf())
    }

    // (a car's own ask: to the app if it's open; else said on the car's screen, as the app plays from its own window)
    private fun fromCar(what: String, text: String) {
        if (!Core.alive && android.provider.Settings.canDrawOverlays(this)) { // (Settings › Start by itself in the car: allowed)
            asked = "$what $text"
            note = "Opening NetherFlow"
            startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK).putExtra("nfCar", true))
            return show()
        }
        note = if (Core.alive) null else "Open NetherFlow on your phone first"
        if (note == null) Core.nativeSend("car", "$what $text") else show()
    }

    // While a song plays, the phone's processor and Wi-Fi kept awake: asleep with the screen off, a stream that stalled had
    // nothing to pick it up. Let go the moment it's paused; the processor's for half an hour at most each time (told again
    // at every song), should a "playing" never be taken back — the Wi-Fi's with it.
    private val cpu by lazy { getSystemService(android.os.PowerManager::class.java).newWakeLock(android.os.PowerManager.PARTIAL_WAKE_LOCK, "NetherFlow:playing").apply { setReferenceCounted(false) } }
    @Suppress("DEPRECATION")
    private val wifi by lazy { applicationContext.getSystemService(android.net.wifi.WifiManager::class.java)?.createWifiLock(android.net.wifi.WifiManager.WIFI_MODE_FULL_HIGH_PERF, "NetherFlow:playing")?.apply { setReferenceCounted(false) } }
    private val rest = Runnable { hold(false) }
    private fun hold(on: Boolean) {
        work.removeCallbacks(rest)
        if (on) work.postDelayed(rest, 29 * 60_000L)
        try {
            if (on) { cpu.acquire(30 * 60 * 1000L); wifi?.acquire() } else { if (cpu.isHeld) cpu.release(); wifi?.let { if (it.isHeld) it.release() } }
        } catch (e: RuntimeException) { Log.w("NetherFlow", "awake: $e") } // (never a reason for the notification not to show)
    }

    override fun onCreate() {
        super.onCreate()
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CHANNEL, "Playing", NotificationManager.IMPORTANCE_LOW))
        audio = getSystemService(AudioManager::class.java)
        focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setOnAudioFocusChangeListener { change ->
                Log.i("NetherFlow", "audio focus $change")
                when (change) {
                    AudioManager.AUDIOFOCUS_LOSS -> { if (status == 2) lostAt = android.os.SystemClock.elapsedRealtime(); focused = false; focusPaused = false; key("pause") }
                    // (taken by the speech recognition NetherFlow asked: voice.rs has paused the song itself, and plays it on)
                    AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> if (status == 2 && !Listen.on) { focusPaused = true; key("pause") }
                    AudioManager.AUDIOFOCUS_GAIN -> if (focusPaused) { focusPaused = false; key("play") }
                    // (LOSS_TRANSIENT_CAN_DUCK: Android lowers the music itself)
                }
            }.build()
        session = MediaSession(this, "NetherFlow").apply {
            setCallback(object : MediaSession.Callback() {
                // (a remote's one button while a song's looked for: Android takes it for Play, as nothing sounds yet; it's Pause)
                override fun onMediaButtonEvent(i: Intent): Boolean {
                    @Suppress("DEPRECATION") val e = i.getParcelableExtra<KeyEvent>(Intent.EXTRA_KEY_EVENT)
                    if (!waiting || e?.keyCode != KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE) return super.onMediaButtonEvent(i)
                    if (e.action == KeyEvent.ACTION_DOWN && e.repeatCount == 0) onPause()
                    return true
                }
                override fun onPlay() = if (status == 0) fromCar("play", "") else key("play")
                // (by its place in a list, or by a name: for whoever may see the lists alone — the song's title is there for anybody once it plays)
                private fun may() = Build.VERSION.SDK_INT < 28 || session.currentControllerInfo.let { Car.trusted(this@PlaybackService, it.packageName, it.uid) }
                override fun onPlayFromMediaId(id: String?, extras: Bundle?) { if (may()) fromCar("id", id.orEmpty()) }
                override fun onPlayFromSearch(q: String?, extras: Bundle?) { if (may()) fromCar("search", q.orEmpty()) }
                // (paused by you: not played again when a short interruption ends)
                override fun onPause() { focusPaused = false; key("pause") }
                override fun onStop() { focusPaused = false; key("pause") }
                override fun onSkipToNext() = key("nexttrack")
                override fun onSkipToPrevious() = key("previoustrack")
                override fun onFastForward() = key("seekforward")
                override fun onRewind() = key("seekbackward")
                override fun onSeekTo(pos: Long) = key("seekto ${pos / 1000.0}")
            })
            setSessionActivity(open)
            // (what Android takes for given now, vivo's island still asks for)
            @Suppress("DEPRECATION") setFlags(MediaSession.FLAG_HANDLES_MEDIA_BUTTONS or MediaSession.FLAG_HANDLES_TRANSPORT_CONTROLS)
            isActive = true
        }
        sessionToken = session.sessionToken
        running = this
        work.post { show() }
    }

    /** The notification's own buttons, on Androids before 13; the island's. */
    fun pressed(act: String?) {
        when (act) {
            "play" -> { focusPaused = false; key(if (status == 2) "pause" else "play") }
            "next" -> key("nexttrack")
            "prev" -> key("previoustrack")
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        pressed(intent?.action)
        started = true
        work.post { show() }
        return START_NOT_STICKY
    }

    /** NetherFlow itself, from a tap on the song. */
    val open: PendingIntent get() = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
    fun press(act: String): PendingIntent = PendingIntent.getService(this, act.hashCode(), Intent(this, PlaybackService::class.java).setAction(act), PendingIntent.FLAG_IMMUTABLE)
    private fun action(icon: Int, label: String, act: String) = Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, icon), label, press(act)).build()

    private var saidMeta: List<Any?>? = null
    @Synchronized fun show() {
        if (running !== this) return // (gone meanwhile)
        val playing = status == 2
        // (said only as it changes: the phone's controls and a car's screen read the cover anew for each one)
        val meta = listOf(title, by, album, d, cover)
        if (meta != saidMeta) { saidMeta = meta; session.setMetadata(MediaMetadata.Builder()
            // (a name of its own for every song: a phone's island knows another one by it)
            .putString(MediaMetadata.METADATA_KEY_MEDIA_ID, "$title | $artist")
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, by)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, (d * 1000).toLong())
            .apply { cover?.let { putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) } }
            // (what vivo's island may show of it: its buttons 1, words 2, cover 4, place 16)
            .apply { if (Isle.vivo) putLong("vivomusicmix.media.metadata.support_event", 23) }
            .build()) }
        session.setPlaybackState(PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
                PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO or PlaybackState.ACTION_STOP or
                PlaybackState.ACTION_FAST_FORWARD or PlaybackState.ACTION_REWIND or
                PlaybackState.ACTION_PLAY_FROM_MEDIA_ID or PlaybackState.ACTION_PLAY_FROM_SEARCH)
            .setErrorMessage(note)
            .setState(if (note != null) PlaybackState.STATE_ERROR else if (playing) PlaybackState.STATE_PLAYING else if (status == 0) PlaybackState.STATE_NONE else PlaybackState.STATE_PAUSED, (t * 1000).toLong(), if (playing && !waiting) 1f else 0f, told)
            .build())
        NowPlayingWidget.refresh(this)
        if (!started) return // (only looked at, by a car or the phone's controls: no notification, no sound of its own)
        hold((playing || tv) && !asleep) // (paused on a TV too, for the lock's half hour: the phone asleep, the TV would be lost)
        // (asked for at every Play, not only when it's known to be gone: a phone may keep an app that lost it silent till it
        // asks anew; and again, once a second, while it isn't given. But not while our own pause is still on its way after
        // another app took it for good — half a second, or till the app is back from graphics that don't answer (android.rs,
        // watch) —: asked for then, it was taken straight back, and the other app fell silent)
        // A TV's song sounds there, not here: another app's sound, a call or headphones pulled out are nothing to it.
        val here = playing && !tv
        // (a song a call paused is still to go on, there, as the call ends: the focus says when)
        if (tv && playing) focusPaused = false
        if (tv && focused && !focusPaused) { focused = false; audio.abandonAudioFocusRequest(focus) }
        if (here && (!focused || !sounding) && android.os.SystemClock.elapsedRealtime() - lostAt > 25_000) {
            focused = true // (before it's asked: should another app take it at that moment, the listener's word stands)
            if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) focused = false
        }
        if (!playing) lostAt = 0L // (that pause is through: a Play from here on is somebody's)
        if (here && !sounding) focusPaused = false // (played again before a short loss was over: nothing left to go on with then)
        sounding = here
        val noisyWanted = here || focusPaused // (headphones pulled out during a call count too)
        if (noisyWanted != noisyOn) {
            if (noisyWanted) registerReceiver(noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), RECEIVER_EXPORTED) else unregisterReceiver(noisy)
            noisyOn = noisyWanted
        }
        val press = listOf(action(android.R.drawable.ic_media_previous, "Previous", "prev"),
            action(if (playing) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play, if (playing) "Pause" else "Play", "play"),
            action(android.R.drawable.ic_media_next, "Next", "next"))
        val n = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(title).setContentText(by).setLargeIcon(cover)
            .setContentIntent(open)
            .setOngoing(playing).setShowWhen(false).setVisibility(Notification.VISIBILITY_PUBLIC).setCategory(Notification.CATEGORY_TRANSPORT)
            .apply { press.forEach { addAction(it) } }
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken).setShowActionsInCompactView(0, 1, 2))
            .build()
        try {
            if (Build.VERSION.SDK_INT >= 29) startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK) else startForeground(ID, n)
        } catch (e: Exception) { // (started by another app that's out of sight, as any may: Android says no then; asked anew at the next change)
            Log.w("NetherFlow", "playback service: $e")
            started = false
        }
        Isle.show(this, press)
        if (status == 0) { // (nothing loaded: the service goes — after its start, which Android asks for first)
            started = false
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    // (the app closed — swiped away from the phone's open ones —: the song ends with it, and all of the app: paused, so it
    // fades and its place is kept, what's kept saved, then gone)
    override fun onTaskRemoved(i: Intent?) {
        key("pause")
        Core.nativeSend("shown", "0")
        main.postDelayed({
            status = 0
            Isle.hide(this)
            NowPlayingWidget.refresh(this) // (nothing on: a tap opens the app)
            android.os.Process.killProcess(android.os.Process.myPid())
        }, 500)
    }

    override fun onDestroy() {
        synchronized(this) {
            running = null
            hold(false)
            status = 0
            Isle.hide(this)
            NowPlayingWidget.refresh(this)
            if (noisyOn) unregisterReceiver(noisy)
            noisyOn = false
            if (focused) audio.abandonAudioFocusRequest(focus)
            session.release()
        }
        super.onDestroy()
    }
}
