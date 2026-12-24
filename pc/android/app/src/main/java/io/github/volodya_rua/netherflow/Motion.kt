// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.FloatState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.exp

// How things move: the computer's own springs and times (pc/src/motion.rs, smooth.rs). A change's clock starts on its
// first drawn picture, and a late picture moves it a thirtieth of a second at most: it never jumps.

private const val ROUND = 6.2831855f
private const val MOST = 1f / 30

/** A critically damped spring on its way from 0 to 1, `t` seconds in, `response` its period: never past 1. */
fun settle(t: Float, response: Float): Float {
    if (t <= 0f) return 0f
    val w = ROUND / response * t
    val left = (1f + w) * exp(-w)
    return if (left < 1f / 512) 1f else 1f - left
}

/** Each picture's seconds since a change's first, for `till` of them (less motion asked for: there at once). */
suspend fun clock(till: Float, f: (Float) -> Unit) {
    if (!Ui.look.motion) return f(till)
    var t = 0f; var last = 0L
    while (t < till) withFrameNanos { n -> if (last != 0L) t += ((n - last) / 1e9f).coerceAtMost(MOST); last = n; Images.moved = android.os.SystemClock.uptimeMillis(); f(t) }
}

/** A damped spring: turned back mid-way it keeps its place and its speed. Opening: a fifth of a second, a whisper
 *  past the mark; closing: quicker, never past (a phone's, quicker than the computer's: the user's word). */
class Sprung(at: Float) {
    var x by mutableFloatStateOf(at)
    private var v = 0f
    fun put(at: Float) { x = at; v = 0f }
    suspend fun open(to: Float, speed: Float = v) = to(to, 0.24f, 0.9f, speed)
    suspend fun close(to: Float, speed: Float = v) = to(to, 0.17f, 1f, speed)
    suspend fun to(to: Float, response: Float, damping: Float, speed: Float = v) {
        if (!Ui.look.motion) return put(to)
        v = speed
        var last = 0L
        while (withFrameNanos { n -> val dt = if (last == 0L) 0f else ((n - last) / 1e9f).coerceAtMost(MOST); last = n; Images.moved = android.os.SystemClock.uptimeMillis(); step(to, response, damping, dt) }) {}
    }
    private fun step(to: Float, response: Float, damping: Float, dt: Float): Boolean {
        val w = ROUND / response; val n = ceil(dt * 240).toInt().coerceAtLeast(1); val h = dt / n
        var p = x
        repeat(n) { v += (-w * w * (p - to) - 2 * damping * w * v) * h; p += v * h }
        if (dt > 0f && abs(p - to) < 1e-3f && abs(v) < 1e-2f) { p = to; v = 0f }
        x = p
        return p != to || v != 0f
    }
}

/** A turning, `secs` a round, in rounds (seven of them, then again: whole ones for the play button's cover too): 60 steps a second at most — a faster screen has nothing more to show of it, and
 *  each step draws the screens again. */
@Composable
fun turning(on: Boolean, secs: Float, steps: Int = 60, hidden: () -> Boolean = { false }): FloatState {
    val at = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(on && Ui.look.motion) {
        if (!on || !Ui.look.motion) return@LaunchedEffect
        val least = 1_000_000_000L / steps - 2_000_000
        var last = 0L
        while (true) withFrameNanos { n -> if (last == 0L) last = n else if (n - last >= least && !hidden()) { at.floatValue = (at.floatValue + (n - last) / 1e9f / secs) % 7f; last = n } }
    }
    return at
}

/** The pages' change: the one open, the one it takes the place of ("": none, at rest), the seconds since. */
class Turn {
    var key by mutableStateOf("")
    var was by mutableStateOf("")
    var t by mutableFloatStateOf(9f)
    var back = false       // (to one it came from: the way it came)
    var seen = 1f          // (how much of the one that goes was seen as this began)
    var tall = 1f
    private val path = ArrayList<String>()

    fun to(k: String) {
        if (k == key) return
        seen = if (was.isEmpty()) 1f else settle(t, ROW)
        val i = path.indexOf(k)
        back = i >= 0
        if (i >= 0) while (path.size > i + 1) path.removeAt(path.lastIndex) else path.add(k)
        was = key; key = k; t = if (was.isEmpty()) 9f else 0f
    }
    val moving get() = was.isNotEmpty()
}
const val ROW = 0.3f     // (a row's own coming in)
const val SETTLE = 0.45f // (home's parts, one after another, 50 ms apart)
/** The page something is in, for its coming in (null: in a panel). */
class Here(val turn: Turn, val key: String) { val coming get() = turn.moving && turn.key == key }
val LocalHere = staticCompositionLocalOf<Here?> { null }

/** A part of a page that comes: risen to its place, those at the top a hair ahead (the computer's). */
@Composable
fun Rise(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val h = LocalHere.current
    if (h == null) return if (modifier === Modifier) content() else Box(modifier) { content() }
    val at = remember { floatArrayOf(0f) }
    Box(modifier.onPlaced { if (h.coming) at[0] = it.positionInRoot().y }.graphicsLayer {
        compositingStrategy = CompositingStrategy.ModulateAlpha
        if (h.coming) {
            val c = settle(h.turn.t - 0.08f * (at[0] / h.turn.tall).coerceIn(0f, 1f), ROW)
            alpha = c; translationY = (if (h.turn.back) 12 else 28).dp.toPx() * (1f - c)
        }
    }) { content() }
}
