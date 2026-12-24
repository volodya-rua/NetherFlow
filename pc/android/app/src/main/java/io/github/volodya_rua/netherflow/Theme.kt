// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorProducer
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.scale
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
class Pal(private val bg_: State<Color>, private val a_: State<Color>, private val b_: State<Color>, private val ink_: State<Color>) {
    val bg get() = bg_.value
    val a get() = a_.value
    val b get() = b_.value
    val ink get() = ink_.value
    fun ink(k: Float) = ink_.value.copy(alpha = k)
    fun bg(k: Float) = bg_.value.copy(alpha = k)
    fun a(k: Float) = a_.value.copy(alpha = k)
}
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

// A finger down: a light over what's pressed, and it goes in by `deep` of its size; let go, it springs back.
private data class Pressed(val deep: Float) : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = Node(interactionSource, deep)
    private class Node(val s: InteractionSource, val deep: Float) : Modifier.Node(), DrawModifierNode, CompositionLocalConsumerModifierNode {
        val k = Animatable(0f)
        override fun onAttach() {
            coroutineScope.launch {
                s.interactions.collect {
                    when (it) {
                        is PressInteraction.Press -> launch { k.animateTo(1f, tween(60)) { invalidateDraw() } }
                        // (a quick tap too is seen going in)
                        is PressInteraction.Release, is PressInteraction.Cancel -> launch {
                            if (k.value < 1f) k.animateTo(1f, tween(50)) { invalidateDraw() }
                            k.animateTo(0f, if (deep > 0f) spring(0.45f, 420f, 0.002f) else tween(260)) { invalidateDraw() }
                        }
                    }
                }
            }
        }
        override fun ContentDrawScope.draw() {
            val x = k.value
            if (deep > 0f && x != 0f) scale(1f - deep * x) { this@draw.drawContent() } else drawContent()
            if (x > 0f) drawRect(currentValueOf(LocalPal).ink(0.09f * x.coerceAtMost(1f)))
        }
    }
}

/** Pressed: `f`; held: `held`; `deep`: how far it goes in under a finger. */
fun Modifier.tap(held: (() -> Unit)? = null, on: Boolean = true, deep: Float = 0f, f: () -> Unit) = combinedClickable(null, Pressed(deep), enabled = on, role = Role.Button, onLongClick = held, onClick = f)
