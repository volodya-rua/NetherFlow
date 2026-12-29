// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorProducer
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

// The app's looks: its three faces, and the mood's four colours — read as things are drawn, so a mood gliding into
// another draws again and composes nothing.
class Pal(private val bg_: State<Color>, private val a_: State<Color>, private val b_: State<Color>, private val ink_: State<Color>, base: Pal? = null) {
    val bg get() = bg_.value
    val a get() = a_.value
    val b get() = b_.value
    val ink get() = ink_.value
    /** The ink, part see-through — in Glass a little less: words lie on what shows through it. */
    fun ink(k: Float) = ink_.value.copy(alpha = if (glassy > 0) k + (1 - k) * 0.3f * ((k - 0.14f) / 0.26f).coerceIn(0f, 1f) else k)
    fun bg(k: Float) = bg_.value.copy(alpha = k)
    fun a(k: Float) = a_.value.copy(alpha = k)
    /** (a TV) The colours of a row the remote's on (Tv.kt fills it): the ground's, or a theme's own; `base`: as they were. */
    fun lit() = when (skin) { "" -> lit; "Spider", "Redline" -> white; "Blocks" -> sun; else -> this }
    val base: Pal = base ?: this
    private val lit by lazy { Pal(a_, bg_, bg_, bg_, this) }
    private val white by lazy { Pal(bg_, WHITE, WHITE, WHITE, this) }
    private val sun by lazy { Pal(bg_, mutableStateOf(Color(0xffffffa0)), b_, WHITE, this) }
}
private val WHITE = mutableStateOf(Color.White)
val LocalPal = staticCompositionLocalOf<Pal> { error("no colours") }
fun rgb(c: Int) = Color(0xFF000000.toInt() or c)

@Composable
fun pal(l: Look): Pal {
    val t = tween<Color>(600)
    val bg = animateColorAsState(rgb(l.bg), t, label = "bg"); val a = animateColorAsState(rgb(l.a), t, label = "a")
    val b = animateColorAsState(rgb(l.b), t, label = "b"); val ink = animateColorAsState(rgb(l.ink), t, label = "ink")
    return remember { Pal(bg, a, b, ink) }
}

val OUT = CubicBezierEasing(0.2f, 0.9f, 0.3f, 1f) // (the app's own: quick off, soft in)

private val Poster = FontFamily(Font(R.font.anton))
private val SerifI = FontFamily(Font(R.font.serif_italic, FontWeight.Normal, FontStyle.Italic))
private val Mono = FontFamily(Font(R.font.mono_light, FontWeight.Light), Font(R.font.mono), Font(R.font.mono_medium, FontWeight.Medium))
fun serif(size: TextUnit): TextStyle {
    val f = faces ?: return TextStyle(fontFamily = SerifI, fontStyle = FontStyle.Italic, fontSize = size, lineHeight = 1.14.em)
    return if (skin == "Tactical" || skin == "Ops") TextStyle(fontFamily = f.upright, fontSize = size, letterSpacing = 0.01.em, lineHeight = 1.14.em) else TextStyle(fontFamily = f.italic, fontSize = size, lineHeight = 1.14.em)
}
/** The app's name and a song's: in Tactical's poster face, as the computer's. */
fun name(size: TextUnit) = if (skin == "Tactical") poster(size).copy(letterSpacing = 0.03.em) else serif(size)
fun named(t: String) = if (skin == "Tactical" || skin == "Ops") t.uppercase() else t
val MID = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None)
fun poster(size: TextUnit) = TextStyle(fontFamily = faces?.poster ?: Poster, fontSize = size, lineHeight = 0.98.em, lineHeightStyle = MID)
fun line(size: TextUnit) = TextStyle(fontFamily = SerifI, fontStyle = FontStyle.Italic, fontSize = size, lineHeight = 0.96.em, letterSpacing = (-0.035).em, lineHeightStyle = MID) // (home's second line)
fun mono(size: TextUnit, bold: Boolean = false) = faces?.let { TextStyle(fontFamily = it.mono, fontSize = size * it.k, letterSpacing = 0.03.em, lineHeight = LH()) } ?: TextStyle(fontFamily = Mono, fontWeight = if (bold) FontWeight.Medium else FontWeight.Normal, fontSize = size, letterSpacing = 0.04.em, lineHeight = 1.6.em)
private fun LH() = if (skin == "Blocks") 1.25.em else 1.6.em
val SMALL get() = mono(10.sp) // (a note: as written, not in capitals)

/** A label: the mono face's capitals, wide apart (the computer's lbl). */
fun caps(size: TextUnit, bold: Boolean = false, ls: Float = 0.12f): TextStyle = faces?.let { TextStyle(fontFamily = it.mono, fontSize = size * it.k, letterSpacing = wide.em, lineHeight = LH()) } ?: TextStyle(fontFamily = Mono, fontWeight = if (bold) FontWeight.Medium else FontWeight.Light, fontSize = size, letterSpacing = ls.em, lineHeight = 1.6.em)

@Composable
fun Caps(t: String, modifier: Modifier = Modifier, size: TextUnit = 10.5.sp, bold: Boolean = false, lines: Int = 1, align: TextAlign = TextAlign.Start, ls: Float = 0.12f, color: (() -> Color)? = null) =
    Txt(t.uppercase(), caps(size, bold, ls), modifier, lines, align, color)

@Composable
fun Txt(t: String, style: TextStyle, modifier: Modifier = Modifier, lines: Int = 1, align: TextAlign = TextAlign.Start, color: (() -> Color)? = null) {
    val pal = LocalPal.current
    val low = if (skin.isEmpty() || style.shadow != null) null else under(LocalRoom.current.panel, false, androidx.compose.ui.platform.LocalDensity.current.density)
    BasicText(t, modifier, if (align == TextAlign.Start && low == null) style else style.copy(textAlign = align, shadow = low ?: style.shadow), maxLines = lines, overflow = TextOverflow.Ellipsis, color = ColorProducer { color?.invoke() ?: pal.ink })
}

// Pressed, by a finger or a TV's remote: a light over it, and it goes in by `deep` of its size; let go, it springs back.
abstract class Press(var deep: Float) : Modifier.Node(), DrawModifierNode, CompositionLocalConsumerModifierNode {
    private val k = Animatable(0f)
    fun down() { coroutineScope.launch { k.animateTo(1f, tween(60)) { invalidateDraw() } } }
    // (a quick tap too is seen going in)
    fun up() {
        coroutineScope.launch {
            if (k.value < 1f) k.animateTo(1f, tween(50)) { invalidateDraw() }
            k.animateTo(0f, if (deep > 0f) spring(0.45f, 420f, 0.002f) else tween(260)) { invalidateDraw() }
        }
    }
    protected fun ContentDrawScope.pressed() {
        val x = k.value
        if (deep > 0f && x != 0f) scale(1f - deep * x) { this@pressed.drawContent() } else drawContent()
        if (x > 0f) drawRect(currentValueOf(LocalPal).ink(0.09f * x.coerceAtMost(1f)))
    }
}
private data class Pressed(val deep: Float) : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = Node(interactionSource, deep)
    private class Node(val s: InteractionSource, deep: Float) : Press(deep) {
        override fun onAttach() { coroutineScope.launch { s.interactions.collect { when (it) { is PressInteraction.Press -> down(); is PressInteraction.Release, is PressInteraction.Cancel -> up() } } } }
        override fun ContentDrawScope.draw() = pressed()
    }
}

/** Pressed: `f`; held: `held`; `deep`: how far it goes in under a finger. On a TV the remote stops at it (Tv.kt); `lit`: a row;
 *  `go`: its press's word, where what it plays or opens is made ready before it (near). */
fun Modifier.tap(held: (() -> Unit)? = null, on: Boolean = true, deep: Float = 0f, lit: MutableState<Boolean>? = null, first: Boolean = false, last: Boolean = false, go: String = "", f: () -> Unit) =
    combinedClickable(null, Pressed(deep), enabled = on, role = Role.Button, onLongClick = held, onClick = f).then(if (on) Modifier.spot(held, deep, first, last, lit = lit, fill = lit != null, near = go, f = f) else Modifier).near(go)

// A finger come down on it, and there still 40 ms on — a scroll's has moved by then —: told (Core.near)
private fun Modifier.near(go: String) = if (go.isEmpty() || Core.tv) this else pointerInput(go) {
    awaitEachGesture {
        val at = awaitFirstDown(false).position
        val gone = withTimeoutOrNull(40) {
            do { val e = awaitPointerEvent().changes } while (e.any { it.pressed } && (e[0].position - at).getDistance() < viewConfiguration.touchSlop / 2)
        }
        if (gone == null) Core.near(go)
    }
}
