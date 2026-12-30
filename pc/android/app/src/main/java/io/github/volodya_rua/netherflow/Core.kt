// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Surface
import android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
import java.util.concurrent.Executors

// The Rust program under the screens (pc/src/android.rs): the music, the library, search, lyrics, settings, and what's
// drawn behind the screens. Both ways:
//   Rust → Kotlin: fromRust(kind, data), on Rust's own threads
//   Kotlin → Rust: nativeSend(kind, data); a press is press(word) — phone.rs says the words
object Core {
    init { System.loadLibrary("netherflow_android") }

    @JvmStatic external fun nativeStart(context: Context, files: String, ppp: Float)
    @JvmStatic external fun nativeSend(kind: String, data: String)
    @JvmStatic external fun nativeSurface(surface: Surface?, w: Int, h: Int, hz: Float)
    @JvmStatic external fun nativeCover(art: String, px: Int): ByteArray?

    @Volatile var alive = false // (the Rust program is running: a car's ask can be played)
    @Volatile var act: MainActivity? = null
    @Volatile private var app: Context? = null
    val main = Handler(Looper.getMainLooper())
    private val reader = Executors.newSingleThreadExecutor()
    // (finding TVs and speakers: Wi-Fi lets group packets in only while an app holds this — cast/dev.rs, udp)
    private val wifi by lazy { (app!!.getSystemService(Context.WIFI_SERVICE) as WifiManager).createMulticastLock("NetherFlow casting").apply { setReferenceCounted(true) } }

    /** `again`: Android made the screen anew (its colours changed, a language): it goes on as it was, with no opening. */
    fun start(a: MainActivity, again: Boolean) {
        act = a
        val ppp = a.resources.displayMetrics.density
        // (opened afresh with the music still on: everything said again, and the start's film played, as at every opening)
        if (app != null) { if (!again) Ui.intro = true; return nativeSend("all", if (again) "" else "film") }
        app = a.applicationContext
        Ui.ppp = ppp
        Phone.start(a.applicationContext)
        // (whose store is searched first: search.rs, country)
        android.system.Os.setenv("LANG", "en_" + java.util.Locale.getDefault().country, true)
        nativeStart(a.applicationContext, a.filesDir.path, ppp)
        if (tv) nativeSend("tv", if (hears) "1" else "deaf")
    }

    fun press(word: String) { if (word.isNotEmpty()) nativeSend("do", word) }
    fun press(word: String, value: String) { if (word.isNotEmpty()) nativeSend("do", "$word=$value") }
    /** Likely pressed next, a finger or the remote on it for a moment now: what it would play or open is made ready (Rust's ahead.rs). */
    fun near(word: String) = nativeSend("near", word)

    // The song rows on the screen, by their ⋯'s words: told once their list has stood still a moment — one flicked past
    // never is. Rust looks up whether they have lyrics (lyrics.rs) and says so: Ui.marks.
    private val rows = ArrayList<String>()
    private val tell = Runnable { nativeSend("rows", rows.distinct().joinToString(" ")) }
    fun row(menu: String, on: Boolean) { if (on) rows += menu else rows -= menu; main.removeCallbacks(tell); main.postDelayed(tell, 200) }

    /** This is a TV (Android TV, Google TV, a TV box, a Fire TV): the one place that says so, told to Rust too. */
    @Volatile var tv = false; private set
    var debug = false; private set
    private var hears = true // (something to speak into, and to know the words by)
    // (a test build only: `am start … --ez nfTv true` makes a phone's emulator one)
    fun seeTv(a: MainActivity) {
        val pm = a.packageManager
        debug = a.applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0
        tv = a.getSystemService(android.app.UiModeManager::class.java).currentModeType == android.content.res.Configuration.UI_MODE_TYPE_TELEVISION
            || pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_LEANBACK) || pm.hasSystemFeature("amazon.hardware.fire_tv")
            || debug && a.intent?.getBooleanExtra("nfTv", false) == true
        Isle.test = if (debug) a.intent?.getStringExtra("nfIsle").orEmpty() else ""
        hears = pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_MICROPHONE) && android.speech.SpeechRecognizer.isRecognitionAvailable(a)
    }

    private fun ui(f: (MainActivity) -> Unit) { main.post { act?.let(f) } }

    @Suppress("unused") // (called from Rust)
    @JvmStatic fun fromRust(kind: String, data: String) {
        alive = true
        val c = app ?: return
        when (kind) {
            "theme", "now", "page", "sheet", "ahead", "lay", "toast", "marks" -> reader.execute { Ui.take(kind, data) }
            "player" -> main.post { Ui.asked++ }
            "low" -> main.post { Ui.low++ }
            "edit" -> main.post { Lay.edit = true }
            "drawn" -> main.post { Ui.drawn = true }
            "intro" -> main.post { Ui.intro = data == "1" }
            "hello" -> { nativeSend("hello", "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), ${Build.MODEL}"); PlaybackService.opened() }
            "lyric" -> Phone.line(c, data)
            "kick" -> Phone.kick(data.toFloat())
            "notify" -> Phone.notify(c, data)
            "phone" -> ui { Phone.ask(it, data) }
            "warm" -> Images.warm(data)
            "covers" -> Images.again()
            "library" -> PlaybackService.library(c, data)
            "meta" -> PlaybackService.meta(c, data)
            "state" -> PlaybackService.state(c, data)
            "awake" -> ui { if (data == "1") it.window.addFlags(FLAG_KEEP_SCREEN_ON) else it.window.clearFlags(FLAG_KEEP_SCREEN_ON) }
            "leave" -> ui { it.moveTaskToBack(true) }
            "open" -> ui {
                try { it.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(data)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                catch (e: Exception) { Log.w("NetherFlow", "open: $e") }
            }
            "share" -> ui { it.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, data), null)) }
            "install" -> ui { Install.apk(it, data) }
            "pick" -> ui { Files.pick(it, data) }
            "gallery" -> ui { Files.gallery(it, data) }
            "copypicture" -> ui { Files.copyPicture(it) }
            "multicast" -> if (data == "1") wifi.acquire() else if (wifi.isHeld) wifi.release()
            "listen" -> ui { if (data == "1") Listen.start(it) else Listen.stop() }
            "copy" -> main.post { c.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("NetherFlow", data)) }
        }
    }

    // The frost's picture (Frost.kt): what Rust draws, blurred, w × h as RGBA — lent, copied before this returns —, Glass's
    // much softer one after it (w2 × h2); 0 × 0: that one isn't there. The page's colour (r, g, b) and how much of it lies
    // over the backdrop (k).
    @Suppress("unused") // (called from Rust: android.rs, frost_out)
    @JvmStatic fun frost(b: java.nio.ByteBuffer, w: Int, h: Int, w2: Int, h2: Int, r: Float, g: Float, bl: Float, k: Float): Boolean =
        Frost.took(b, w, h, w2, h2, androidx.compose.ui.graphics.Color(r.coerceIn(0f, 1f), g.coerceIn(0f, 1f), bl.coerceIn(0f, 1f), k.coerceIn(0f, 1f)))

    // A picture Rust's own reader isn't built for (WebP, GIF, HEIC…): Android's decoder, its first frame — the width and
    // height (4 bytes each), then RGBA; `premul`: colours multiplied by their cover. Null if it can't be read.
    @Suppress("unused") // (called from Rust: android.rs, picture)
    @JvmStatic fun picture(b: ByteArray, premul: Boolean): ByteArray? {
        val o = android.graphics.BitmapFactory.Options().apply { inPremultiplied = premul; inPreferredConfig = android.graphics.Bitmap.Config.ARGB_8888 }
        val bm = android.graphics.BitmapFactory.decodeByteArray(b, 0, b.size, o) ?: return null
        val bm2 = if (bm.config == android.graphics.Bitmap.Config.ARGB_8888) bm else bm.copy(android.graphics.Bitmap.Config.ARGB_8888, false)
        val out = java.nio.ByteBuffer.allocate(8 + bm2.width * bm2.height * 4)
        out.putInt(bm2.width).putInt(bm2.height)
        bm2.copyPixelsToBuffer(out)
        return out.array()
    }

    // A story's video (StoryVideo.kt), one step: `at`'s low byte says which, the rest is its moment in microseconds.
    // Null: done; else why not (as text) — or, reading one back, its picture.
    @Suppress("unused") // (called from Rust: android.rs, story)
    @JvmStatic fun story(b: ByteArray, at: Long): ByteArray? {
        val us = at shr 8
        return try {
            when ((at and 255).toInt()) {
                0 -> String(b).split("\n").let { v -> StoryVideo.open(v[0], v[1].toInt(), v[2].toInt(), v[3].toInt(), v[4].toInt(), v[5].toInt()) }
                1 -> StoryVideo.frame(b, us)
                2 -> StoryVideo.sound(b, us)
                3 -> StoryVideo.finish()
                4 -> StoryVideo.close()
                else -> return StoryVideo.read(String(b), us)
            }
            null
        } catch (e: Exception) {
            Log.w("NetherFlow", "story video", e)
            (e.message ?: e.javaClass.simpleName).toByteArray()
        }
    }
}
