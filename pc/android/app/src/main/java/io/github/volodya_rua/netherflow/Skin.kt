// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.graphics.Typeface
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageShader
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextGeometricTransform
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

// The themes' own looks on the phone's screens, as the computer draws them (themes.rs, themes/look.rs — every number
// theirs): their letters, their buttons and panels, the shape of their play button. No theme on: the app's own look.

val skin get() = Ui.look.skin

/** A theme's letters: the files Rust hands over (its poster face, its second upright and italic, its small one). */
class Faces(val poster: FontFamily, val upright: FontFamily, val italic: FontFamily, val mono: FontFamily, val small: Typeface, val k: Float)
private val files = HashMap<String, Typeface>()
private fun file(path: String) = files.getOrPut(path) { runCatching { Typeface.createFromFile(path) }.getOrDefault(Typeface.DEFAULT) }
val faces: Faces? by derivedStateOf {
    val l = Ui.look
    if (l.faces.size < 4) null else l.faces.map { FontFamily(file(it)) }.let { Faces(it[0], it[1], it[2], it[3], file(l.faces[3]), l.mk) }
}
val wide get() = when (skin) { "Stickman" -> 0.02f; "Spider" -> 0.04f; "Blocks" -> 0.03f; "Ops" -> 0.08f; else -> 0.1f } // (a label's letters apart)

private val W = Color.White
private val K = Color.Black
private val STONE = Color(30, 30, 30, 191)
/** What's drawn under a page's words (Blocks'), under a song's name (Spider's). */
fun under(panel: Boolean, name: Boolean, d: Float): Shadow? = when {
    skin == "Blocks" && !panel -> Shadow(STONE, Offset(2 * d, 2 * d), 0f)
    skin == "Spider" && name -> Shadow(K, Offset(2 * d, 2 * d), 0f)
    skin == "Ops" && !panel -> Shadow(K.copy(alpha = 0.45f), Offset(0f, d), 0f)
    else -> null
}

// ---------- shapes ----------

private val HAND = floatArrayOf(255f, 14f, 14f, 225f, 225f, 14f, 14f, 255f) // (a corner's two radii each, from the top left round)
private val HAND2 = floatArrayOf(14f, 255f, 225f, 14f, 14f, 225f, 255f, 14f)
private fun hand(c: FloatArray, z: Size, d: Float): Path {
    val f = minOf(z.width / (c[0] + c[2]), z.height / (c[3] + c[5]), z.width / (c[4] + c[6]), z.height / (c[7] + c[1])).coerceAtMost(d)
    val r = List(4) { CornerRadius(c[it * 2] * f, c[it * 2 + 1] * f) }
    return Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, z), r[0], r[1], r[2], r[3])) }
}
private fun poly(vararg p: Float) = Path().apply { moveTo(p[0], p[1]); for (i in 2 until p.size step 2) lineTo(p[i], p[i + 1]); close() }
private fun round(z: Size, r: Float) = Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, z), CornerRadius(r))) }
private class Grown(val q: () -> Float) : Shape { override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) = Outline.Rounded(RoundRect(Rect(Offset.Zero, size), CornerRadius(q()))) }
private class Made(val f: (Size, Float) -> Path) : Shape { override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) = Outline.Generic(f(size, density.density)) }

/** A picture's corners: square in Blocks and Tactical, the app's own `r` otherwise. */
fun corner(r: Dp): Shape = if (skin == "Blocks" || skin == "Tactical") RoundedCornerShape(0.dp) else RoundedCornerShape(r)

// ---------- the textures ----------

private val tiles = HashMap<String, ShaderBrush>()
private fun tile(key: String, side: Float, f: (Float, Float) -> Int): ShaderBrush = tiles.getOrPut("$key $side") {
    val n = side.toInt().coerceAtLeast(1)
    val b = android.graphics.Bitmap.createBitmap(IntArray(n * n) { f((it % n + 0.5f) / n, (it / n + 0.5f) / n) }, n, n, android.graphics.Bitmap.Config.ARGB_8888)
    ShaderBrush(ImageShader(b.asImageBitmap(), TileMode.Repeated, TileMode.Repeated))
}
private val GREYS = longArrayOf(0x7b7b7b, 0x6f6f6f, 0x868686, 0x747474, 0x6a6a6a, 0x818181, 0x5f5f5f).let { g -> var s = 11L; IntArray(256) { s = s * 16807 % 2147483647; (0xFF000000 or g[(s % 7).toInt()]).toInt() } }
private fun DrawScope.stone(at: Offset, z: Size, tint: Color) = drawRect(tile("stone", 48 * density) { x, y -> GREYS[(y * 16).toInt() * 16 + (x * 16).toInt()] }, at, z, colorFilter = ColorFilter.tint(tint, BlendMode.Modulate))
private fun DrawScope.dots(p: Path) = drawPath(p, tile("dots", 7 * density) { x, y ->
    val a = 0.12f * ((1.336f - sqrt((x - 0.5f) * (x - 0.5f) + (y - 0.5f) * (y - 0.5f)) * 7f) / 0.3f).coerceIn(0f, 1f)
    android.graphics.Color.argb((a * 255).toInt(), 255, 45, 85)
})
private fun DrawScope.carbon(p: Path) = drawPath(p, tile("carbon", 4 * 1.41421f * density) { x, y ->
    var c = floatArrayOf(16f, 17f, 20f)
    if ((2 - x - y) * 4 % 4 < 2) c = FloatArray(3) { c[it] * 0.65f }
    if ((x - y + 1) * 4 % 4 < 2) c = FloatArray(3) { c[it] * 0.965f + 9f }
    android.graphics.Color.rgb(c[0].toInt(), c[1].toInt(), c[2].toInt())
})
private fun DrawScope.bevel(o: Offset, z: Size, l: Float, t: Float, light: Color, r: Float, b: Float, dark: Color) {
    val d = density
    drawRect(dark, Offset(o.x + z.width - r * d, o.y), Size(r * d, z.height)); drawRect(dark, Offset(o.x, o.y + z.height - b * d), Size(z.width - r * d, b * d))
    drawRect(light, o, Size(z.width, t * d)); drawRect(light, Offset(o.x, o.y + t * d), Size(l * d, z.height - t * d))
}
private fun DrawScope.down(p: Path, vararg c: Pair<Float, Color>) = drawPath(p, Brush.verticalGradient(*c, startY = 0f, endY = size.height))

// ---------- the buttons ----------

enum class Key { SEG, PILL, GHOST }
private fun shape(k: Key, z: Size, d: Float): Path = when (skin) {
    "Stickman" -> hand(HAND2, z, d)
    "Spider" -> round(z, 4 * d)
    "Tactical" -> if (k == Key.SEG) poly(0f, 0f, z.width, 0f, z.width, z.height, 0f, z.height) else poly(0f, 0f, z.width, 0f, z.width, z.height - 8 * d, z.width - 8 * d, z.height, 0f, z.height)
    "Ops" -> round(z, 3 * d)
    "Redline" -> poly(10 * d, 0f, z.width, 0f, z.width - 10 * d, z.height, 0f, z.height)
    else -> poly(0f, 0f, z.width, 0f, z.width, z.height, 0f, z.height)
}

/** A theme's button behind what it's on: `sel`, the one picked; `bad`, one that takes something away. */
fun Modifier.key(pal: Pal, k: Key, sel: Boolean = false, bad: Boolean = false): Modifier = drawBehind {
    val d = density; val w = size.width; val h = size.height
    val a = if (bad) RED else pal.a; val ink = pal.ink; val lit = sel || k == Key.PILL; val p = shape(k, size, d)
    when (skin) {
        "Stickman" -> {
            if (k == Key.PILL) { translate(2 * d, 3 * d) { drawPath(p, ink) }; drawPath(p, a) } else if (sel) translate(1.5f * d, d) { drawPath(p, Color(0xfffff27a)) }
            val l = if (k == Key.GHOST) a else ink
            translate(-d, 0.8f * d) { drawPath(p, l.copy(alpha = 0.4f), style = Stroke(d)) }
            drawPath(p, l, style = Stroke(2 * d))
        }
        "Spider" -> {
            val night = Color(14, 10, 26)
            if (k != Key.GHOST) {
                drawPath(p, if (lit) lerp(night.copy(alpha = 0.85f), a, 0.85f) else night.copy(alpha = 0.7f))
                drawRoundRect(W.copy(alpha = if (lit) 0.12f else 0.045f), Offset(d, d), Size(w - 2 * d, h / 2 - d), CornerRadius(3 * d))
            }
            drawPath(p, if (lit) lerp(a, W, 0.3f) else Color(190, 205, 255, 56), style = Stroke(d))
        }
        "Blocks" -> {
            drawRect(Color(0xff0e0b09))
            if (k != Key.GHOST) {
                val o = Offset(2 * d, 2 * d); val z = Size(w - 4 * d, h - 4 * d)
                stone(o, z, Color(if (bad) 0xff7f2a1c else if (lit) 0xff4a7f1c else 0xff6a5a4a))
                bevel(o, z, 2f, 2f, W.copy(alpha = if (lit) 0.32f else 0.22f), 2f, 3f, K.copy(alpha = 0.45f))
            }
        }
        "Tactical" -> when {
            k == Key.PILL -> { down(p, 0f to lerp(a, W, 0.16f), 1f to lerp(a, K, 0.22f)); drawLine(W.copy(alpha = 0.45f), Offset(d, d / 2), Offset(w - d, d / 2), d) }
            k == Key.GHOST -> drawPath(p, if (bad) a else ink, style = Stroke(d))
            else -> {
                val pale = Color(236, 232, 225)
                if (sel) down(p, 0f to ink, 1f to lerp(ink, Color(0xff8f97a0), 0.35f)) else down(p, 0f to pale.copy(alpha = 0.07f), 1f to pale.copy(alpha = 0.015f))
                drawPath(p, if (sel) ink else pale.copy(alpha = 0.28f), style = Stroke(d))
                if (sel) drawRect(a, Offset(0f, h - 2 * d), Size(w, 2 * d))
            }
        }
        "Ops" -> when {
            lit -> { down(p, 0f to lerp(a, W, 0.22f), 1f to lerp(a, K, 0.16f)); drawLine(Color(255, 245, 220, 178), Offset(2 * d, d / 2), Offset(w - 2 * d, d / 2), d); drawLine(Color(60, 30, 0, 140), Offset(2 * d, h - d / 2), Offset(w - 2 * d, h - d / 2), d) }
            k == Key.GHOST -> drawPath(p, a, style = Stroke(d))
            else -> { drawPath(p, W.copy(alpha = 0.05f)); down(p, 0f to W.copy(alpha = 0.04f), 0.5f to W.copy(alpha = 0f), 1f to W.copy(alpha = 0f)); drawPath(p, W.copy(alpha = 0.12f), style = Stroke(d)) }
        }
        "Redline" -> drawPath(p, if (lit) a else W.copy(alpha = 0.075f))
    }
}.clip(Made { z, d -> shape(k, z, d) })

/** The colour of a theme's button's words. */
fun keyInk(pal: Pal, k: Key, sel: Boolean = false, bad: Boolean = false): Color {
    val lit = sel || k == Key.PILL
    return when (skin) {
        "Stickman" -> if (k == Key.PILL) W else if (k == Key.GHOST) (if (bad) RED else pal.a) else pal.ink
        "Spider" -> if (lit) W else Color(0xffece6ff)
        "Blocks" -> if (lit) W else Color(0xfff2e8d8)
        "Tactical" -> if (sel) pal.bg else pal.ink
        "Ops" -> if (lit) Color(0xff111111) else if (k == Key.GHOST) (if (bad) RED else pal.a) else pal.ink
        else -> if (lit || k == Key.GHOST) W else pal.ink
    }
}

// ---------- the panels ----------

private fun slabShape(z: Size, d: Float): Path = when (skin) {
    "Stickman" -> hand(HAND, z, d)
    "Tactical" -> poly(0f, 0f, z.width - 12 * d, 0f, z.width, 12 * d, z.width, z.height, 12 * d, z.height, 0f, z.height - 12 * d)
    "Spider" -> round(z, 6 * d)
    "Blocks" -> poly(0f, 0f, z.width, 0f, z.width, z.height, 0f, z.height)
    else -> round(z, 4 * d)
}

/** A panel's box: a theme's own, or the app's (a card near black, a thin line round it); `q`: its corners' radius while it grows. */
fun Modifier.slab(pal: Pal, q: (() -> Float)? = null, glass: Boolean = true): Modifier = if (skin.isEmpty()) (if (q == null) RoundedCornerShape(19.dp) else Grown(q)).let { r ->
    // (Settings › Frosted panels: the frosted background's own look, as the computer's — what's behind blurred under the
    // page's colour, deep at the top and clearer towards the foot, a hairline lit from above: Frost.kt. Deeper than the
    // controls' plate: a panel's coloured words stay clear over a bright background)
    val frosted = glass && Ui.look.frosted // (glass: false over a ground of its own — Wheel mode)
    val real = frosted && Frost.has
    if (real && glassy > 0) clip(r).frost(lens = Lens(pal) { q?.invoke() ?: 19.dp.toPx() }).graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    else clip(r).then(if (frosted) Modifier.frost() else Modifier).drawBehind {
        if (real) drawRect(Brush.verticalGradient(listOf(pal.bg(0.84f), pal.bg(0.62f))))
        else {
            // (the computer's is frosted glass over the moving background: the mood's own ground, its two colours glowing through)
            // (the first laid over the ground beforehand: one full drawing less, each time something in the panel moves)
            val z = maxOf(size.width, size.height) * 0.75f
            drawRect(Brush.radialGradient(listOf(pal.a.copy(alpha = 0.055f).compositeOver(pal.bg), pal.bg), Offset(size.width * 0.12f, size.height * 0.1f), z))
            drawRect(Brush.radialGradient(listOf(pal.b.copy(alpha = 0.045f), pal.b.copy(alpha = 0f)), Offset(size.width * 0.95f, size.height * 0.8f), z))
        }
    }.then(if (real) Modifier.border(1.dp, Brush.verticalGradient(listOf(pal.ink(0.34f), pal.ink(0.12f))), r).graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen } else Modifier.border(1.dp, pal.ink.copy(alpha = 0.13f), r)) } else drawBehind {
    val d = density; val w = size.width; val h = size.height; val p = slabShape(size, d); val a = pal.a; val ink = pal.ink
    val one = Stroke(d); val pale = Color(236, 232, 225)
    fun across(c: Color, y: Float, from: Float = d, to: Float = w - d) = drawLine(c, Offset(from, y), Offset(to, y), d)
    when (skin) {
        "Stickman" -> {
            translate(4 * d, 5 * d) { drawPath(p, Color(29, 27, 24, 46)) }
            drawPath(p, Color(0xfffbf8ef))
            var y = 40 * d
            while (y < h - 14 * d) { across(Color(90, 140, 210, 33), y, 12 * d, w - 12 * d); y += 26 * d }
            translate(1.3f * d, -0.9f * d) { drawPath(p, ink.copy(alpha = 0.45f), style = one) }
            drawPath(p, ink, style = Stroke(2 * d))
            rotate(-3f, Offset(w * 0.68f, d)) { drawRect(Color(236, 222, 168, 158), Offset(w * 0.68f - 38 * d, -9 * d), Size(76 * d, 20 * d)) }
        }
        "Spider" -> {
            drawPath(p, Color(14, 10, 26, 240))
            val sheen = Color(200, 190, 255); val t = minOf(h * 0.35f, 120 * d)
            drawRect(Brush.verticalGradient(listOf(sheen.copy(alpha = 0.07f), sheen.copy(alpha = 0f)), 0f, t), Offset(d, 2 * d), Size(w - 2 * d, t))
            val r = minOf(minOf(w, h) * 0.45f, 150 * d)
            dots(poly(w - d, 2 * d, w - d, r, w - r, 2 * d))
            val web = Color(200, 210, 255, 28); val o = Offset(2 * d, 3 * d)
            fun ray(k: Int, x: Float) = o + Offset(cos(k * Math.PI / 8).toFloat(), sin(k * Math.PI / 8).toFloat()) * x
            for (k in 0..4) drawLine(web, o, ray(k, r * 0.62f), d)
            for (x in listOf(0.22f, 0.38f, 0.55f)) drawPath(Path().apply { moveTo(ray(0, r * x).x, ray(0, r * x).y); for (k in 0..3) { val m = o + (ray(k, r * x) - o + ray(k + 1, r * x) - o) * 0.45f; lineTo(m.x, m.y); val e = ray(k + 1, r * x); lineTo(e.x, e.y) } }, web, style = one)
            drawPath(p, Color(190, 205, 255, 41), style = one)
            drawRect(Brush.verticalGradient(listOf(a.copy(alpha = 0.3f), a.copy(alpha = 0f)), 0f, 9 * d), Offset(20 * d, 0f), Size(w - 40 * d, 9 * d))
            across(a, 1.5f * d)
        }
        "Blocks" -> {
            translate(0f, 6 * d) { drawRect(K.copy(alpha = 0.5f)) }
            drawRect(Color(0xff0e0b09))
            val o = Offset(2 * d, 2 * d); val z = Size(w - 4 * d, h - 4 * d)
            stone(o, z, Color(0xff55483d))
            drawRect(Brush.verticalGradient(0f to pal.b.copy(alpha = 0.16f), 0.25f to K.copy(alpha = 0f), 1f to K.copy(alpha = 0.3f)), o, z)
            bevel(o, z, 2f, 3f, pal.b.copy(alpha = 0.75f), 2f, 3f, K.copy(alpha = 0.55f))
            for (q in listOf(Offset(8 * d, 9 * d), Offset(w - 14 * d, 9 * d), Offset(8 * d, h - 14 * d), Offset(w - 14 * d, h - 14 * d)))
                for ((s, c) in listOf(6 to 0xff0e0b09, 4 to 0xff6e5f4f, 2 to 0xffc9b28a)) drawRect(Color(c), q, Size(s * d, s * d))
        }
        "Tactical" -> {
            val g = lerp(a, Color(15, 25, 35), 0.96f)
            down(p, 0f to lerp(g, Color(0xff2a3a4c), 0.55f), 1f to lerp(g, K, 0.35f))
            drawPath(poly(0f, 0f, w - 12 * d, 0f, w - 9 * d, 3 * d, 0f, 3 * d), a)
            drawRect(Brush.verticalGradient(listOf(a.copy(alpha = 0.16f), a.copy(alpha = 0f)), 3 * d, 30 * d), Offset(0f, 3 * d), Size(w - 9 * d, 27 * d))
            drawPath(p, pale.copy(alpha = 0.16f), style = one)
            val c = pale.copy(alpha = 0.55f); val e = Offset(w - 4 * d, h - 4 * d); val s = Offset(4 * d, 8 * d); val f = pale.copy(alpha = 0.35f)
            drawLine(c, e, e - Offset(14 * d, 0f), 2 * d); drawLine(c, e, e - Offset(0f, 14 * d), 2 * d); drawLine(f, s, s + Offset(10 * d, 0f), d); drawLine(f, s, s + Offset(0f, 10 * d), d)
            var y = 28 * d
            while (y < h - 24 * d) { across(pale.copy(alpha = 0.14f), y, 2 * d, 5 * d); y += 8 * d }
        }
        "Ops" -> {
            drawPath(p, Color(13, 17, 21, 240))
            drawRect(Brush.verticalGradient(listOf(W.copy(alpha = 0.055f), W.copy(alpha = 0f)), 3 * d, 64 * d), Offset(d, 3 * d), Size(w - 2 * d, 61 * d))
            drawPath(p, W.copy(alpha = 0.09f), style = one)
            drawRect(a, Offset(d, d), Size(w - 2 * d, 2 * d)); across(W.copy(alpha = 0.12f), 3.5f * d); across(K.copy(alpha = 0.55f), h - 1.5f * d, 4 * d, w - 4 * d)
            for (q in listOf(Offset(8 * d, 11 * d), Offset(w - 8 * d, 11 * d), Offset(8 * d, h - 8 * d), Offset(w - 8 * d, h - 8 * d))) {
                drawCircle(K.copy(alpha = 0.59f), 2.6f * d, q); drawCircle(Color(0xff5a6068), 1.8f * d, q); drawLine(K.copy(alpha = 0.67f), q - Offset(1.2f * d, 1.2f * d), q + Offset(1.2f * d, 1.2f * d), 0.8f * d)
            }
        }
        else -> {
            carbon(p)
            down(p, 0f to W.copy(alpha = 0.063f), 0.35f to W.copy(alpha = 0.012f), 1f to K.copy(alpha = 0.25f))
            val x = w - 4 * d; val y = 3 * d
            drawPath(poly(x - 64 * d, y, x - 44 * d, y, x - 60 * d, y + 8 * d, x - 80 * d, y + 8 * d), a.copy(alpha = 0.6f)); drawPath(poly(x - 38 * d, y, x - 30 * d, y, x - 46 * d, y + 8 * d, x - 54 * d, y + 8 * d), a.copy(alpha = 0.35f))
            drawPath(p, W.copy(alpha = 0.07f), style = one)
            drawRect(a, size = Size(w, 3 * d)); across(W.copy(alpha = 0.35f), 3.5f * d, 4 * d, w - 4 * d)
        }
    }
}.clip(Made(::slabShape))

// ---------- the play button ----------

private val BURST = floatArrayOf(0.5f, 0f, 0.61f, 0.26f, 0.9f, 0.12f, 0.77f, 0.4f, 1f, 0.52f, 0.74f, 0.62f, 0.86f, 0.92f, 0.58f, 0.76f, 0.46f, 1f, 0.39f, 0.74f, 0.1f, 0.88f, 0.25f, 0.6f, 0f, 0.46f, 0.25f, 0.36f, 0.13f, 0.08f, 0.41f, 0.24f)
/** How much larger than a round one a theme's play button is (its cover's box), and its outline there. */
val coreK get() = if (skin == "Spider" || skin == "Tactical") 70f / 54f else 1f
private fun core(z: Size): Path {
    val w = z.width
    return when (skin) {
        "Stickman" -> Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, z), CornerRadius(0.52f * w, 0.47f * w), CornerRadius(0.48f * w, 0.55f * w), CornerRadius(0.55f * w, 0.45f * w), CornerRadius(0.45f * w, 0.53f * w))) }
        "Spider" -> poly(*FloatArray(32) { BURST[it] * w })
        "Tactical" -> (35.36f / 70 * w).let { r -> val m = w / 2; poly(m, m - r, m + r, m, m, m + r, m - r, m) }
        "Blocks" -> poly(0f, 0f, w, 0f, w, w, 0f, w)
        "Ops" -> round(z, 8f / 54 * w)
        else -> round(z, w / 2)
    }
}
val coreShape: Shape = Made { z, _ -> core(z) }
/** The cover in it, turning: a square one where the theme's is, a round one otherwise. */
val coverShape: Shape get() = if (skin == "Blocks" || skin == "Tactical" || skin == "Ops") RoundedCornerShape(0.dp) else RoundedCornerShape(50)

/** What's under it: its rings, its shadow. */
fun DrawScope.coreUnder(pal: Pal) {
    val w = size.width; val k = w / 54f; val m = center
    fun grown(by: Float, f: DrawScope.() -> Unit) = drawContext.canvas.run { save(); translate(m.x, m.y); scale(1 + by, 1 + by); translate(-m.x, -m.y); f(); restore() }
    when (skin) {
        "Stickman" -> { translate(3 * k, 4 * k) { drawPath(core(size), Color(29, 27, 24, 64)) }; grown(4 / 54f) { drawPath(core(size), pal.ink) } }
        "Blocks" -> drawRect(K, Offset(-3 * k, -3 * k), Size(w + 6 * k, w + 6 * k))
        "Tactical" -> { grown(9f / 70) { drawPath(core(size), pal.a) }; grown(3f / 70) { drawPath(core(size), pal.bg) } }
        "Ops" -> { grown(6 / 54f) { drawPath(core(size), Color(240, 168, 48, 89)) }; grown(2 / 54f) { drawPath(core(size), K.copy(alpha = 0.5f)) } }
        "Redline" -> { drawCircle(W.copy(alpha = 0.16f), 32 * k); drawCircle(Color(0xff0b0c0e), 30 * k) }
    }
}

// ---------- home's big line ----------

/** Home's two lines in a theme: its poster face, as large as its longest word lets it be; the second in its own face. */
@Composable
fun Big(t: String, s: String, k2: Float, across: Dp, high: Dp = Dp.Infinity) {
    val f = faces ?: return
    val pal = LocalPal.current
    val m = rememberTextMeasurer()
    val d = LocalDensity.current
    val lean = if (skin == "Redline") TextGeometricTransform(1f, -0.176f) else null
    val up = t.uppercase()
    val lh = when (skin) { "Stickman" -> 1f; "Spider" -> 0.95f; "Blocks" -> 1.25f; "Redline" -> 0.98f; else -> 0.9f }
    val shade = when (skin) { "Spider" -> 3f; "Blocks" -> 2.5f; else -> 0f }.let { if (it > 0f) Shadow(if (skin == "Blocks") STONE else K, Offset(it * d.density, it * d.density), 0f) else null }
    val second = when (skin) { "Tactical" -> f.poster; "Ops" -> f.upright; else -> f.italic }
    val ls = when (skin) { "Tactical" -> 0.03f; "Ops" -> 0.06f; "Redline" -> 0.14f; else -> 0f }
    val one = { z: Float -> TextStyle(fontFamily = f.poster, fontSize = z.sp, lineHeight = lh.em, lineHeightStyle = MID, textGeometricTransform = lean, shadow = shade) }
    val two = { z: Float -> TextStyle(fontFamily = second, fontSize = (z * k2).sp, lineHeight = (if (skin == "Redline") 1.3f else if (skin == "Ops") 1.25f else 1f).em, lineHeightStyle = MID, letterSpacing = ls.em, textGeometricTransform = lean, shadow = shade) }
    val size = remember(f, up, across, high) {
        // (their height as they come: a face's own line can be taller than asked for)
        val tall = if (high == Dp.Infinity) 1 else m.measure(up, one(100f), softWrap = false).size.height + m.measure(s, two(100f), softWrap = false).size.height
        val most = up.split(' ').maxOf { m.measure(it, TextStyle(fontFamily = f.poster, fontSize = 100.sp)).size.width }
        minOf(across.value * 0.163f, across.value * 0.94f * 100f * d.density * d.fontScale / most / d.fontScale, (with(d) { high.toPx() } * 100f / tall).coerceAtLeast(16f))
    }
    Column {
        Txt(up, one(size), lines = 3)
        Txt(s, two(size), lines = 2) { if (skin == "Spider") Color(0xffffe14d) else pal.a }
    }
}

/** The themes with a clock or a dash in the head, drawn by Rust where the mood's button is. */
val HUDS = setOf("Tactical", "Ops", "Redline")
