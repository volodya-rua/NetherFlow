// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.graphics.BitmapShader
import android.graphics.BlurMaskFilter
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Shader
import android.os.Build
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import kotlin.math.exp

// The Glass theme on the phone, as the computer's (wgsl/glass.wgsl, themes/look.rs): the app's own panels, plates and
// buttons, each its own shape and size, of deep frosted glass lit by what's behind it. Rust makes the light (fs_rim, fs_body:
// its white split into its colours, melted together, lit up where it's dim), Frost.kt has it; a sheet is all of it melted
// together, the light beside each of its sides running far into it and dying away, one fine line of it round it. Never white.

/** Which glass (the mood menu's Glass): 1 Frost, 2 Clear, 3 Smoke; 0: the theme isn't on. */
val glassy get() = Ui.look.glass

/** Settings › Button shape: a button's ends round, or a box's corners (the computer's: themes/look.rs, ends). */
val boxy get() = Ui.look.c["buttons"] == "Box"
/** … the corners of one so high (px). */
fun Density.ends(high: Float) = if (boxy) (0.3f * high).coerceIn(6.dp.toPx(), 14.dp.toPx()) else high / 2
/** … its outline, and the focus's round it (Tv.kt: ring). */
val ends: Shape get() = if (boxy) Boxed else CircleShape
val endsRing get() = if (boxy) 11.dp else 99.dp
private object Boxed : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) = Outline.Rounded(RoundRect(Rect(Offset.Zero, size), CornerRadius(density.run { (0.3f * size.minDimension).coerceIn(6.dp.toPx(), 14.dp.toPx()) })))
}

/** A sheet of it in a panel's box (Modifier.frost): `x` in from its sides, its corners round by `r` (px; its height given).
 *  `whole`: a page's, the screen over, no edge of it seen. `give`: how much of it is gone to a panel over it (its place on
 *  the screen given). `boxes`: a sheet in each of them instead (Boxes.kt). */
class Lens(val pal: Pal, val x: Dp = 0.dp, val whole: Boolean = false, val give: (Rect) -> Float = { 0f }, val boxes: Boxes? = null, val r: Density.(Float) -> Float = { 0f })

private val DARK = floatArrayOf(0f, 0.10f, 0.40f) // (how much of the page's colour is in Frost, Clear, Smoke)
private val SMOKE = ColorFilter.colorMatrix(ColorMatrix().apply { setToScale(0.6f, 0.6f, 0.6f, 1f) })
// (the light at a side: how far in it's drawn, in reaches; the ribbon of cells it's painted as, their corners and how much
// of it is at each: along)
private const val DEEP = 2.4f
private const val CELLS = 256
private val verts = FloatArray((CELLS + 1) * 4)
private val tints = IntArray((CELLS + 1) * 2)
private val side = Paint().apply { isFilterBitmap = true }
private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { isFilterBitmap = true; style = Paint.Style.STROKE
    val k = 2.6f; colorFilter = ColorMatrixColorFilter(floatArrayOf(k, 0f, 0f, 0f, 0f, 0f, k, 0f, 0f, 0f, 0f, 0f, k, 0f, 0f, 0f, 0f, 0f, 0.62f, 0f)) }

/** The sheet drawn: what's behind it through `behind` (a picture of it over the whole screen, moved to where this box is,
 *  through a filter). `img` the light at its sides; `on`: where on the screen the box is. */
internal fun DrawScope.sheet(l: Lens, img: ImageBitmap, screen: IntSize, on: Rect, behind: DrawScope.(ImageBitmap, ColorFilter?) -> Unit) {
    val at = if (l.whole) Offset.Zero else Offset(l.x.toPx(), 0f)
    val z = Size(size.width - 2 * at.x, size.height)
    for (q in l.boxes?.drops(this) ?: listOf(Drop(Rect(at, z), l.r(this, z.height).coerceIn(0f, z.minDimension / 2)))) pane(l, q, img, screen, on, behind)
}

private fun DrawScope.pane(l: Lens, q: Drop, img: ImageBitmap, screen: IntSize, on: Rect, behind: DrawScope.(ImageBitmap, ColorFilter?) -> Unit) {
    val kind = (glassy - 1).coerceIn(0, 2)
    val at = q.r.topLeft; val z = q.r.size; val r = q.c
    val much = z.width * z.height * (on.width / size.width) * (on.height / size.height) / (screen.width.toFloat() * screen.height) // (of the screen)
    val page = if (l.whole) 1f else ((much - 0.45f) / 0.17f).coerceIn(0f, 1f)
    val line0 = q.path ?: rounded(q.r, r)
    clipPath(line0) {
        behind(Frost.soft ?: img, if (kind == 2) SMOKE else null)
        val dark = if (Frost.soft == null) 0.8f else DARK[kind] + 0.16f * page // (Rust's programs still on their way, or none to be had here: plain frost)
        if (dark > 0f) drawRect(l.pal.bg(dark), at, z)
        if (!l.whole && Frost.soft != null) {
            val k = (1f - 0.5f * page) * (if (kind == 2) 0.6f else 1f)
            fun sides(b: Rect, k: Float) {
                val reach = (0.31f * b.minDimension).coerceIn(14.dp.toPx(), 170.dp.toPx()) * (if (kind == 1) 0.45f else 1f)
                for (i in 0..3) along(i, img, screen, on, b, reach, k)
            }
            if (q.one > 0f) sides(q.r, k * q.one)
            // (still on their way to one: each one's own light, less and less of it; where two lie over one another the first one's)
            if (q.one < 1f) {
                val done = Path()
                for (b in q.of) { val p = rounded(b, Boxes.corner(b, this)); clipPath(done, ClipOp.Difference) { clipPath(p) { sides(b, k * (1f - q.one)) } }; done.addPath(p) }
            }
        }
    }
    if (l.whole) return
    // (its border: one fine line of the light that's there, in its own colour, over a little of the mood's)
    val i = density / 2
    if (q.path != null) clipPath(q.path) { drawPath(q.path, l.pal.a(0.16f), style = Stroke(2 * density)) }
    else drawRoundRect(l.pal.a(0.16f), at + Offset(i, i), Size(z.width - 2 * i, z.height - 2 * i), CornerRadius((r - i).coerceAtLeast(0f)), Stroke(density))
    if (Frost.soft == null) return
    line.shader = BitmapShader(img.asAndroidBitmap(), Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply {
        setLocalMatrix(Matrix().apply {
            setScale(screen.width / img.width.toFloat(), screen.height / img.height.toFloat())
            postTranslate(-on.left, -on.top)
            postScale(size.width / on.width, size.height / on.height)
        })
    }
    line.strokeWidth = if (q.path != null) 2 * density else density
    if (q.path != null) clipPath(q.path) { drawContext.canvas.nativeCanvas.drawPath(q.path.asAndroidPath(), line) }
    else drawContext.canvas.nativeCanvas.drawRoundRect(at.x + i, at.y + i, at.x + z.width - i, at.y + z.height - i, (r - i).coerceAtLeast(0f), (r - i).coerceAtLeast(0f), line)
    line.shader = null
}

// (what lies along a side of a box `b` — `i`: its left, top, right, bottom —, drawn on into it and dying away, the
// computer's exp; `k` of it. Rust's picture over the whole screen as the box at `on` sees it, stretched about that side, as a
// ribbon of cells across it: a picture's shader inside another isn't smoothed by every Android)
private fun DrawScope.along(i: Int, img: ImageBitmap, screen: IntSize, on: Rect, b: Rect, reach: Float, k: Float) {
    val flat = i % 2 == 0
    val by = size.width / on.width; val down = size.height / on.height
    val from = when (i) { 0 -> b.left; 1 -> b.top; 2 -> b.right; else -> b.bottom }
    for (n in 0..CELLS) {
        val t = n / CELLS.toFloat()
        val p = from + ((if (flat) (t * screen.width - on.left) * by else (t * screen.height - on.top) * down) - from) / 0.45f
        val far = ((if (i < 2) p - from else from - p) / reach).coerceIn(0f, DEEP)
        val c = ((255 * 0.94f * k * (exp(-1.7f * far) - exp(-1.7f * DEEP) * far / DEEP)).toInt() shl 24) or 0xffffff
        for (j in 0..1) {
            val o = if (flat) j * (CELLS + 1) + n else 2 * n + j
            verts[2 * o] = if (flat) p else (j * screen.width - on.left) * by
            verts[2 * o + 1] = if (flat) (j * screen.height - on.top) * down else p
            tints[o] = c
        }
    }
    val end = if (i < 2) from + DEEP * reach else from - DEEP * reach
    val c = drawContext.canvas.nativeCanvas
    c.save()
    if (flat) c.clipRect(minOf(from, end), b.top, maxOf(from, end), b.bottom) else c.clipRect(b.left, minOf(from, end), b.right, maxOf(from, end))
    c.drawBitmapMesh(img.asAndroidBitmap(), if (flat) CELLS else 1, if (flat) 1 else CELLS, verts, 0, tints, 0, side)
    c.restore()
}

// (a gradient across a box from its first corner to its last, its other two both at the half)
private fun across(z: Size): Offset { val x = 0.5f / z.width; val y = 0.5f / z.height; val q = x * x + y * y; return Offset(x / q, y / q) }

/** A button of it: a clearer spot of the sheet under it, a fine line of the mood's two colours round it — and, as much as it's
 *  `lit`, all of its own colour (`gem`). No glow. Before a clip: its shadow is round it. `r`: its corners' (none: a button's —
 *  ends). */
@Composable
fun Modifier.bead(r: Dp = Dp.Unspecified, gem: (() -> Color)? = null, lit: () -> Float = { 0f }): Modifier {
    val pal = LocalPal.current
    val box = boxy
    return drawWithCache {
        val d = density; val z = size
        val c = if (r.isSpecified) minOf(r.toPx(), z.minDimension / 2) else if (box) ends(z.minDimension) else z.minDimension / 2
        val a = pal.a; val b = pal.b; val g = gem?.invoke() ?: a
        val body = Brush.verticalGradient(0f to lerp(a, b, 0.4f).copy(alpha = 0.15f), 1f to b.copy(alpha = 0.07f))
        val deep = Brush.verticalGradient(0f to g, 0.5f to lerp(g, Color.Black, 0.05f), 1f to lerp(g, Color.Black, 0.2f))
        val rim = Brush.linearGradient(0f to a.copy(alpha = 0.32f), 0.35f to lerp(a, b, 0.6f).copy(alpha = 0.18f), 0.62f to b.copy(alpha = 0.2f), 1f to a.copy(alpha = 0.27f), start = Offset.Zero, end = across(z))
        // (round it, never under it — it's clear —: its shadow; a true blur from Android 9 on)
        val out = Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, z), CornerRadius(c))) }
        val soft = Build.VERSION.SDK_INT >= 28
        val shade = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.Black.copy(alpha = 0.24f).toArgb(); if (soft) maskFilter = BlurMaskFilter(4f * d, BlurMaskFilter.Blur.NORMAL) }
        onDrawBehind {
            val on = lit()
            clipPath(out, ClipOp.Difference) {
                if (soft) drawContext.canvas.nativeCanvas.drawRoundRect(0f, 1.5f * d, z.width, z.height + 1.5f * d, c, c, shade)
                else for (i in 1..4) { val o = i * 1.6f * d; drawRoundRect(Color.Black.copy(alpha = 0.035f), Offset(-o, -o), Size(z.width + 2 * o, z.height + 2 * o), CornerRadius(c + o)) }
            }
            drawRoundRect(body, cornerRadius = CornerRadius(c))
            if (on > 0f) drawRoundRect(deep, cornerRadius = CornerRadius(c), alpha = 0.88f * on)
            drawRoundRect(rim, Offset(d / 2, d / 2), Size(z.width - d, z.height - d), CornerRadius((c - d / 2).coerceAtLeast(0f)), style = Stroke(d))
        }
    }
}

/** The light on a dome of it, over the round thing drawn there (a knob, the cover on the play button), in colour `c`. */
fun DrawScope.dome(at: Offset, r: Float, c: Color) {
    drawCircle(Brush.radialGradient(0f to Color.Transparent, 0.6f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.35f), center = at, radius = r), r, at)
    drawCircle(Brush.linearGradient(0f to c.copy(alpha = 0.36f), 0.5f to c.copy(alpha = 0.12f), 1f to c.copy(alpha = 0.28f), start = at - Offset(r, r) * 0.7f, end = at + Offset(r, r) * 0.7f), r - density / 2, at, style = Stroke(density))
}

/** A page's field of colour (the Experimental panels'), from the screen's edges in: coloured glass with the theme on. */
fun DrawScope.field(c: Color, z: Size = size) {
    if (glassy == 0) return drawRect(c, size = z)
    drawRect(c.copy(alpha = 0.88f), size = z)
    drawRect(Brush.linearGradient(0f to Color.Transparent, 0.5f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.14f), start = Offset.Zero, end = Offset(z.width, z.height)), size = z)
    val d = density; val lit = Color((c.red * 1.4f).coerceAtMost(1f), (c.green * 1.4f).coerceAtMost(1f), (c.blue * 1.4f).coerceAtMost(1f)) // (its free edge: the one short of the screen's end)
    if (z.height < size.height) drawRect(lit, Offset(0f, z.height - d), Size(z.width, d)) else if (z.width < size.width) drawRect(lit, Offset(z.width - d, 0f), Size(d, z.height))
}
