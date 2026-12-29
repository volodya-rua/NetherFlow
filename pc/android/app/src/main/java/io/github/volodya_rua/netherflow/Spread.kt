// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorProducer
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// The panels as a magazine's pages (Settings › Panels: Experimental), the computer's own (pc/src/spread.rs) on a phone: the whole screen, a field of the mood's colour on top with one enormous word on it — the page itself —, and under
// it what there is to choose, in serif italics, " | " between; whatever is on stands up in the poster face's capitals.
// A TV keeps the cards beside its song (knobs.rs says Classic there).

/** The panels that are pages. */
val PAGES = setOf("settings", "customize", "eq", "moods", "queue", "together", "cast", "sync")
fun magazine() = Ui.look.c["panels"] == "Experimental" && !Ui.small
/** Room for them, in points: a window lower than it is wide has the field and the page beside each other. */
fun roomy(w: Float, h: Float) = if (w > h) w >= 560f && h >= 280f else h >= 500f

private val M = 20.dp          // (a page's sides)
private val HEAD = 52.dp       // (its top line)
private val WORD = 28.sp       // (a choice)
private val LINE = 41.dp       // (a line of them)
private val GAP = 23.dp        // (between two)
private const val UP = 0.86f   // (the capitals' size to the italics': as tall as their tall letters)
val MAG = Room(M, true, mag = true)

// ---------- colours ----------

private fun contrast(a: Color, b: Color): Float { val x = a.luminance() + 0.05f; val y = b.luminance() + 0.05f; return if (x > y) x / y else y / x }
/** The field's colour, what's written on it, and the mood's colour where it's written on the page: always readable. */
private val Pal.field get() = lerp(a, bg, 0.12f)
private val Pal.on: Color get() { val f = field; return if (contrast(f, bg) >= contrast(f, Color.White)) bg else Color.White }
val Pal.acc: Color get() { var c = a; repeat(10) { if (contrast(c, bg) >= 4.5f) return c; c = lerp(c, ink, 0.15f) }; return c }

// ---------- letters: measured, nothing laid out for it ----------

@Composable
private fun face(s: TextStyle): Typeface {
    val r = LocalFontFamilyResolver.current
    return remember(s.fontFamily, s.fontStyle, r) { r.resolve(s.fontFamily, fontStyle = s.fontStyle ?: androidx.compose.ui.text.font.FontStyle.Normal).value as Typeface }
}

/** The pages' two faces: how wide words come out, a choice's italics or its capitals. */
class Letters(serif: Typeface, wide: Float, val poster: Typeface) {
    private val low = Paint().apply { typeface = serif; textSize = 100f; letterSpacing = wide }
    private val up = Paint().apply { typeface = poster; textSize = 100f * UP }
    private val had = HashMap<String, Float>()
    fun wide(t: String, on: Boolean, size: Float) = had.getOrPut(if (on) "^$t" else t) { if (on) up.measureText(t.uppercase()) else low.measureText(t) } * size / 100f
    /** As wide as the word can get: a line's end that doesn't move when it's picked. */
    fun most(t: String, size: Float) = max(wide(t, true, size), wide(t, false, size))
}
private var letters: Pair<Any, Letters>? = null
@Composable
fun letters(): Letters {
    val s = face(serif(10.sp)); val p = face(poster(10.sp)); val x = serif(10.sp).letterSpacing.let { if (it.isEm) it.value else 0f }
    return remember(s, p, x) { letters?.takeIf { it.first == Triple(s, p, x) }?.second ?: Letters(s, x, p).also { letters = Triple(s, p, x) to it } }
}

/** Where a run's words stand: each one's line, and its place in it. */
class Flow(val x: FloatArray, val y: IntArray, val lines: Int)
fun flow(wide: List<Float>, w: Float, gap: Float, end: Boolean = false): Flow {
    val x = FloatArray(wide.size); val y = IntArray(wide.size)
    var line = 0; var at = 0f; var from = 0
    fun close(to: Int) { if (end) for (i in from until to) x[i] += w - (at - gap); from = to }
    for (i in wide.indices) {
        if (at > 0f && at + wide[i] > w + 0.5f) { close(i); line++; at = 0f }
        x[i] = at; y[i] = line; at += wide[i] + gap
    }
    close(wide.size)
    return Flow(x, y, line + 1)
}

// A poster word's outline, its ink's corner at 0.
private class Ink(t: String, f: Typeface) {
    val path = android.graphics.Path()
    val w: Float; val h: Float
    init {
        val r = RectF()
        Paint().apply { typeface = f; textSize = 400f }.getTextPath(t, 0, t.length, 0f, 0f, path)
        path.computeBounds(r, true); path.offset(-r.left, -r.top); w = if (r.isEmpty) 400f else r.width(); h = if (r.isEmpty) 100f else r.height() // (empty: a name all pictures)
    }
}
private val inks = object : LinkedHashMap<Pair<String, Typeface>, Ink>(32, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<Pair<String, Typeface>, Ink>) = size > 80 }
private fun ink(t: String, f: Typeface) = inks.getOrPut(t to f) { Ink(t, f) }

private class Row1(val ink: Ink, val y: Float, val kx: Float, val ky: Float)
private class Wood(val l: List<Row1>, val w: Float, val h: Float)

// A title set as wood type: broken into lines that are each `w` wide and come nearest to `want` high together, `most` at
// the most; drawn up by `up` at most to get there (a short word alone: narrower, rather than squashed by more than a tenth).
private fun wood(t: String, f: Typeface, w: Float, want: Float, most: Float, up: Float): Wood {
    val all = t.uppercase().split(' ').filter { it.isNotEmpty() }.ifEmpty { listOf("…") }
    val per = (all.size + 7) / 8
    val words = all.chunked(per) { it.joinToString(" ") }
    val n = words.size; val gap = 0.026f * w
    val high = Array(n) { i -> FloatArray(n + 1) { j -> if (j > i) ink(words.subList(i, j).joinToString(" "), f).let { it.h * w / it.w } else 0f } }
    var best = Float.MAX_VALUE; var mask = 0
    for (m in 0 until (1 shl (n - 1))) {
        var from = 0; var sum = gap * Integer.bitCount(m)
        for (i in 1..n) if (i == n || m shr (i - 1) and 1 == 1) { sum += high[from][i]; from = i }
        val off = abs(sum - want) + 3 * max(0f, sum - most)
        if (off < best) { best = off; mask = m }
    }
    val gaps = gap * Integer.bitCount(mask)
    var sum = 0f; var from = 0
    for (i in 1..n) if (i == n || mask shr (i - 1) and 1 == 1) { sum += high[from][i]; from = i }
    val k = ((if (sum + gaps > most) most else want) - gaps) / sum
    val tall = if (k < 1f) max(k, 0.9f) else min(k, up); val narrow = if (k < 0.9f) k / 0.9f else 1f
    val out = ArrayList<Row1>(); var y = 0f; from = 0
    for (i in 1..n) if (i == n || mask shr (i - 1) and 1 == 1) {
        val x = ink(words.subList(from, i).joinToString(" "), f); val kx = w / x.w * narrow; val ky = w / x.w * tall * narrow
        out += Row1(x, y, kx, ky); y += x.h * ky + gap; from = i
    }
    return Wood(out, w * narrow, y - gap)
}

private val pen = Paint(Paint.ANTI_ALIAS_FLAG) // (drawn with on the screens' own thread alone)
private fun DrawScope.wood(x: Wood, c: Color) {
    pen.color = c.toArgb()
    val n = drawContext.canvas.nativeCanvas
    for (l in x.l) { n.save(); n.translate(0f, l.y); n.scale(l.kx, l.ky); n.drawPath(l.ink.path, pen); n.restore() }
}

/** The page's word: its ink exactly `w` wide, near `want` high. */
@Composable
fun Poster(t: String, w: Dp, want: Dp, modifier: Modifier = Modifier, most: Dp = want, up: Float = 1.3f, color: () -> Color) {
    val f = letters().poster
    val den = LocalDensity.current
    val x = remember(t, f, w, want, most, den.density) { with(den) { wood(t, f, w.toPx(), want.toPx(), most.toPx(), up) } }
    Spacer(modifier.size(with(den) { x.w.toDp() }, with(den) { x.h.toDp() }).drawBehind { wood(x, color()) })
}

// ---------- a run: the choices of something ----------

private class Move { var from: Pair<FloatArray, FloatArray>? = null; var to: Flow? = null; var k by mutableFloatStateOf(1f)
    fun x(i: Int) = to!!.x[i].let { x -> from?.let { it.first[i] + (x - it.first[i]) * k } ?: x }
    fun y(i: Int) = to!!.y[i].toFloat().let { y -> from?.let { it.second[i] + (y - it.second[i]) * k } ?: y }
}

// (an emoji: it doesn't lean as the italics do)
private fun pic(t: String) = t.any { it.code >= 0x2190 } && t.none { it.isLetterOrDigit() }

/** Words that run on, a thin line between two: the ones that are `on` in capitals. Another picked: it stands up, and the
 *  others move over. `w`: the line's length; `end`: they stand at its end. */
@Composable
fun Run(words: List<String>, on: List<Boolean>, w: Dp, modifier: Modifier = Modifier, size: TextUnit = WORD, lh: Dp = LINE, gap: Dp = GAP, end: Boolean = false, ink: () -> Color, lit: () -> Color = ink, held: ((Int) -> Unit)? = null, pick: (Int) -> Unit) {
    val l = letters(); val den = LocalDensity.current
    val fl = remember(words, on, w, size, l, gap, end, den.density, den.fontScale) { with(den) { val s = size.toPx(); flow(words.indices.map { min(l.wide(words[it], on[it] || pic(words[it]), s), w.toPx()) }, w.toPx(), gap.toPx(), end) } }
    val go = remember { Move() }
    if (go.to !== fl) {
        val had = go.to
        go.from = if (had != null && had.x.size == fl.x.size && Ui.look.motion) FloatArray(fl.x.size) { go.x(it) } to FloatArray(fl.x.size) { go.y(it) } else null
        go.to = fl; go.k = if (go.from == null) 1f else 0f
    }
    LaunchedEffect(fl) { if (go.from != null) clock(0.28f) { go.k = OUT.transform((it / 0.28f).coerceIn(0f, 1f)) } }
    Layout({ for (i in words.indices) key(i) { Word(words[i], on[i], size, gap, ink, lit, held?.let { { it(i) } }) { pick(i) } } }, modifier.drawBehind {
        val h = lh.toPx(); val g = gap.toPx()
        for (i in 1 until words.size) if (fl.y[i] == fl.y[i - 1]) {
            val x = go.x(i) - g / 2; val y = go.y(i) * h + h / 2
            drawLine(ink().let { it.copy(alpha = it.alpha * 0.32f) }, Offset(x, y - h * 0.15f), Offset(x, y + h * 0.17f), 1.dp.toPx())
        }
    }) { m, _ ->
        val g = gap.toPx(); val h = lh.toPx()
        val p = m.map { it.measure(Constraints(maxWidth = (w.toPx() + g).roundToInt(), minHeight = h.roundToInt(), maxHeight = h.roundToInt())) }
        layout(w.roundToPx(), (fl.lines * h).roundToInt()) { p.forEachIndexed { i, q -> q.place((go.x(i) - g / 2).roundToInt(), (go.y(i) * h).roundToInt()) } }
    }
}

// (the italics' line and the capitals' on one foot: 0.7 of the line's height down)
private fun Modifier.foot(at: Float) = layout { m, c -> val p = m.measure(c.copy(minHeight = 0, maxHeight = Constraints.Infinity)); val h = c.maxHeight; layout(p.width, h) { p.place(0, (h * at).roundToInt() - p[FirstBaseline]) } }

@Composable
private fun Word(t: String, on: Boolean, size: TextUnit, gap: Dp, ink: () -> Color, lit: () -> Color, held: (() -> Unit)?, pick: () -> Unit) {
    val k = remember { mutableFloatStateOf(1f) }
    val was = remember { booleanArrayOf(on) }
    if (was[0] != on) { was[0] = on; if (Ui.look.motion) k.floatValue = 0f }
    LaunchedEffect(on) { if (k.floatValue < 1f) clock(0.26f) { k.floatValue = OUT.transform((it / 0.26f).coerceIn(0f, 1f)) } }
    BasicText(if (on) t.uppercase() else t, Modifier.tap(held, deep = 0.06f, f = pick).padding(horizontal = gap / 2).graphicsLayer { alpha = 0.25f + 0.75f * k.floatValue; translationY = this.size.height * 0.22f * (1f - k.floatValue) }.foot(0.72f),
        if (on || pic(t)) poster(size * UP).copy(lineHeight = size) else serif(size).copy(lineHeight = size), overflow = TextOverflow.Ellipsis, maxLines = 1, softWrap = false, color = ColorProducer { if (on) lit() else ink().let { if (pic(t)) it.copy(alpha = 0.4f) else it } })
}

// ---------- the rows: a setting and its choices ----------

private val ONOFF = listOf("On", "Off")
private val SONG = 58.dp
/** How high a song's row is. */
fun tall(r: Room) = if (r.mag) SONG else if (r.panel) 55.dp else 72.dp

// Few and short: beside their name, on its line (as wide as they get).
private fun Density.beside(l: Letters, words: List<String>, w: Float): Float? {
    if (words.isEmpty() || words.size > 3) return null
    val n = words.sumOf { l.most(it, WORD.toPx()).toDouble() }.toFloat() + GAP.toPx() * (words.size - 1)
    return n.takeIf { it <= w * 0.54f }
}

private fun Density.lines(words: List<String>, w: Float, l: Letters) = flow(words.map { min(l.most(it, WORD.toPx()), w) }, w, GAP.toPx())

/** How tall a block comes out on a page, `w` between its sides (null: as on the cards). `name`, `small`: how high a
 *  setting's name and a note come out, this wide, in so many lines at the most. The sizes below, the same ones. */
fun Density.tall(b: Block, w: Float, l: Letters, name: (String, Float, Int) -> Float, small: (String, Float, Int) -> Float): Float? {
    fun d(x: Int) = x * density
    fun note(at: Float) = if (b.s.isEmpty()) 0f else d(4) + small(b.s, at, 6)
    fun run(words: List<String>) = lines(words, w, l).lines * LINE.toPx()
    fun set(body: Float) = d(23) + (if (b.t.isEmpty()) 0f else name(b.t, w, 2) + d(3)) + body + note(w)
    fun side(words: List<String>) = beside(l, words, w)?.let { n -> d(19) + max(LINE.toPx(), name(b.t, w - n - d(16), 3) + note(w - n - d(16))) } ?: set(run(words))
    return when (b.k) {
        "choice" -> side(b.opts)
        "switch" -> side(ONOFF)
        "slider", "step" -> set(d(46))
        "chips" -> d(10) + run(b.items.map { it.t })
        "btns" -> {
            val (main, rest) = b.items.partition { it.main }
            val body = main.size * d(66) + (if (rest.isEmpty()) 0f else run(rest.map { it.t }) + if (main.isEmpty()) 0f else d(8))
            if (b.t.isEmpty()) d(10) + body else set(body)
        }
        "rows" -> b.items.fold(0f) { a, it -> a + if (it.art.isNotEmpty() || it.arts.isNotEmpty() || it.round) d(68) else d(17) + max(LINE.toPx() * 0.9f, WORD.toPx() * 1.3f) + if (it.s.isEmpty()) 0f else small(it.s, w, 3) }
        "themes" -> ((b.items.size + 2) / 3) * ((w - d(12)) / 3 / 1.41f + d(38))
        "songs" -> b.items.size * SONG.toPx()
        else -> null
    }
}

/** A long run, line by line on as many pages as it takes: `h` a page's room, `tall` all of it. */
fun Density.cut(b: Block, w: Float, h: Float, tall: Float, l: Letters): List<Block> {
    val words = when (b.k) { "choice" -> b.opts; "chips" -> b.items.map { it.t }; else -> return listOf(b) }
    val fl = lines(words, w, l)
    val fit = ((h - tall) / LINE.toPx() + fl.lines).toInt().coerceAtLeast(3)
    if (tall <= h || fl.lines <= fit) return listOf(b)
    return (0..(fl.lines - 1) / fit).map { p ->
        val i = words.indices.filter { fl.y[it] / fit == p }
        if (b.k == "choice") b.copy(opts = i.map { b.opts[it] }, s = if (p == 0) b.s else "") else b.copy(items = i.map { b.items[it] })
    }
}

/** What a page draws its own way: the other kinds are the cards'. */
val PIECES = setOf("choice", "switch", "slider", "step", "chips", "btns", "title")

// (how wide there's room for. maxWidth itself stays the old one when the screen's scale alone changes — Display size, in
// Android's settings — while a page is open)
@Composable
private fun BoxWithConstraintsScope.across(): Dp { val most = constraints.maxWidth; return with(LocalDensity.current) { most.toDp() } }

@Composable
fun Piece(b: Block) = BoxWithConstraints(Modifier.fillMaxWidth()) {
    val pal = LocalPal.current; val den = LocalDensity.current; val l = letters()
    val side = LocalRoom.current.side; val w = across() - side * 2
    val words = if (b.k == "switch") ONOFF else b.opts
    val near = remember(words, b.k, w, l, den.density, den.fontScale) { if (b.k == "switch" || b.k == "choice") with(den) { beside(l, words, w.toPx())?.toDp() } else null }
    val ink = { pal.ink(0.74f) }; val lit = { pal.ink }
    when (b.k) {
        // (what's pressed shows at once; Rust's word of it comes a moment later)
        "choice" -> { var cur by remember(b.cur) { mutableStateOf(b.cur) }
            Set(b, near) { x -> Run(words, words.map { it == cur }, x, end = near != null, ink = ink, lit = lit) { if (b.cur.isEmpty()) Core.press(b.go, words[it]) else if (words[it] != cur) { cur = words[it]; Core.press(b.go, cur) } } } } // (none on: things to do, each time)
        "switch" -> { var on by remember(b.cur) { mutableStateOf(b.cur == "On") }
            Set(b, near) { x -> Run(words, listOf(on, !on), x, end = near != null, ink = ink, lit = lit) { if ((it == 0) != on) { on = !on; Core.press(b.go) } } } }
        "slider" -> Set(b, null) { Rule(b, it) }
        "step" -> Set(b, null) { Step(b) }
        "chips" -> Run(b.items.map { it.t }, b.items.map { it.on }, w, Modifier.padding(horizontal = side, vertical = 5.dp), ink = ink, lit = lit, held = { i -> b.items[i].menu.let { if (it.isNotEmpty()) Core.press(it) } }) { Core.press(b.items[it].go) }
        "btns" -> if (b.t.isEmpty()) Presses(b.items, w, Modifier.padding(horizontal = side, vertical = 5.dp)) else Set(b, null) { Presses(b.items, it) }
        "title" -> Column(Modifier.padding(horizontal = side).padding(top = 6.dp)) {
            Hair()
            Row(Modifier.fillMaxWidth().height(40.dp), verticalAlignment = Alignment.CenterVertically) {
                Caps(b.t, Modifier.weight(1f), 11.sp, true) { pal.acc }
                if (b.x.isNotEmpty()) Box(Modifier.fillMaxHeight().tap(deep = 0.06f) { Core.press(b.go) }.padding(start = 16.dp), Alignment.Center) { Caps(b.x, size = 11.sp, bold = true) }
            }
        }
    }
}

// A setting: a thin line, its name, what it's set by — beside it, or under it —, its note.
@Composable
private fun Set(b: Block, near: Dp?, body: @Composable (Dp) -> Unit) {
    val pal = LocalPal.current
    val held = if (b.say.startsWith("rowmenu:")) Modifier.pointerInput(b.say) { detectTapGestures(onLongPress = { Core.press(b.say) }) } else Modifier
    val note: @Composable () -> Unit = { if (b.s.isNotEmpty()) Txt(b.s, SMALL, Modifier.padding(top = 4.dp), 6) { pal.ink(0.55f) } }
    BoxWithConstraints(Modifier.fillMaxWidth().then(held).padding(horizontal = LocalRoom.current.side)) {
        val w = across()
        Hair()
        if (near != null) Row(Modifier.fillMaxWidth().padding(vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(end = 16.dp)) { Caps(b.t, Modifier, 11.5.sp, lines = 3); note() }
            body(near)
        } else Column(Modifier.padding(top = 13.dp, bottom = 10.dp)) {
            if (b.t.isNotEmpty()) Caps(b.t, Modifier.padding(bottom = 3.dp), 11.5.sp, lines = 2)
            body(w); note()
        }
    }
}

/** What can be pressed: the one that counts a field with its word on it, the others a run. */
@Composable
fun Presses(l: List<Item>, w: Dp, modifier: Modifier = Modifier) = Column(modifier) {
    val pal = LocalPal.current
    val (main, rest) = l.partition { it.main }
    for (m in main) Box(Modifier.padding(vertical = 4.dp).height(58.dp).width(w).graphicsLayer { alpha = if (m.go.isEmpty()) 0.5f else 1f }.tap(on = m.go.isNotEmpty(), deep = 0.03f, go = m.go) { Core.press(m.go) }.then(if (glassy > 0) Modifier.bead(0.dp, { pal.field }, { 1f }) else Modifier.drawBehind { drawRect(pal.field) }).padding(horizontal = 16.dp), Alignment.CenterStart) {
        Poster(m.t, w - 32.dp, 27.dp) { pal.on }
    }
    if (rest.isNotEmpty()) Run(rest.map { it.t }, rest.map { it.on || pic(it.t) }, w, Modifier.padding(top = if (main.isEmpty()) 0.dp else 8.dp), ink = { pal.ink(0.74f) }, lit = { pal.ink }) { Core.press(rest[it].go) }
}

// A value along a ruler, and itself in capitals at its end.
@Composable
private fun Rule(b: Block, w: Dp) {
    val pal = LocalPal.current
    var v by remember(b.num) { mutableFloatStateOf(b.num) }
    val all = (b.to - b.from).takeIf { it > 0 } ?: 1f
    Row(Modifier.width(w).height(46.dp), verticalAlignment = Alignment.CenterVertically) {
        Slide((v - b.from) / all, Modifier.weight(1f).fillMaxHeight(), if (b.step > 0) b.step / all else 0.01f, { at ->
            val mid = size.height / 2; val n = 40; val wide = size.width - 3.dp.toPx()
            for (i in 0..n) {
                val h = (if (i % 5 == 0) 9.dp else 5.dp).toPx(); val x = 1.5.dp.toPx() + wide * i / n
                drawLine(pal.ink(if (i <= at * n) 0.9f else 0.28f), Offset(x, mid - h), Offset(x, mid + h), 1.2.dp.toPx())
            }
            val h = 17.dp.toPx(); val x = 1.5.dp.toPx() + wide * at
            drawLine(pal.acc, Offset(x, mid - h), Offset(x, mid + h), 3.dp.toPx())
        }) { f, _ ->
            val x = b.from + f * all
            val y = if (b.step > 0) (x / b.step).roundToInt() * b.step else x
            if (y != v) { v = y; Core.press(b.go, if (b.step >= 1f) y.roundToInt().toString() else y.toString()) }
        }
        Txt(said(b, v).uppercase(), poster(28.sp), Modifier.widthIn(min = 88.dp).padding(start = 14.dp), align = TextAlign.End)
    }
}

/** A line that goes on, or does something: its words, its note under them. */
@Composable
fun Link(r: Item) = Column(Modifier.fillMaxWidth().tap(r.menu.takeIf { it.isNotEmpty() }?.let { { Core.press(it) } }, r.go.isNotEmpty(), 0.02f, go = r.go) { Core.press(r.go) }.padding(horizontal = LocalRoom.current.side)) {
    val pal = LocalPal.current
    Hair()
    Row(Modifier.fillMaxWidth().padding(top = 8.dp).heightIn(min = LINE * 0.9f), verticalAlignment = Alignment.CenterVertically) {
        Txt(if (r.main) r.t.uppercase() else r.t, if (r.main) poster(WORD * UP) else serif(WORD), Modifier.weight(1f)) { if (r.bad) RED else if (r.main) pal.acc else pal.ink }
        if (r.x.isNotEmpty()) Caps(r.x, Modifier.padding(start = 10.dp), 10.sp) { pal.ink(0.6f) }
        if (r.switch) Run(ONOFF, listOf(r.on, !r.on), 92.dp, end = true, ink = { pal.ink(0.74f) }, lit = { pal.ink }) { if ((it == 0) != r.on) Core.press(r.go) }
        if (r.drop.isNotEmpty()) Tool("X", 13.dp) { Core.press(r.drop) }
    }
    if (r.s.isNotEmpty()) Txt(r.s, SMALL, lines = 3) { pal.ink(0.55f) }
    Spacer(Modifier.height(8.dp))
}

/** A theme: its picture, its name under it. */
@Composable
fun Sight(c: Item, modifier: Modifier) = Column(modifier.tap(deep = 0.04f) { Core.press(c.go) }) {
    val pal = LocalPal.current
    Box(Modifier.fillMaxWidth().aspectRatio(1.41f)) { THEME_PICS[c.t]?.let { Image(it, c.t, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) } }
    Box(Modifier.height(32.dp), Alignment.CenterStart) { Txt(if (c.on) c.t.uppercase() else c.t, if (c.on) poster(18.sp) else serif(21.sp)) { if (c.on) pal.acc else pal.ink(0.8f) } }
}

// ---------- the pages ----------

// Where a page's parts are: its field on top and the page under it; on its side, the field at the left and the page beside
// it. (`on`: between the field's sides; `page`: the page, its sides in it; `from`: where the field's words begin.)
private class Geo(val w: Dp, val h: Dp, val top: Dp, val foot: Dp, left: Dp, right: Dp) {
    val beside = w > h
    val field = if (beside) left + (w * 0.42f).coerceIn(280.dp, 520.dp) else w
    val on = if (beside) field - left - M - 26.dp else w - M * 2
    val page = (if (beside) w - field - right else w).coerceAtMost(700.dp)
    val from = if (beside) left + M else M
    val all = w - left - right - M * 2
}

@Composable
private fun geo(): Geo {
    val win = LocalWindowInfo.current.containerSize; val den = LocalDensity.current; val e = edges
    return with(den) { Geo(win.width.toDp(), win.height.toDp(), e.getTop(den).toDp(), e.getBottom(den).toDp(), e.getLeft(den, LayoutDirection.Ltr).toDp(), e.getRight(den, LayoutDirection.Ltr).toDp()) }
}

/** A panel as a page. */
@Composable
fun Spread(p: Page) {
    val g = geo()
    CompositionLocalProvider(LocalRoom provides MAG, LocalLayer provides "screen:${p.key}") {
        Box(Modifier.fillMaxSize()) { when (p.key) {
            "settings", "customize" -> Settings(p, g)
            "moods" -> Moods(p, g)
            "eq" -> Sound(p, g)
            "queue" -> Queue(p, g)
            else -> Alone(p, g)
        } }
    }
}

// How far what's on a page that comes is in: `wait` after its start, `secs` long.
@Composable
private fun come(): (Float, Float) -> Float {
    val h = LocalHere.current
    return remember(h) { { wait, secs -> if (h != null && h.coming) OUT.transform(((h.turn.t - wait) / secs).coerceIn(0f, 1f)) else 1f } }
}
private val FOOT = TransformOrigin(0f, 1f)

// The field: it comes down from the screen's top edge (from its left one, on its side), and grows and shrinks with what's on it.
@Composable
private fun Ground(g: Geo, high: Dp) {
    val pal = LocalPal.current; val k = come()
    val tall by animateDpAsState(high, tween(300, easing = OUT), label = "field")
    Spacer(Modifier.fillMaxSize().drawBehind { val x = k(0f, 0.32f); field(pal.field, if (g.beside) Size(g.field.toPx() * x, size.height) else Size(size.width, tall.toPx() * x)) })
}

// The page under the field, `high` down, or beside it; over a keyboard that's up.
@Composable
private fun BoxScope.Under(g: Geo, high: Dp, page: @Composable ColumnScope.() -> Unit) = Column((if (g.beside) Modifier.padding(start = g.field, top = g.top) else Modifier.align(Alignment.TopCenter).padding(top = high)).windowInsetsPadding(edges.union(WindowInsets.ime).only(WindowInsetsSides.Bottom)).fillMaxHeight().width(g.page), content = page)

// (something's typed on this page: its field gives what's typed its room, held upright)
@Composable
private fun typing(p: Page, g: Geo): Boolean {
    val ime = WindowInsets.ime; val den = LocalDensity.current
    return remember(ime, den) { derivedStateOf { ime.getBottom(den) > 0 } }.value && !g.beside && Ui.sheet?.key == p.key
}

// A page's top line: back, what's on it, what's at its end.
@Composable
private fun Top(g: Geo, ink: () -> Color, end: (@Composable () -> Unit)? = null, mid: @Composable BoxScope.() -> Unit) {
    // (the phone's clock and battery stand over it, while it's the page that's open: in the same ink)
    val me = remember { Any() }; val dark = ink().luminance() < 0.4f; val h = LocalHere.current
    if (!g.beside && h != null && h.turn.key == h.key) DisposableEffect(dark) { Ui.bars = me to dark; onDispose { if (Ui.bars?.first === me) Ui.bars = null } }
    Row(Modifier.padding(top = g.top, start = g.from - 15.dp).width(g.on + 30.dp).height(HEAD), verticalAlignment = Alignment.CenterVertically) {
        Tool("BACK", 15.dp, 44.dp, ink) { Core.press("back") }
        Box(Modifier.weight(1f).fillMaxHeight(), Alignment.CenterStart, content = mid)
        end?.invoke()
    }
}
@Composable
private fun Label(t: String, ink: () -> Color) = Caps(t, Modifier.padding(start = 4.dp), 11.5.sp, true, color = ink)

// What a page is searched by, typed on its top line; and the rows it finds.
@Composable
private fun Find(hint: String, q: String, ink: () -> Color, set: (String) -> Unit) {
    val keys = LocalFocusManager.current
    val on = remember { FocusRequester() }
    LaunchedEffect(Unit) { on.requestFocus() }
    Box(Modifier.fillMaxWidth().padding(horizontal = 4.dp).drawBehind { val y = size.height + 3.dp.toPx(); drawLine(ink(), Offset(0f, y), Offset(size.width, y), 1.dp.toPx()) }) {
        if (q.isEmpty()) Txt(hint, serif(21.sp)) { ink().copy(alpha = 0.6f) }
        BasicTextField(q, set, Modifier.fillMaxWidth().focusRequester(on), textStyle = serif(21.sp).copy(color = ink()), singleLine = true, cursorBrush = SolidColor(ink()),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions { keys.clearFocus() })
    }
}
@Composable
private fun Hits(p: Page, q: String) {
    val pal = LocalPal.current
    val l = remember(p.blocks, q) { found(p.blocks, q).map { b -> if (b.k == "moods") b.copy(k = "chips", items = b.items.map { it.copy(t = it.t.substringBefore(" | ")) }) else b } }
    val list = rememberLazyListState()
    val k = remember { mutableFloatStateOf(0f) } // (once the field has made room)
    LaunchedEffect(Unit) { clock(0.3f) { k.floatValue = ((it - 0.12f) / 0.18f).coerceIn(0f, 1f) } }
    LazyColumn(Modifier.fillMaxSize().graphicsLayer { alpha = k.floatValue }, list, PaddingValues(top = 6.dp, bottom = 14.dp)) {
        if (l.isEmpty()) item { Txt("Nothing called that here.", serif(26.sp), Modifier.padding(M), 3) { pal.ink(0.6f) } } else blocks(l, 2)
    }
}

// The pages' names on one line, going with the finger: the open one at its start, in capitals, the ones after it running on
// past the screen's edge.
@Composable
private fun Names(l: List<String>, pager: PagerState, w: Dp) {
    val pal = LocalPal.current; val scope = rememberCoroutineScope(); val f = letters(); val den = LocalDensity.current
    val m = l.size; val big = 27.sp
    val px = with(den) { big.toPx() }; val gap = with(den) { GAP.toPx() }
    val at = pager.currentPage; val ids = (if (m > 1) at - 1 else at)..(at + min(m - 1, 6))
    val here = { at + pager.currentPageOffsetFraction }
    val up = { i: Int -> (1f - abs(i - here())).coerceIn(0f, 1f) }
    val wide = { i: Int -> l[i.mod(m)].let { t -> f.wide(t, false, px).let { a -> a + (f.wide(t, true, px) - a) * up(i) } } + gap }
    Layout({ for (i in ids) key(i) {
        val t = l[i.mod(m)]
        // (gone to the left: out of sight)
        Box(Modifier.graphicsLayer { alpha = (1f - (here() - i)).coerceIn(0f, 1f) }.tap(on = i >= at, deep = 0.05f) { scope.launch { pager.animateScrollToPage(i) } }.padding(horizontal = GAP / 2)) {
            BasicText(t, Modifier.graphicsLayer { alpha = 1f - up(i) }.foot(0.7f), serif(big).copy(lineHeight = big), softWrap = false, maxLines = 1, color = ColorProducer { pal.ink(0.7f) })
            BasicText(t.uppercase(), Modifier.graphicsLayer { alpha = up(i) }.foot(0.7f), poster(big * UP).copy(lineHeight = big), softWrap = false, maxLines = 1, color = ColorProducer { pal.acc })
        }
    } }, Modifier.padding(start = M).width(w).height(NAMES).drawBehind { drawLine(pal.ink(0.15f), Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx()) }) { q, c ->
        val p = q.map { it.measure(Constraints(minHeight = c.maxHeight, maxHeight = c.maxHeight)) }
        layout(c.maxWidth, c.maxHeight) {
            val b = floor(here()).toInt(); val x0 = -(here() - b) * wide(b) - gap / 2
            var x = x0
            for (i in b..ids.last) { p.getOrNull(i - ids.first)?.place(x.roundToInt(), 0); x += wide(i) }
            x = x0
            for (i in b - 1 downTo ids.first) { x -= wide(i); p.getOrNull(i - ids.first)?.place(x.roundToInt(), 0) }
        }
    }
}
private val NAMES = 46.dp

// What a page shows, as pages that slide, `h` each has.
@Composable
private fun pages(p: Page, l: List<Block>, g: Geo, h: Dp): List<Leaf> {
    val t = types(); val f = letters(); val den = LocalDensity.current
    return remember(l, p.tabs, g.page, h, t, f) { if (p.tabs) with(den) { leaves(l, (g.page - M * 2).toPx(), h.toPx(), 2, t, true, f) } else listOf(Leaf(p.t, p.t, l, 0f)) }
}

// Settings, and Customize: each of its pages by its name, as large as the screen is wide, the ones before and after it by
// theirs, over and under it; the word pressed: all of them.
@Composable
private fun Settings(p: Page, g: Geo) {
    var find by remember(p.key) { mutableStateOf(false) }
    val word = if (g.beside) (g.h * 0.36f).coerceAtMost(260.dp) else if (g.h < 700.dp) 92.dp else 140.dp
    val high = g.top + HEAD + 35.dp * 2 + 18.dp + word + 12.dp
    Ground(g, if (find) g.top + HEAD + 14.dp else high)
    AnimatedContent(p, Modifier.fillMaxSize(), { fadeIn(tween(170, 50)) togetherWith fadeOut(tween(110)) }, contentKey = { it.key }, label = "settings") { Pages(it, g, word, high, find) { on -> find = on } }
}

@Composable
private fun Pages(p: Page, g: Geo, word: Dp, high: Dp, find: Boolean, look: (Boolean) -> Unit) = Box(Modifier.fillMaxSize()) {
    val pal = LocalPal.current; val scope = rememberCoroutineScope(); val f = letters(); val den = LocalDensity.current
    var q by remember { mutableStateOf("") }
    var all by remember { mutableStateOf(false) }
    val on = { pal.on }; val dim = { pal.on.copy(alpha = 0.84f) }
    androidx.activity.compose.BackHandler((find || all) && Ui.sheet?.key == p.key) { look(false); all = false; q = "" }
    val l = pages(p, p.blocks, g, if (g.beside) g.h - g.top - g.foot - 8.dp else g.h - high - g.foot - 8.dp)
    if (l.isEmpty()) return@Box
    Kept(p, l) { pager ->
        val names = l.map { it.t }; val m = l.size
        val go = { i: Int -> all = false; val d = i - pager.currentPage.mod(m); scope.launch { pager.animateScrollToPage(pager.currentPage + if (d > m / 2) d - m else if (d < -m / 2) d + m else d) }; Unit }
        // (as many of the names next to the open one as a line holds, round and round)
        fun some(at: Int, by: Int): List<Int> {
            val s = with(den) { 25.sp.toPx() }; val gap = with(den) { 20.dp.toPx() }; val most = with(den) { g.on.toPx() }
            val out = ArrayList<Int>(); var w = 0f
            for (d in 1..(m - if (by > 0) 0 else 1) / 2) { val i = (at + d * by).mod(m); w += f.wide(names[i], false, s) + if (d > 1) gap else 0f; if (w > most) break; out += i }
            return if (by < 0) out.reversed() else out
        }
        val near = @Composable { by: Int -> AnimatedContent(pager.currentPage.mod(m), Modifier.padding(start = g.from).height(35.dp), { fadeIn(tween(180)) togetherWith fadeOut(tween(90)) }, label = "names") { i -> val s = remember(i, names) { some(i, by) }; Run(s.map { names[it] }, s.map { false }, g.on, Modifier, 25.sp, 35.dp, 20.dp, ink = dim) { go(s[it]) } } }
        Under(g, if (find) g.top + HEAD + 14.dp else high) { if (find && q.isNotBlank()) Hits(p, q) else Leaves(l, pager, 2, Modifier.fillMaxSize().padding(top = if (g.beside) 0.dp else 4.dp)) }
        Column(Modifier.width(g.field)) {
            Top(g, on, { if (p.find.isNotEmpty()) Tool(if (find) "X" else "FIND", 15.dp, 44.dp, on) { look(!find); all = false; q = "" } }) {
                if (find) Find(p.find, q, on) { q = it }
                else if (p.ways.isNotEmpty()) p.ways.map { it.t }.let { w -> val picked = p.ways.map { it.on }; Run(w, picked, g.on - 60.dp, Modifier.padding(start = 2.dp), fitted(w, picked, g.on - 60.dp, 19.sp, 15.dp), 44.dp, 15.dp, ink = dim, lit = on) { Core.press(p.ways[it].go) } }
            }
            if (find) return@Column
            if (g.beside) Spacer(Modifier.weight(1f))
            near(-1)
            val k = come()
            Box(Modifier.padding(top = 8.dp, bottom = 10.dp).fillMaxWidth().height(word).clipToBounds().pointerInput(Unit) { detectTapGestures { all = true } }) {
                // (the open one's, going with the finger, and the ones beside it)
                for (d in -1..1) key(pager.currentPage + d) { Poster(names[(pager.currentPage + d).mod(m)], g.on, word, Modifier.align(Alignment.BottomStart).padding(start = g.from).graphicsLayer { translationX = (d - pager.currentPageOffsetFraction) * g.field.toPx(); scaleY = k(0.05f, 0.34f); transformOrigin = FOOT }, color = on) }
            }
            near(1)
            if (g.beside) Spacer(Modifier.weight(0.7f).padding(bottom = g.foot))
        }
        // (all of them)
        val k by animateFloatAsState(if (all) 1f else 0f, tween(300, easing = OUT), label = "all")
        if (k > 0f) DisposableEffect(Unit) { Ui.whole = pal.on.luminance() < 0.4f; onDispose { Ui.whole = null } }
        if (k > 0f) Box(Modifier.fillMaxSize().graphicsLayer { alpha = (k * 2.4f).coerceAtMost(1f) }.drawBehind { val h = high.toPx(); drawRect(pal.field, size = Size(size.width, h + (size.height - h) * k)) }.pointerInput(Unit) { detectTapGestures { all = false } }) {
            Column(Modifier.graphicsLayer { translationY = -(1f - k) * 24.dp.toPx() }.padding(start = g.from, end = M).verticalScroll(rememberScrollState()).padding(top = g.top, bottom = g.foot + 20.dp)) {
                Row(Modifier.height(HEAD).offset(x = (-15).dp), verticalAlignment = Alignment.CenterVertically) { Tool("X", 15.dp, 48.dp, on) { all = false } }
                val i = pager.currentPage.mod(m)
                if (i > 0) Run(names.take(i), List(i) { false }, g.all, Modifier, 36.sp, 50.dp, 28.dp, ink = dim) { go(it) }
                Poster(names[i], g.all, if (g.beside) g.h * 0.4f else 150.dp, Modifier.padding(vertical = 14.dp).pointerInput(Unit) { detectTapGestures { all = false } }, color = on)
                if (i < m - 1) Run(names.drop(i + 1), List(m - 1 - i) { false }, g.all, Modifier, 36.sp, 50.dp, 28.dp, ink = dim) { go(i + 1 + it) }
            }
        }
    }
}

// (words that have to stand on one line: as large as that lets them, `size` at the most)
@Composable
private fun fitted(words: List<String>, on: List<Boolean>, w: Dp, size: TextUnit, gap: Dp): TextUnit {
    val f = letters(); val den = LocalDensity.current
    return with(den) { val n = words.indices.sumOf { f.wide(words[it], on[it], size.toPx()).toDouble() }.toFloat(); val room = w.toPx() - gap.toPx() * (words.size - 1); if (n <= room) size else size * (room / n) }
}

// The moods: a wall of bars, each in its mood's own colours, the one that's on wide, its name as the poster; under it the
// themes, the backgrounds and the rest.
@Composable
private fun Moods(p: Page, g: Geo) = Box(Modifier.fillMaxSize()) {
    val pal = LocalPal.current
    var q by remember { mutableStateOf("") }
    var find by remember { mutableStateOf(false) }
    val ink = { pal.ink }
    androidx.activity.compose.BackHandler(find && Ui.sheet?.key == p.key) { find = false; q = "" }
    val wall = p.blocks.firstOrNull { it.k == "moods" }
    val rest = remember(p.blocks) { p.blocks.filter { it.k != "moods" }.let { l -> l.filterIndexed { i, b -> b.k != "title" || l.getOrNull(i + 1)?.k.let { it != null && it != "title" } } } }
    val tall = if (g.beside) g.h - g.top - HEAD - g.foot else (g.h * 0.36f).coerceIn(190.dp, 330.dp)
    val high = g.top + HEAD + tall
    val l = pages(p, rest, g, if (g.beside) g.h - g.top - g.foot - NAMES - 14.dp else g.h - high - g.foot - NAMES - 14.dp)
    if (l.isEmpty()) return@Box
    Kept(p, l) { pager ->
        Under(g, if (find) g.top + HEAD + 8.dp else high) {
            if (find && q.isNotBlank()) Hits(p, q)
            else { if (l.size > 1 || p.tabs) Names(l.map { it.t }, pager, g.page - M * 2); Leaves(l, pager, 2, Modifier.fillMaxWidth().weight(1f)) }
        }
        Column(Modifier.width(g.field)) {
            Top(g, ink, { Tool(if (find) "X" else "FIND", 15.dp, 44.dp, ink) { find = !find; q = "" } }) { if (find) Find(p.find, q, ink) { q = it } else Label(p.t, ink) }
            if (!find) Box(Modifier.fillMaxWidth().height(tall)) { if (wall != null) Wall(wall.items, tall, g) else Worn(rest, g, tall) }
        }
    }
}

@Composable
private fun Wall(l: List<Item>, tall: Dp, g: Geo) {
    val at = l.indexOfFirst { it.on }.coerceAtLeast(0)
    val list = remember { LazyListState((at - 2).coerceAtLeast(0)) } // (each time at the one that's on)
    val was = remember { intArrayOf(at) }
    LaunchedEffect(at) { if (was[0] != at) { was[0] = at; list.animateScrollToItem((at - 2).coerceAtLeast(0)) } }
    val k = come()
    LazyRow(Modifier.fillMaxWidth().height(tall).graphicsLayer { translationX = size.width * (1f - k(0f, 0.34f)) }, list) { items(l, { it.t }) { Bar(it, tall, (g.field * 0.54f).coerceAtMost(300.dp)) } }
}

// (a mood: its colours one over the other; its name turned on its side, or, picked, as large as its bar)
@Composable
private fun Bar(m: Item, tall: Dp, wide: Dp) {
    val w by animateDpAsState(if (m.on) wide else 46.dp, tween(340, easing = OUT), label = "bar")
    val c = remember(m.c) { m.c.map(::rgb) }
    val four = c.size == 4 // (its ground, its colour, the other one, its ink; Auto's and Mood swing's: all they have)
    val name = m.t.substringBefore(" | ")
    val top = if (four) c[1] else Color(0xFF0B0B10)
    val ink = remember(top) { listOf(c.getOrElse(0) { Color.Black }, Color.Black, Color.White).maxBy { contrast(top, it) } }
    Box(Modifier.width(w).fillMaxHeight().tap { Core.press(m.go) }.drawBehind {
        drawRect(top); val a = size.height * 0.64f
        if (four) { val b = size.height * 0.89f; drawRect(c[2], Offset(0f, a), Size(size.width, b - a + 1f)); drawRect(c[0], Offset(0f, b), Size(size.width, size.height - b)) }
        else { val h = (size.height - a) / c.size.coerceAtLeast(1); c.forEachIndexed { i, x -> drawRect(x, Offset(0f, a + i * h), Size(size.width, h + 1f)) } }
    }.clipToBounds()) {
        if (m.on) Poster(name, wide - 28.dp, tall * 0.52f, Modifier.wrapContentSize(Alignment.TopStart, true).padding(start = 14.dp, top = 14.dp), tall * 0.55f, 1.35f) { ink }
        else BasicText(name, Modifier.align(Alignment.TopCenter).padding(top = 12.dp).layout { q, _ -> val x = q.measure(Constraints(maxWidth = (tall * 0.58f).roundToPx())); layout(x.height, x.width) { x.placeWithLayer(x.height, 0) { rotationZ = 90f; transformOrigin = TransformOrigin(0f, 0f) } } },
            serif(23.sp), softWrap = false, maxLines = 1, overflow = TextOverflow.Ellipsis, color = ColorProducer { ink })
    }
}

// (a theme on: it brings its own colours; its picture, its name on it)
@Composable
private fun Worn(l: List<Block>, g: Geo, tall: Dp) {
    val pal = LocalPal.current; val k = come()
    val t = l.firstOrNull { it.k == "themes" }?.items?.firstOrNull { it.on }?.t ?: return
    THEME_PICS[t]?.let { Image(it, t, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
    Spacer(Modifier.fillMaxSize().drawBehind { drawRect(Brush.verticalGradient(0f to pal.bg(0.04f), 0.4f to pal.bg(0.1f), 0.6f to pal.bg(1f))) })
    Box(Modifier.fillMaxSize().padding(start = g.from, bottom = 14.dp), Alignment.BottomStart) { Poster(t, g.on, tall * 0.44f, Modifier.graphicsLayer { scaleY = k(0.05f, 0.36f); transformOrigin = FOOT }, tall * 0.6f) { pal.ink } }
}

// The equalizer: the preset's name standing under the curve, pulled up and down with it at its ten points.
@Composable
private fun Sound(p: Page, g: Geo) = Box(Modifier.fillMaxSize()) {
    val pal = LocalPal.current
    val eq = p.blocks.firstOrNull { it.k == "eq" } ?: return@Box
    val sw = p.blocks.firstOrNull { it.k == "switch" }; val on = sw?.cur == "On"
    val word = if (!on) "Off" else p.blocks.firstOrNull { it.k == "chips" }?.items?.firstOrNull { it.on && !it.t.startsWith("+") }?.t ?: "Yours"
    val rest = remember(p.blocks) { p.blocks.filter { it !== eq && it !== sw }.map { if (it.k == "title" && it.t == "Presets and bands") it.copy(t = "Presets") else it } }
    val tall = if (g.beside) g.h - g.top - HEAD - g.foot - 10.dp else (g.h * if (g.h < 700.dp) 0.31f else 0.36f).coerceIn(190.dp, 330.dp) // (a small phone: room for the presets under it)
    val high = g.top + HEAD + tall
    val l = pages(p, rest, g, if (g.beside) g.h - g.top - g.foot - NAMES - 14.dp else g.h - high - g.foot - NAMES - 14.dp)
    if (l.isEmpty()) return@Box
    val ink = { pal.ink }; val up = typing(p, g)
    var q by remember { mutableStateOf("") }
    var find by remember { mutableStateOf(false) }
    androidx.activity.compose.BackHandler(find && Ui.sheet?.key == p.key) { find = false; q = "" }
    // (a preset held, or a new one's name: what's asked is before them all)
    val ask = rest.indexOfFirst { it.k == "btns" }.let { it >= 0 && it < rest.indexOfFirst { b -> b.k == "chips" } }
    Kept(p, l) { pager ->
        LaunchedEffect(ask) { val i = pager.currentPage.mod(l.size); if (ask && i > 0) pager.animateScrollToPage(pager.currentPage - i) }
        Under(g, if (find || up) g.top + HEAD + 8.dp else high) {
            if (find && q.isNotBlank()) Hits(p, q)
            else { Names(l.map { it.t }, pager, g.page - M * 2); Leaves(l, pager, 2, Modifier.fillMaxWidth().weight(1f)) }
        }
        Column(Modifier.width(g.field)) {
            Top(g, ink, { if (!find) Run(ONOFF, listOf(on, !on), 96.dp, Modifier.padding(end = 9.dp), 25.sp, 44.dp, 18.dp, true, { pal.ink(0.7f) }, { pal.acc }) { if ((it == 0) != on) Core.press(sw?.go ?: "") }; Tool(if (find) "X" else "FIND", 15.dp, 44.dp, ink) { find = !find; q = "" } }) { if (find) Find(p.find, q, ink) { q = it } else Label("Sound", ink) }
            if (!find && !up) Bent(eq, word, on, Modifier.padding(start = g.from).width(g.on).height(tall))
        }
    }
}

// (the word's outline as many short lines, so that its top can go with the curve: x, y, and whether a line leads to it)
private class Bend(t: String, f: Typeface) {
    val p: FloatArray; val w: Float; val h: Float
    init {
        val k = ink(t, f); w = k.w; h = k.h
        val a = k.path.approximate(0.6f); val out = ArrayList<Float>(a.size * 2); val step = w / 90
        for (i in a.indices step 3) {
            val x = a[i + 1]; val y = a[i + 2]
            if (i == 0 || a[i] == a[i - 3] && (x != a[i - 2] || y != a[i - 1])) { out += x; out += y; out += 0f; continue }
            val dx = x - a[i - 2]; val dy = y - a[i - 1]; val n = (abs(dx) / step).toInt() + 1
            for (j in 1..n) { out += a[i - 2] + dx * j / n; out += a[i - 1] + dy * j / n; out += 1f }
        }
        p = out.toFloatArray()
    }
}

@Composable
private fun Bent(b: Block, t: String, on: Boolean, modifier: Modifier) {
    val m = b.items.size
    if (m < 2) return
    val pal = LocalPal.current; val f = letters().poster; val coming = come()
    val bend = remember(t, f) { Bend(t.uppercase(), f) }
    val v = remember(m) { List(m) { mutableFloatStateOf(b.items[it].num) } }
    var held by remember { mutableIntStateOf(-1) }
    // (another preset: the curve goes over to it)
    LaunchedEffect(b.items, held < 0) {
        if (held >= 0 || (0 until m).all { v[it].floatValue == b.items[it].num }) return@LaunchedEffect
        val from = FloatArray(m) { v[it].floatValue }
        clock(0.35f) { s -> val x = OUT.transform((s / 0.35f).coerceIn(0f, 1f)); for (i in 0 until m) v[i].floatValue = from[i] + (b.items[i].num - from[i]) * x }
    }
    val now by rememberUpdatedState(b)
    val path = remember { android.graphics.Path() }
    val top = 30.dp
    val y = { x: Float, tall: Float, d: Float -> top.value * d + (tall * 0.78f - top.value * d) * (now.to - x) / (now.to - now.from) }
    Box(modifier) {
        Spacer(Modifier.fillMaxSize().pointerInput(m) {
            awaitEachGesture {
                val d = awaitFirstDown()
                val i = (d.position.x / size.width * m).toInt().coerceIn(0, m - 1)
                val a = y(now.to, size.height.toFloat(), density); val h = y(now.from, size.height.toFloat(), density) - a
                val put = { p: Float -> val x = ((now.to - ((p - a) / h).coerceIn(0f, 1f) * (now.to - now.from)) * 2).roundToInt() / 2f; if (x != v[i].floatValue) { v[i].floatValue = x; Core.press(now.go, "$i:$x") } }
                held = i
                try { d.consume(); put(d.position.y); while (true) { val e = awaitPointerEvent().changes.firstOrNull { it.id == d.id } ?: break; if (!e.pressed) break; e.consume(); put(e.position.y) } } finally { held = -1 }
            }
        }.drawBehind {
            val foot = size.height - 26.dp.toPx(); val up = coming(0.06f, 0.4f)
            val at = FloatArray(m) { y(v[it].floatValue, size.height, density) }
            // (through its points, level before the first and after the last)
            val curve = { x: Float -> val q = (x / size.width * m - 0.5f).coerceIn(0f, m - 1f); val i = min(q.toInt(), m - 2); val s = q - i; val e = s * s * (3 - 2 * s); at[i] * (1 - e) + at[i + 1] * e }
            path.rewind()
            val p = bend.p; val kx = size.width / bend.w; val air = 9.dp.toPx()
            for (i in p.indices step 3) {
                val x = p[i] * kx; val to = foot - (1f - p[i + 1] / bend.h) * (foot - curve(x) - air).coerceAtLeast(0f) * up
                if (p[i + 2] == 0f) path.moveTo(x, to) else path.lineTo(x, to)
            }
            pen.color = pal.ink(if (on) 0.92f else 0.3f).toArgb()
            drawContext.canvas.nativeCanvas.drawPath(path, pen)
            for (z in floatArrayOf(b.to, 0f, b.from)) y(z, size.height, density).let { drawLine(pal.ink(0.13f), Offset(0f, it), Offset(size.width, it), 1.dp.toPx()) }
            val c = if (on) curveColour(pal, pal.acc) else pal.ink(0.5f); val dot = curveDot(); val n = 72; val line = androidx.compose.ui.graphics.Path()
            for (i in 0..n) { val x = size.width * i / n; if (i == 0) line.moveTo(x, curve(x)) else line.lineTo(x, curve(x)) }
            drawPath(line, c, style = Stroke(1.8.dp.toPx()))
            for (i in 0 until m) drawCircle(c, dot.toPx() * if (i == held) 1.5f else 1f, Offset(size.width * (i + 0.5f) / m, at[i]))
        })
        Row(Modifier.fillMaxWidth().align(Alignment.BottomStart).height(22.dp)) { for (it in b.items) Txt(it.t.uppercase(), mono(8.5.sp, true), Modifier.weight(1f), align = TextAlign.Center) { pal.ink(0.75f) } }
        // (each point's number, over it)
        for (i in 0 until m) Txt(v[i].floatValue.let { x -> (if (x > 0) "+" else "") + (if (abs(x % 1f) < 0.05f) "${x.roundToInt()}" else "${(x * 2).roundToInt() / 2f}") }, poster(12.sp), Modifier.layout { q, c ->
            val x = q.measure(Constraints()); layout(c.maxWidth, c.maxHeight) { x.place((c.maxWidth * (i + 0.5f) / m - x.width / 2f).roundToInt(), (y(v[i].floatValue, c.maxHeight.toFloat(), density) - x.height - 8.dp.toPx()).roundToInt()) }
        }) { pal.ink(if (on) 1f else 0.5f) }
    }
}

// What plays next: the next song's cover as large as the screen is wide, its name on it; what's after it under it.
@Composable
private fun Queue(p: Page, g: Geo) {
    val pal = LocalPal.current; val k = come()
    val (now, next, rest) = remember(p.blocks) {
        val l = ArrayList(p.blocks)
        var now: Item? = null
        val i = l.indexOfFirst { it.k == "title" && it.t == "Now playing" }
        if (i >= 0) { l.removeAt(i); if (l.getOrNull(i)?.k == "songs") now = l.removeAt(i).items.firstOrNull() }
        // (the next one is the cover: the list goes on from the one after it — `n`: what the ones left out make its places off by)
        val j = l.indexOfFirst { it.k == "songs" }
        val next = l.getOrNull(j)?.items?.firstOrNull()
        if (next != null) { if (l[j].items.size > 1) l[j] = l[j].copy(items = l[j].items.drop(1), n = 1) else { l.removeAt(j); if (j > 0 && l[j - 1].k == "title") l.removeAt(j - 1) } }
        Triple(now, next, l as List<Block>)
    }
    val side = if (g.beside) g.h else min(g.w.value * 0.9f, g.h.value * 0.5f).dp
    val list = remember { LazyListState() }; val words = remember { mutableIntStateOf(0) }
    val of = next ?: now
    // (a bright cover on a dark page, or a dark one on a light page: its words in the page's own colour, on the cover's)
    val foot by produceState(0, of?.art) { value = of?.art?.takeIf { it.isNotEmpty() }?.let { a -> withContext(Dispatchers.IO) { Images.foot(a) } } ?: 0 }
    val turned = foot != 0 && Color(foot).let { contrast(it, pal.bg) > 9f && contrast(it, pal.ink) < 2f }
    val ground = { a: Float -> if (turned) lerp(Color(foot), if (pal.bg.luminance() < 0.2f) Color.White else Color.Black, 0.4f).copy(alpha = a) else pal.bg(a) }
    val ink = { if (of == null) pal.on else if (turned) pal.bg else pal.ink }
    val cover = @Composable { m: Modifier -> Box(m.clipToBounds().tap(next?.menu?.takeIf { it.isNotEmpty() }?.let { { Core.press(it) } }, next != null, go = next?.go ?: "") { next?.let { Core.press(it.go) } }) {
        Spacer(Modifier.fillMaxSize().drawBehind { val x = k(0f, 0.32f); field(pal.field, Size(size.width, size.height * x)) })
        if (of != null && of.art.isNotEmpty()) AnimatedContent(of.art, Modifier.fillMaxSize(), { fadeIn(tween(420)) togetherWith fadeOut(tween(420)) }, label = "cover") { Cover(it, g.field, Modifier.fillMaxSize(), "") }
        if (of != null) Spacer(Modifier.fillMaxSize().drawBehind { drawRect(Brush.verticalGradient(0f to ground(0.66f), 0.3f to ground(0.06f), 0.42f to ground(0.12f), 1f to ground(0.86f))); if (turned && g.beside) drawRect(Brush.verticalGradient(0f to pal.bg(0.7f), 1f to pal.bg(0f), endY = g.top.toPx() * 1.3f)) })
        Column(Modifier.align(Alignment.BottomStart).onSizeChanged { words.intValue = it.height }.padding(start = g.from, bottom = 18.dp + if (g.beside) g.foot else 0.dp)) {
            if (of == null) Poster("Nothing yet", g.on, side * 0.4f) { pal.on } else {
                Txt(of.a, serif(29.sp), Modifier.width(g.on).padding(bottom = 6.dp).graphicsLayer { alpha = k(0.1f, 0.3f) }) { ink() }
                AnimatedContent(named(of.t), Modifier, { fadeIn(tween(300)) togetherWith fadeOut(tween(200)) }, label = "title") { Poster(it, g.on, side * 0.42f, Modifier.graphicsLayer { scaleY = k(0.06f, 0.4f); transformOrigin = FOOT }, side * 0.5f, 1.12f) { ink() } }
            }
        }
    } }
    // (gone up so far that its words are under the page's top line)
    val edge = with(LocalDensity.current) { (side - g.top - HEAD).toPx() }
    val gone by remember(edge) { derivedStateOf { list.firstVisibleItemIndex > 0 || list.firstVisibleItemScrollOffset > edge - words.intValue } }
    val head = @Composable { Top(g, { if (gone && !g.beside) pal.ink else ink() }, next?.drop?.takeIf { it.isNotEmpty() }?.let { { Tool("X", 14.dp, 44.dp, { if (gone && !g.beside) pal.ink else ink() }) { Core.press(it) } } }) {
        // (when it comes, second by second)
        var left by remember { mutableIntStateOf(-1) }
        LaunchedEffect(Unit) { while (true) { left = Ui.now?.let { if (it.dur > 1f) (it.dur - Ui.place()).toInt() else -1 } ?: -1; delay(500) } }
        Label(if (next == null) (if (now == null) "Queue" else "Now") else "Next" + if (left >= 0 && Ui.repeat != "one") " | in ${left / 60}:${"%02d".format(left % 60)}" else "") { if (gone && !g.beside) pal.ink else ink() }
    } }
    val body = @Composable { m: Modifier, top: Boolean -> LazyColumn(m, list, PaddingValues(bottom = g.foot + 24.dp)) {
        if (top) item("cover") { cover(Modifier.fillMaxWidth().height(side)) }
        if (now != null && next != null) item("now") { Rise { Row(Modifier.fillMaxWidth().tap { Core.press(now.go) }.padding(horizontal = M).height(54.dp), verticalAlignment = Alignment.CenterVertically) {
            Caps("Now", Modifier.width(56.dp), 11.sp, true) { pal.acc }
            Cover(now.art, 36.dp, Modifier.size(36.dp))
            Txt(named(now.t), serif(23.sp), Modifier.padding(start = 12.dp).weight(1f, false))
            Caps(now.a, Modifier.padding(start = 10.dp).widthIn(max = 120.dp), 9.5.sp) { pal.ink(0.55f) }
        } } }
        blocks(rest, 2, "q")
    } }
    val y = remember { Sprung(0f) }; val scope = rememberCoroutineScope()
    val far = LocalWindowInfo.current.containerSize.height.toFloat()
    val pull = remember(far) { Pull(y, far, scope) { Ui.sheet == null } }
    LaunchedEffect(Ui.sheet == null) { if (Ui.sheet != null) y.put(0f) } // (opened again while it was still going)
    Box(Modifier.fillMaxSize().graphicsLayer { translationY = far * y.x }.nestedScroll(pull)) {
        if (g.beside) {
            Box(Modifier.width(g.field).fillMaxHeight()) { cover(Modifier.fillMaxSize()); head() }
            body(Modifier.padding(start = g.field, top = g.top).width(g.page).fillMaxHeight(), false)
        } else {
            body(Modifier.fillMaxSize(), true)
            // (its top line stays: the page's ground behind it once the cover has gone up under it)
            val a by animateFloatAsState(if (gone) 1f else 0f, tween(200), label = "head")
            Box(Modifier.fillMaxWidth().drawBehind { if (a > 0f) drawRect(pal.bg(0.95f * a)) }) { head() }
        }
    }
}

// Listen together, Play on, Everywhere: the field and what it's about, the rest under it.
@Composable
private fun Alone(p: Page, g: Geo) = Box(Modifier.fillMaxSize()) {
    val pal = LocalPal.current; val k = come(); val f = letters().poster; val den = LocalDensity.current
    val on = { pal.on }
    // (Play on: the one that plays is the word, the others what there is to choose)
    val main = if (p.key == "cast") p.blocks.firstOrNull { it.k == "rows" }?.items?.firstOrNull { it.main } else null
    val word = main?.t ?: p.word.ifEmpty { p.t }
    val note = main?.x ?: p.line
    val l = remember(p.blocks, main, p.line) { val said = p.line.trimEnd('.'); p.blocks.mapIndexedNotNull { i, b -> when {
        b.k == "title" && (i == 0 || b.t.startsWith("Listening |")) -> null
        // (a note that begins as the field's own line does: what it goes on to say)
        b.k == "text" && said.isNotEmpty() && b.t.startsWith(said) -> b.t.removePrefix(said).takeIf { it.startsWith(", ") }?.let { b.copy(t = it.drop(2).replaceFirstChar(Char::uppercase)) }
        b.k == "text" && p.line.endsWith("| " + b.t, true) -> null // (said there already)
        main != null && b.k == "rows" -> b.copy(items = b.items.filter { it !== main })
        else -> b
    } } }
    val want = (g.h * if (g.beside) 0.5f else 0.24f).coerceIn(120.dp, 240.dp)
    val tall = remember(word, f, g.on, want, den.density) { with(den) { wood(word, f, g.on.toPx(), want.toPx(), want.toPx(), 1.35f).h.toDp() } }
    val up = typing(p, g)
    // (its line goes on to a second and a third: "Your library is too big to sync (over 4 MB)")
    val row = types().row; val more = with(den) { (row.high(note, g.on.toPx(), 3) - row.one).coerceAtLeast(0f).toDp() }
    val high = if (up) g.top + HEAD + 8.dp else max((g.top + HEAD + 18.dp + tall + more + if (note.isEmpty()) 20.dp else 46.dp).value, g.h.value * 0.44f).dp
    val list = remember { LazyListState() }
    Ground(g, high)
    Under(g, high) { LazyColumn(Modifier.fillMaxSize(), list, PaddingValues(top = 10.dp, bottom = 24.dp)) {
        val at = l.indexOfFirst { it.k == "qr" }.takeIf { l.getOrNull(it + 1)?.k == "code" && l.getOrNull(it + 2)?.k == "text" } ?: -9
        l.forEachIndexed { i, b ->
            if (i == at) item("scan") { Rise { Scan(b, l[i + 1], l[i + 2].t, l[i + 1].t == word, g) } }
            else if (i == at + 1 || i == at + 2) Unit
            else if (p.key == "together" && b.k == "rows") items(if (i > 0 && l[i - 1].k == "text" && i != at + 3) 1 else 0) { Spacer(Modifier.height(14.dp)) }.also { itemsIndexed(b.items, { j, _ -> "who$i:$j" }) { j, it -> Rise { Person(it, j) } } }
            else blocks(listOf(b), 2, "$i:")
        }
    } }
    Column(Modifier.width(g.field).then(if (g.beside) Modifier else Modifier.height(high))) {
        Top(g, on) { Label(p.t, on) }
        if (up) return@Column
        Spacer(Modifier.weight(1f))
        AnimatedContent(word, Modifier.padding(start = g.from, top = 18.dp), { fadeIn(tween(260)) togetherWith fadeOut(tween(160)) }, label = "word") { Poster(it, g.on, want, Modifier.graphicsLayer { scaleY = k(0.05f, 0.36f); transformOrigin = FOOT }, up = 1.35f, color = on) }
        if (note.isNotEmpty()) Caps(note, Modifier.padding(start = g.from, top = 11.dp).width(g.on).graphicsLayer { alpha = k(0.1f, 0.3f) }, 11.sp, true, 3, color = on)
        Spacer(Modifier.height(if (g.beside) 24.dp + g.foot else 20.dp))
    }
}

// (a code to scan, and beside it what it's for, itself — unless it's the page's word —, and what copies it)
@Composable
private fun Scan(qr: Block, code: Block, note: String, said: Boolean, g: Geo) {
    val pal = LocalPal.current; val side = (min(g.on.value, g.page.value - 40f) * 0.52f).coerceIn(150f, 230f).dp
    Row(Modifier.padding(start = M, end = M, top = 10.dp, bottom = 20.dp).fillMaxWidth()) {
        Spacer(Modifier.size(side).squares(qr))
        Column(Modifier.padding(start = 18.dp).weight(1f).heightIn(min = side + 8.dp), Arrangement.SpaceBetween) {
            Column {
                // (a code of four parts: two and two)
                if (!said) Txt(code.t.split("-").let { c -> if (c.size == 4) "${c[0]}-${c[1]}-\n${c[2]}-${c[3]}" else code.t }, mono(12.5.sp, true), Modifier.padding(bottom = 8.dp), 6)
                Txt(note, mono(11.sp), Modifier, 12) { pal.ink(0.62f) }
            }
            BoxWithConstraints { Run(listOf("Copy"), listOf(false), across(), ink = { pal.ink }) { Core.press(code.go) } }
        }
    }
}

// (somebody who listens along: a band of colour, their name on it)
@Composable
private fun Person(r: Item, i: Int) {
    val pal = LocalPal.current
    val at = { when (i % 4) { 0 -> pal.a; 1 -> pal.b; 2 -> lerp(pal.a, pal.ink, 0.55f); else -> lerp(pal.b, pal.bg, 0.45f) } }
    val on = { at().let { c -> if (contrast(c, pal.bg) >= contrast(c, Color.White)) pal.bg else Color.White } }
    BoxWithConstraints(Modifier.fillMaxWidth().height(60.dp).drawBehind { drawRect(at()) }.padding(horizontal = M), Alignment.CenterStart) {
        Poster(r.t, across() - 110.dp, 32.dp, color = on)
        if (r.x.isNotEmpty()) Caps(r.x, Modifier.align(Alignment.CenterEnd), 10.sp, true, color = on)
    }
}

/** The sound button's menu: bars that stand on the screen's foot, each as tall as what there is to choose on it. */
@Composable
fun Quick() {
    val s = Ui.sheet?.takeIf { it.key == "sound" && magazine() }
    var last by remember { mutableStateOf<Page?>(null) }
    if (s != null && last !== s) last = s
    val k = remember { Sprung(0f) }
    LaunchedEffect(s != null) { if (s != null) k.open(1f) else { k.close(0f); last = null } }
    val p = last ?: return
    val pal = LocalPal.current; val g = geo()
    val bars = p.blocks.filter { it.k == "choice" }
    val most = bars.maxOfOrNull { it.opts.size } ?: return
    // (a low screen: the long ones in two columns; the words as large as their line and their bar let all of them be)
    val tall = g.h.value * 0.62f - 60f; val per = if (tall / most < 32f) 4 else most
    val cols = bars.map { (it.opts.size + per - 1) / per }; val lines = bars.indices.maxOf { (bars[it].opts.size + cols[it] - 1) / cols[it] }
    val line = min(38f, tall / lines).dp; val f = letters(); val den = LocalDensity.current
    val big = with(den) { val a = min(25.sp.toPx(), line.toPx() / 1.3f); val room = (min(g.w.value, 560f) / cols.sum() - 22f).dp.toPx(); val w = bars.maxOf { b -> b.opts.maxOf { f.most(it, a) } }; (if (w > room) a * room / w else a).toSp() }
    Box(Modifier.fillMaxSize().zIndex(2f)) {
        Spacer(Modifier.fillMaxSize().drawBehind { drawRect(Color.Black, alpha = 0.5f * k.x.coerceIn(0f, 1f)) }.then(if (s != null) Modifier.pointerInput(Unit) { detectTapGestures { Core.press("back") } } else Modifier))
        Column(Modifier.align(Alignment.BottomCenter).widthIn(max = 560.dp).fillMaxWidth().graphicsLayer { translationY = size.height * (1f - k.x.coerceAtMost(1f)) }) {
            Row(verticalAlignment = Alignment.Bottom) { bars.forEachIndexed { i, b ->
                var cur by remember(b.cur) { mutableStateOf(b.cur) }
                // (each a step under the one before it, and a shade nearer the page)
                val c = { lerp(pal.a, pal.bg, 0.12f + 0.14f * i) }; val on = { c().let { x -> if (contrast(x, pal.bg) >= contrast(x, Color.White)) pal.bg else Color.White } }
                Column(Modifier.weight(cols[i].toFloat()).drawBehind { field(c()) }.graphicsLayer { translationY = (1f - k.x.coerceAtMost(1f)) * 60.dp.toPx() * i }.padding(start = if (i == 0) M else 14.dp, top = 14.dp, bottom = 10.dp)) {
                    Caps(b.t, Modifier.padding(bottom = 4.dp), 9.5.sp, true, color = on)
                    Row { for (l in b.opts.chunked((b.opts.size + cols[i] - 1) / cols[i])) Column(Modifier.weight(1f)) {
                        for (o in l) Box(Modifier.fillMaxWidth().height(line).tap(deep = 0.05f) { cur = o; Core.press(b.go, o) }, Alignment.CenterStart) { Word1(o, o == cur, big, on) }
                    } }
                }
            } }
            p.blocks.firstOrNull { it.k == "rows" }?.items?.firstOrNull()?.let { r ->
                Box(Modifier.fillMaxWidth().drawBehind { drawRect(pal.bg); drawRect(pal.a(0.14f)) }.tap(deep = 0.02f) { Core.press(r.go) }.padding(start = M, bottom = g.foot).height(56.dp), Alignment.CenterStart) { Txt(r.t, serif(WORD)) }
            }
        }
    }
}
@Composable
private fun Word1(t: String, on: Boolean, size: TextUnit, ink: () -> Color) = Txt(if (on) t.uppercase() else t, if (on) poster(size * UP) else serif(size)) { if (on) ink() else ink().copy(alpha = 0.8f) }
