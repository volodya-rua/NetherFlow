// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Density
import androidx.compose.ui.viewinterop.AndroidView
import kotlin.math.roundToInt

// The app's one screen: Kotlin's own (Shell.kt), over the picture the Rust program draws behind it (Core.kt).
class MainActivity : ComponentActivity() {
    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        Core.seeTv(this)
        across(getPreferences(0).getBoolean("side", false))
        enableEdgeToEdge(SystemBarStyle.dark(0), SystemBarStyle.dark(0))
        if (Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false
        volumeControlStream = AudioManager.STREAM_MUSIC
        Core.start(this, saved != null)
        setContent { Screen() }
        if (saved == null) { look(intent); link(intent) } // (made again by Android: what first opened it isn't asked again)
    }

    /** The screen turned across, whichever way up the phone is held; or as it's held. A TV's is always across. */
    fun across(on: Boolean) { requestedOrientation = if (on || Core.tv) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED }

    // (shown or out of sight: out of sight the app's own work runs with nothing drawn)
    override fun onStart() { super.onStart(); Core.nativeSend("shown", "1"); Isle.seen(this, true); Phone.tell() }
    override fun onStop() { Listen.left(); Core.nativeSend("shown", "0"); Isle.seen(applicationContext, false); super.onStop() }
    override fun onDestroy() { if (Core.act === this) Core.act = null; super.onDestroy() }

    override fun dispatchTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) Ui.finger = androidx.compose.ui.geometry.Offset(e.x, e.y)
        Images.touched = e.actionMasked != MotionEvent.ACTION_UP && e.actionMasked != MotionEvent.ACTION_CANCEL
        return super.dispatchTouchEvent(e)
    }

    // (the phone's own volume at its most: its keys go on with the app's, 10 % a press, to 300 % — and come down through it first)
    override fun dispatchKeyEvent(e: KeyEvent): Boolean {
        if (Tv.key(e)) return true
        val up = e.keyCode == KeyEvent.KEYCODE_VOLUME_UP
        if (up || e.keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) {
            val m = getSystemService(AudioManager::class.java)
            // (not in a call, nor with the song on a TV: the keys are theirs)
            if (m.mode == AudioManager.MODE_NORMAL && !Ui.cast && m.getStreamVolume(AudioManager.STREAM_MUSIC) >= m.getStreamMaxVolume(AudioManager.STREAM_MUSIC) && if (up) Ui.loud < 3f else Ui.loud > 1f) {
                if (e.action == KeyEvent.ACTION_DOWN) {
                    val to = ((Ui.loud * 10).roundToInt() + if (up) 1 else -1) / 10f
                    Ui.louder(if (up) to else maxOf(1f, to))
                    Ui.toast = Toast("Volume ${(Ui.loud * 100).roundToInt()}%", "${System.nanoTime()}") // (Android's own bar stays full: how loud, said)
                }
                return true
            }
        }
        return super.dispatchKeyEvent(e)
    }

    /** The whole screen, or not: the phone's own bars away, a swipe from an edge shows them for a moment. */
    fun full() {
        Ui.full = !Ui.full
        androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).run {
            systemBarsBehavior = androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            val bars = androidx.core.view.WindowInsetsCompat.Type.systemBars()
            if (Ui.full) hide(bars) else show(bars)
        }
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (code == Files.SAVE) Files.allowed(this, got.firstOrNull() == PackageManager.PERMISSION_GRANTED)
        if (code == Phone.NOTES || code == Phone.PLAYER) Phone.answered(this, got.firstOrNull() == PackageManager.PERMISSION_GRANTED, code == Phone.NOTES)
        if (code == Listen.ASK) Listen.answered(this, got.firstOrNull() == PackageManager.PERMISSION_GRANTED)
    }

    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); look(intent); if (!Install.answer(this, intent)) link(intent) }

    // (any app may send something in it that only that app can read: before Android 13 the first look at any of it fails
    // then, and only the first. It's this one, so NetherFlow doesn't end by it)
    private fun look(i: Intent?) { runCatching { i?.hasExtra("") } }

    // (a NetherFlow link opened with the app — a shared song or playlist —, or words shared to it: to the app)
    private fun link(i: Intent?) {
        if (i?.getBooleanExtra("nfCar", false) == true) { moveTaskToBack(true); return } // (opened by a car's pick: the phone stays as it was, and nothing more is opened out of sight)
        if (i?.getStringExtra("nfOpen") == "update") { Core.press("shut"); Core.press("settings") } // (an update's notification tapped: opened, never shut by it)
        val u = when (i?.action) {
            Intent.ACTION_VIEW -> i.dataString
            Intent.ACTION_SEND -> i.getStringExtra(Intent.EXTRA_TEXT)
            else -> null
        } ?: return
        Core.nativeSend("link", u.trim())
    }

    @Suppress("OVERRIDE_DEPRECATION", "DEPRECATION")
    override fun onActivityResult(code: Int, result: Int, data: Intent?) {
        super.onActivityResult(code, result, data)
        if (code == Files.PICK) Files.picked(this, data.takeIf { result == RESULT_OK })
    }
}

@Composable
private fun Screen() {
    val pal = pal(Ui.look)
    val d = LocalDensity.current
    // (the clock and the battery over a light mood: dark; so the phone's buttons, over the page's own ground)
    val page = rgb(Ui.look.bg).luminance() > 0.5f
    val light = Ui.whole ?: Ui.bars?.second ?: page; val foot = Ui.whole ?: page
    LaunchedEffect(light, foot) { val ink = { dark: Boolean -> if (dark) SystemBarStyle.light(0, 0) else SystemBarStyle.dark(0) }; Core.act?.let { it.enableEdgeToEdge(ink(light), ink(foot)) } }
    // (a part of the screen, another app beside it: whether a magazine's page has the room — Rust asks too)
    val win = LocalWindowInfo.current.containerSize; val dp = d.density * Ui.look.size
    val small = win.width > 0 && !roomy(win.width / dp, win.height / dp)
    Ui.small = small // (now, not after: the pages under this ask for it in the same go)
    LaunchedEffect(small) { Core.nativeSend("small", if (small) "1" else "0") }
    // (Side by side: its cover and its lyrics beside each other want the screen across, from the next start too; the
    // layout is edited upright)
    val side = Ui.look.side; val told = Ui.look.name.isNotEmpty()
    LaunchedEffect(side, told, Lay.edit) { if (told) Core.act?.let { it.getPreferences(0).edit().putBoolean("side", side).apply(); it.across(side && !Lay.edit) } }
    CompositionLocalProvider(LocalPal provides pal, LocalDensity provides Density(d.density * Ui.look.size, d.fontScale.coerceIn(0.85f, 1.25f))) {
        Box(Modifier.fillMaxSize()) {
            AndroidView({ c ->
                SurfaceView(c).apply {
                    holder.addCallback(object : SurfaceHolder.Callback {
                        override fun surfaceCreated(h: SurfaceHolder) {}
                        override fun surfaceChanged(h: SurfaceHolder, format: Int, w: Int, t: Int) = Core.nativeSurface(h.surface, w, t, display?.refreshRate ?: 60f)
                        override fun surfaceDestroyed(h: SurfaceHolder) = Core.nativeSurface(null, 0, 0, 0f)
                    })
                }
            }, Modifier.fillMaxSize())
            // (the start's own film, drawn by Rust: the screens come in as it goes; a touch skips it)
            val seen by animateFloatAsState(if (Ui.intro) 0f else 1f, tween(600), label = "seen")
            if (!Ui.intro || Ui.pages.isNotEmpty()) Box(Modifier.fillMaxSize().graphicsLayer { alpha = seen; compositingStrategy = CompositingStrategy.ModulateAlpha }) { Shell() }
            Warm()
            if (Ui.intro) Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { Core.nativeSend("touch", "0 0") } })
        }
    }
}
