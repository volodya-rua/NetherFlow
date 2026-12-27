// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.layout.layout
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// The app's own shapes, as the computer draws them (pc/src/ui.rs, pages.rs, tiles.rs, settings.rs), by the same numbers:
// words in a ring, a list's sleeve with its record, the library's folders and CD cases, the moods' dots, a word with a
// short line under it.
private val W = Color.White
private val K = Color.Black

@Composable
fun monoFace(): Typeface = faces?.small ?: LocalContext.current.resources.let { r -> remember { r.getFont(R.font.mono_medium) } }

/** Words round `c`, once round however many they are, from its left; `k`: a hundredth of what the ring's in. */
fun DrawScope.ring(words: String, c: Offset, k: Float, size: Float, face: Typeface, color: Color) {
    val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { typeface = face; textSize = size * k; textAlign = Paint.Align.CENTER; this.color = color.toArgb() }
    val w = FloatArray(words.length); p.getTextWidths(words, w)
    val room = (250 * k - w.sum()) / words.length
    var at = 0f
    drawIntoCanvas {
        val n = it.nativeCanvas
        for (i in words.indices) {
            n.save(); n.rotate(270f + Math.toDegrees((at + w[i] / 2) / (40.0 * k)).toFloat(), c.x, c.y)
            n.drawText(words, i, i + 1, c.x, c.y - 40 * k, p)
            n.restore(); at += w[i] + room
        }
    }
}
/** A name as often as it goes round a tile. */
fun round(name: String) = "${name.uppercase()} ✦ ".let { it.repeat(Math.round(34f / it.length).coerceAtLeast(1)) }

/** The picture behind the screens, seen through here: the page's own ground taken off, `k` of black over it. */
private fun DrawScope.see(at: Offset, size: Size, r: Float, k: Float) {
    drawRoundRect(K, at, size, CornerRadius(r), blendMode = BlendMode.Clear)
    drawRoundRect(K.copy(alpha = k), at, size, CornerRadius(r))
}

/** A record, its label in the mood's two colours. */
fun DrawScope.record(c: Offset, r: Float, pal: Pal) {
    drawCircle(Color(0xFF141111), r, c)
    var g = 0.34f * r
    while (g < r) { drawCircle(Color(0xFF221D1D), g, c, style = Stroke(1.dp.toPx())); g += 3.dp.toPx() }
    rotate(-60f, c) {
        drawCircle(Brush.sweepGradient(0f to W.copy(alpha = 0.12f), 0.12f to W.copy(alpha = 0f), 0.5f to W.copy(alpha = 0.12f), 0.62f to W.copy(alpha = 0f), 0.99f to W.copy(alpha = 0f), 1f to W.copy(alpha = 0.12f), center = c), r, c)
    }
    drawCircle(W.copy(alpha = 0.12f), r - 0.5f, c, style = Stroke(1.dp.toPx()))
    val l = 0.34f * r
    drawCircle(Brush.linearGradient(listOf(pal.b, pal.a), c - Offset(l, l) * 0.7f, c + Offset(l, l) * 0.7f), l, c)
    drawCircle(pal.bg, 0.1f * l, c)
}

/** A list's picture with its record half out of it. */
@Composable
fun Sleeve(b: Block, size: Dp) {
    val pal = LocalPal.current
    Box(Modifier.size(size).drawBehind { if (!b.round) record(Offset(0.914f * this.size.width, this.size.height / 2), 0.46f * this.size.width, pal) }) {
        if (b.art.isEmpty() && b.arts.isEmpty()) RingTile(b.icon.ifEmpty { "NOTE" }, b.over.ifEmpty { b.t }, "", Modifier.fillMaxSize())
        else Face(b.art, b.arts, b.icon, size, b.round, Modifier.fillMaxSize().then(if (b.round) Modifier else Modifier.sheen()))
    }
}

/** A picture's sheen: light from its top, a little dark at its foot, a faint line round it. */
fun Modifier.sheen(r: Dp = 6.dp) = clip(RoundedCornerShape(r)).drawWithContent {
    drawContent()
    drawRect(Brush.verticalGradient(0f to W.copy(alpha = 0.07f), 0.4f to W.copy(alpha = 0f)))
    drawRect(Brush.verticalGradient(0.4f to K.copy(alpha = 0f), 1f to K.copy(alpha = 0.27f)))
}.border(1.dp, W.copy(alpha = 0.08f), RoundedCornerShape(r))

/** A tile with no picture of its own: its icon, its name running round it, a count in its corner. */
@Composable
fun RingTile(icon: String, name: String, n: String, modifier: Modifier, ghost: Boolean = false) {
    val pal = LocalPal.current
    val face = monoFace()
    val words = remember(name) { round(name) }
    Box(modifier.clip(RoundedCornerShape(6.dp)).drawBehind {
        val s = size.width
        // (1.6.5's: the mood's two colours alight in its corners; one to press for something new: a dashed line in it)
        if (ghost) {
            drawRect(pal.bg(0.4f))
            drawRoundRect(pal.ink(0.25f), Offset(6.dp.toPx(), 6.dp.toPx()), Size(s - 12.dp.toPx(), s - 12.dp.toPx()), CornerRadius(4.dp.toPx()), Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 3.dp.toPx()))))
        } else {
            drawRect(lerp(pal.bg, K, 0.2f))
            lit(pal.b.copy(alpha = 0.24f), 0.88f, 1f, 0.8f, 0.6f)
            lit(pal.a(0.3f), 0.22f, 0.12f, 0.9f, 0.7f)
        }
        drawRoundRect(pal.ink(0.15f), cornerRadius = CornerRadius(6.dp.toPx()), style = Stroke(1.dp.toPx()))
        ring(words, center, 0.82f * s / 100, 6.4f, face, pal.ink(0.55f))
        icon(icon, center, 0.34f * s, pal.a, 1.3f)
    }) { if (n.isNotEmpty()) Txt(n, poster(27.sp), Modifier.align(Alignment.BottomStart).padding(start = 11.dp, bottom = 4.dp)) }
}
// (a light in a tile's corner, wider than it's high)
private fun DrawScope.lit(c: Color, x: Float, y: Float, w: Float, h: Float) {
    val s = size.width; val o = Offset(x * s, y * s)
    scale(1f, h / w, o) { drawRect(Brush.radialGradient(listOf(c, c.copy(alpha = 0f)), o, 0.7f * w * s), Offset(-s, -s), Size(3 * s, 3 * s)) }
}

// a folder's back with its tab
private fun back(s: Float): Path = Path().apply {
    val r = 0.055f * s; val t = 0.012f * s; val b = 0.09f * s; val q = 0.045f * s; val x = 0.4f * s
    moveTo(0f, t + q); quadraticTo(0f, t, q, t); lineTo(x - 0.03f * s, t)
    cubicTo(x + 0.02f * s, t, x + 0.035f * s, b, x + 0.09f * s, b)
    lineTo(s - r, b); quadraticTo(s, b, s, b + r); lineTo(s, s - r); quadraticTo(s, s, s - r, s); lineTo(r, s); quadraticTo(0f, s, 0f, s - r); close()
}

/** A list of the library as a folder: its covers on the front, or its icon with the picture behind seen through. */
@Composable
fun Folder(c: Item, modifier: Modifier) {
    val pal = LocalPal.current
    val pics = c.art.isNotEmpty() || c.arts.isNotEmpty()
    Box(modifier.aspectRatio(1f).drawBehind {
        val s = size.width
        if (c.ghost) return@drawBehind
        val deep = lerp(lerp(pal.a, pal.bg, 0.45f), K, 0.3f)
        val hi = lerp(deep, W, 0.06f); val lo = lerp(deep, K, 0.45f)
        drawPath(back(s), Brush.verticalGradient(listOf(hi, lo)))
        drawLine(W.copy(alpha = 0.13f), Offset(0.04f * s, 0.016f * s), Offset(0.37f * s, 0.016f * s), 1.dp.toPx())
        drawLine(W.copy(alpha = 0.09f), Offset(0.49f * s, 0.094f * s), Offset(0.94f * s, 0.094f * s), 1.dp.toPx())
        drawRect(Brush.verticalGradient(listOf(K.copy(alpha = 0f), K.copy(alpha = 0.43f)), 0.155f * s, 0.2f * s), Offset(0.02f * s, 0.155f * s), Size(0.96f * s, 0.045f * s))
        if (!pics) see(Offset(0f, 0.2f * s), Size(s, 0.8f * s), 0.055f * s, 0.1f)
    }) {
        if (pics) Face(c.art, c.arts, c.icon, 170.dp, false, Modifier.align(Alignment.BottomCenter).fillMaxWidth().fillMaxHeight(0.8f).clip(RoundedCornerShape(7)))
        Spacer(Modifier.fillMaxSize().drawBehind {
            val s = size.width; val r = 0.055f * s; val o = Offset(0f, 0.2f * s); val z = Size(s, 0.8f * s)
            if (c.ghost) {
                val dash = Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 3.dp.toPx())))
                drawPath(back(s), W.copy(alpha = 0.02f)); drawPath(back(s), pal.ink(0.22f), style = dash)
                drawRoundRect(lerp(pal.bg, W, 0.03f), o, z, CornerRadius(r)); drawRoundRect(pal.ink(0.3f), o, z, CornerRadius(r), dash)
                icon(c.icon, Offset(s / 2, 0.6f * s), 0.26f * s, pal.a)
                return@drawBehind
            }
            drawRoundRect(Brush.verticalGradient(0f to K.copy(alpha = 0f), 0.5f to K.copy(alpha = 0.08f), 1f to K.copy(alpha = 0.32f), startY = o.y, endY = s), o, z, CornerRadius(r))
            drawRoundRect(Brush.verticalGradient(listOf(W.copy(alpha = 0.16f), W.copy(alpha = 0f)), o.y, o.y + 0.07f * s), o, Size(s, 0.12f * s), CornerRadius(r))
            drawLine(W.copy(alpha = 0.35f), Offset(r, o.y), Offset(s - r, o.y), 1.2.dp.toPx())
            drawRoundRect(W.copy(alpha = 0.09f), o, z, CornerRadius(r), Stroke(1.dp.toPx()))
            if (!pics) icon(c.icon, Offset(s / 2, 0.576f * s), 0.2f * s, lerp(W, pal.a, 0.12f))
        })
        if (!pics && c.n.isNotEmpty()) Txt(c.n, serif(17.sp), Modifier.align(Alignment.BottomStart).padding(start = 11.dp, bottom = 6.dp))
    }
}

/** … or as a CD in its case. */
@Composable
fun Case(c: Item, modifier: Modifier) {
    val pal = LocalPal.current
    val pics = c.art.isNotEmpty() || c.arts.isNotEmpty()
    Box(modifier.aspectRatio(1f).drawBehind {
        val s = size.width; val r = CornerRadius(0.03f * s)
        drawRoundRect(lerp(pal.bg, K, 0.55f).copy(alpha = 0.82f), cornerRadius = r)
        drawRoundRect(W.copy(alpha = 0.1f), Offset(0.1f * s, 0.035f * s), Size(0.865f * s, 0.93f * s), CornerRadius(0.02f * s), Stroke(1.dp.toPx()))
        if (!pics && !c.ghost) drawCircle(K, 0.455f * s, Offset(0.5325f * s, 0.5f * s), blendMode = BlendMode.Clear)
    }) {
        if (pics) Box(Modifier.fillMaxSize().padding(0.dp), Alignment.CenterEnd) { Face(c.art, c.arts, c.icon, 160.dp, true, Modifier.fillMaxSize(0.91f).padding(end = 1.dp).clip(CircleShape)) }
        Spacer(Modifier.fillMaxSize().drawBehind {
            val s = size.width; val m = Offset((if (pics) 0.545f else 0.5325f) * s, 0.5f * s); val r = 0.455f * s; val one = Stroke(1.dp.toPx())
            if (c.ghost) {
                drawCircle(pal.ink(0.3f), r * 0.96f, m, style = Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 3.dp.toPx()))))
                icon(c.icon, m, 0.24f * s, pal.a)
            } else {
                if (!pics) { drawCircle(K.copy(alpha = 0.15f), r, m); icon(c.icon, m - Offset(0f, 0.55f * r), 0.15f * s, lerp(W, pal.a, 0.12f)) }
                drawCircle(W.copy(alpha = 0.24f), r, m, style = one); drawCircle(W.copy(alpha = 0.09f), r * 0.96f, m, style = one)
                drawCircle(K.copy(alpha = 0.24f), 0.21f * r, m); drawCircle(W.copy(alpha = 0.35f), 0.21f * r, m, style = one); drawCircle(W.copy(alpha = 0.16f), 0.15f * r, m, style = one)
                drawCircle(lerp(pal.bg, K, 0.7f), 0.085f * r, m)
            }
            // the hinge with its clips, a soft sheen across, the bright edges
            drawRoundRect(lerp(pal.bg, K, 0.4f).copy(alpha = 0.7f), size = Size(0.085f * s, s), cornerRadius = CornerRadius(0.03f * s))
            drawLine(W.copy(alpha = 0.16f), Offset(0.085f * s, 0f), Offset(0.085f * s, s), 1.dp.toPx())
            for (y in listOf(0.12f, 0.8f)) drawRect(W.copy(alpha = 0.12f), Offset(0.02f * s, y * s), Size(0.045f * s, 0.08f * s))
            drawRoundRect(Brush.linearGradient(0f to W.copy(alpha = 0.1f), 0.35f to W.copy(alpha = 0f), 0.6f to W.copy(alpha = 0.05f), 1f to W.copy(alpha = 0f)), cornerRadius = CornerRadius(0.03f * s))
            drawRoundRect(W.copy(alpha = 0.16f), cornerRadius = CornerRadius(0.03f * s), style = one)
        })
        if (!pics && c.n.isNotEmpty()) Txt(c.n, serif(17.sp), Modifier.align(Alignment.BottomStart).padding(start = 20.dp, bottom = 6.dp))
    }
}

/** A mood's dot: [bg, a, b, ink] a ball of its colours; any other number of them, all round. */
fun DrawScope.orb(l: List<Color>, c: Offset, r: Float) {
    if (l.size == 4) drawCircle(Brush.radialGradient(0f to l[1], 0.62f to l[2], 1f to l[0], center = c - Offset(0.4f * r, 0.4f * r), radius = 1.98f * r), r, c)
    else if (l.isNotEmpty()) rotate(-90f, c) { drawCircle(Brush.sweepGradient(l, c), r, c) }
    drawCircle(W.copy(alpha = 0.14f), r - 0.5.dp.toPx(), c, style = Stroke(1.dp.toPx()))
}

/** A word pressed, a short line under its start: Back, Rename, See all. */
@Composable
fun Stub(t: String, modifier: Modifier = Modifier, icon: String = "", size: TextUnit = 10.5.sp, color: (() -> Color)? = null, f: () -> Unit) {
    val pal = LocalPal.current
    val ink = color ?: { pal.ink }
    Row(modifier.height(44.dp).ring(6.dp, 8.dp).tap(last = icon == "BACK" || icon == "ARROW", f = f).drawBehind {
        val y = this.size.height / 2 + 13.5.dp.toPx()
        drawLine(ink(), Offset(0f, y), Offset(this.size.width * 0.3f, y), 1.dp.toPx())
    }, verticalAlignment = Alignment.CenterVertically) {
        if (icon.isNotEmpty()) { Icon(icon, 12.dp, color = ink); Spacer(Modifier.width(7.dp)) }
        Caps(t, size = size, color = ink)
    }
}

/** A thin line across. */
@Composable
fun Hair(modifier: Modifier = Modifier) {
    val pal = LocalPal.current
    Spacer(modifier.fillMaxWidth().height(1.dp).drawBehind { drawRect(pal.ink(0.15f)) })
}

/** Words as large as fill `across` (between `least` and `most`): the home page's two lines. */
@Composable
fun Fit(t: String, style: (TextUnit) -> androidx.compose.ui.text.TextStyle, across: Dp, least: Float, most: Float, modifier: Modifier = Modifier, lh: Float = 0f, color: () -> Color) {
    val m = androidx.compose.ui.text.rememberTextMeasurer()
    val den = androidx.compose.ui.platform.LocalDensity.current
    val size = remember(t, across, den) { with(den) { (100 * (across - 2.dp).toPx() / m.measure(t, style(100.sp), softWrap = false).size.width.coerceAtLeast(1)) } }
    val sp = size.coerceIn(least, most).sp
    // (`lh`: the line's height, by its size, closer than its letters' own: Compose alone never takes one line under that)
    val close = if (lh > 0f && size >= least) Modifier.layout { m, c -> val p = m.measure(c); val h = (sp * lh).toPx().toInt(); layout(p.width, h) { p.place(0, (h - p.height) / 2) } } else Modifier
    Txt(t, style(sp), modifier.then(close), if (size < least) 3 else 1, color = color)
}
