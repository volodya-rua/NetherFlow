// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.content.Context
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerDefaults
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.floor

// A panel with pages of its own, as the computer's (Settings, Moods, the Equalizer): its sections, each cut where the
// panel ends — Settings' and the mood menu's next page named by its first row, the Equalizer's numbered — and slid sideways, round
// and round; the panel is as tall as the page in it.
class Leaf(val t: String, val of: String, val l: List<Block>, val high: Float)

/** How tall a panel is now, in pixels, by the page in it (null: as tall as what's in it). */
class Fit { var h by mutableStateOf<(() -> Float)?>(null) }

private val STRIP = 45.dp
private val STILL = Near(-1f) // (the pages, never moved to show what a TV's remote is on)
val LEAF_ROOM = PaddingValues(top = 4.dp, bottom = 12.dp)

// A style's letter — all as wide as each other, in the app's mono faces — and its lines, measured once: what a page holds
// is worked out from them, nothing laid out for it.
class Type(m: TextMeasurer, s: TextStyle) {
    private val w = m.measure("0".repeat(40), s, softWrap = false).size.width / 40f
    val one = m.measure("0", s).size.height.toFloat()
    private val more = m.measure("0\n0", s).size.height - one
    fun wide(t: String) = t.length * w
    fun high(t: String, across: Float, most: Int = 99): Float {
        if (t.isEmpty()) return 0f
        var n = 1; var x = 0f
        for (word in t.split(' ')) { val l = word.length * w; if (x > 0f && x + w + l > across) { n++; x = l } else x += (if (x > 0f) w else 0f) + l }
        return one + (n.coerceAtMost(most) - 1) * more
    }
}
class Types(m: TextMeasurer) { val chip = Type(m, caps(10.5.sp, ls = 0.1f)); val name = Type(m, caps(11.5.sp)); val row = Type(m, caps(11.sp)); val small = Type(m, SMALL); val body = Type(m, mono(12.sp)); val big = m.measure("Ag", serif(27.sp)).size.height.toFloat() }
private var types: Pair<Any, Types>? = null
@Composable
fun types(): Types {
    val m = rememberTextMeasurer(0)
    val den = LocalDensity.current
    val of = listOf(faces, skin, den.density, den.fontScale)
    return remember(of) { types?.takeIf { it.first == of }?.second ?: Types(m).also { types = of to it } }
}

// How tall a block comes out in a panel `w` wide between its sides (Blocks.kt has the sizes: the same ones).
private fun Density.high(b: Block, w: Float, n: Int, t: Types, mag: Letters?): Float {
    if (mag != null) tall(b, w, mag, t.name::high, t.small::high)?.let { return it }
    fun d(x: Int) = x * density
    fun wrap(l: List<Float>, gap: Float, row: Float, between: Float): Float {
        var x = 0f; var rows = 1
        for (c in l) { val a = c.coerceAtMost(w); if (x > 0f && x + gap + a > w + 0.5f) { rows++; x = a } else x += (if (x > 0f) gap else 0f) + a }
        return rows * row + (rows - 1) * between
    }
    fun chips(l: List<String>) = wrap(l.map { t.chip.wide(it) + d(28) }, d(6), d(38), 0f)
    fun pills(l: List<Item>): Float {
        val (words, p) = l.partition { it.icon.isEmpty() && !it.main && it.next }
        return (if (p.isEmpty()) 0f else d(8) + wrap(p.map { t.chip.wide(it.t) + d(if (it.icon.isEmpty() || it.main) 40 else 53) }, d(10), d(38), d(12))) + if (words.isEmpty()) 0f else d(4) + wrap(words.map { t.chip.wide(it.t) }, d(20), d(44), 0f)
    }
    fun set(body: Float) = d(30) + (if (b.t.isEmpty()) 0f else t.name.high(b.t, w, 2) + d(7)) + body + if (b.s.isEmpty()) 0f else d(6) + t.small.high(b.s, w, 8)
    fun rows(k: Int) = (b.items.size + k - 1) / k
    return when (b.k) {
        "choice" -> set(chips(b.opts))
        "slider" -> set(d(36))
        "step" -> set(d(40))
        "switch" -> d(20) + maxOf(t.big, d(24))
        "chips" -> d(12) + chips(b.items.map { it.t })
        "btns" -> if (b.t.isEmpty()) d(12) + pills(b.items) else set(if (b.items.any { it.main }) pills(b.items) else chips(b.items.map { it.t }))
        "text" -> if (b.style == "kick") d(16) + t.chip.high(b.t, w, 3) else d(16) + t.body.high(b.t, w)
        "rows" -> b.items.fold(0f) { a, it -> a + maxOf(d(if (it.art.isNotEmpty() || it.arts.isNotEmpty() || it.round) 68 else 46), d(16) + t.row.high(it.t, w - d(70), 2) + if (it.s.isEmpty()) 0f else d(3) + t.small.high(it.s, w - d(if (it.x.isEmpty()) 60 else 100), 3)) }
        "moods" -> rows(n) * d(42)
        "themes" -> rows(n + 1) * ((w - d(6) * n) / (n + 1) / 1.41f + d(6))
        "tiles" -> rows(n) * d(60)
        "grid" -> rows(n) * ((w - d(22) * (n - 1)) / n + d(78))
        "songs" -> b.items.size * d(55)
        "input" -> d(64)
        "news" -> d(40 + b.n) + t.chip.one
        "eq" -> d(if (Core.tv) 228 else 268)
        "colour" -> d(156)
        "line" -> d(1)
        "gap" -> d(14)
        "title" -> d(8) + d(24) + t.row.one
        else -> d(120)
    }
}

/** The panel's pages: `w` between its sides, `h` a page's most; `mag`: a panel that is a page itself (Spread.kt), by its letters. */
fun Density.leaves(l: List<Block>, w: Float, h: Float, n: Int, t: Types, rows: Boolean, mag: Letters? = null): List<Leaf> {
    val out = ArrayList<Leaf>()
    var name = ""; var part = ArrayList<ArrayList<Block>>(); var room = ArrayList<Float>()
    fun close() {
        // (one line alone on the last page: the page before gives it its own last)
        val last = part.lastOrNull(); val from = part.getOrNull(part.size - 2)
        if (last != null && from != null && from.size > 2 && last.size == 1 && (mag != null || last[0].k == "rows" && last[0].items.size == 1)) {
            val b = from.removeAt(from.lastIndex); val a = high(b, w, n, t, mag)
            last.add(0, b); room[room.lastIndex] += a; room[room.lastIndex - 1] -= a
        }
        // (`rows`, Settings: a section's next page by its first row's name, never a number)
        part.forEachIndexed { i, x ->
            // (a line of words is no name: what's before its colon, "Playing now: …", or none)
            val first = x.firstOrNull()?.let { if (it.k == "text") it.t.substringBefore(": ", "") else it.t }.orEmpty()
            val goesOn = first.isEmpty() || first == part.getOrNull(i - 1)?.lastOrNull()?.t // (the moods, or a row, carrying on from the page before)
            val own = first.takeIf { rows && i > 0 && !goesOn && out.none { o -> o.t == it } }
            // (carrying on: "More …", then "Even more …", as the computer's pages — never a number, the user's word, 22 Dec)
            val more = when (first) { "Background" -> "backgrounds"; "Extreme look" -> "looks"; "" -> name.lowercase(); else -> first.lowercase() }
            val next = if (rows && i > 0) listOf("More $more", "Even more $more").firstOrNull { c -> out.none { o -> o.t == c } } else null
            out.add(Leaf(own ?: next ?: if (part.size > 1 && (!rows || i > 0)) "$name ${i + 1}" else name, name, x, room[i]))
        }
        part = ArrayList(); room = ArrayList()
    }
    for (b in l) {
        if (b.k == "title") { close(); name = b.t; continue }
        // (many alike: line by line, as many as fit)
        val by = when (b.k) { "rows", "songs" -> 1; "moods", "grid", "tiles" -> n; "themes" -> n + 1; else -> 0 }
        val bits = if (by == 0) (if (mag != null) cut(b, w, h, high(b, w, n, t, mag), mag) else listOf(b)) else b.items.chunked(by).map { b.copy(items = it) }
        for (x in bits) {
            val a = high(x, w, n, t, mag)
            // (what's found as you type stays under what's typed: another number of pages made it all anew, the keyboard gone)
            if (part.isEmpty() || room.last() + a > h && !(Core.tv && x.k == "eq") && part.last().none { it.k == "input" }) { part.add(ArrayList()); room.add(0f) } // (a TV: the curve under its presets, scrolled to — 1.6.5's)
            val p = part.last()
            if (by > 0 && p.isNotEmpty() && p.last().k == b.k && p.last().go == b.go && p.last().t == b.t) p[p.lastIndex] = b.copy(items = p.last().items + x.items) else p.add(x)
            room[room.lastIndex] += a
        }
    }
    close()
    return out
}

private val open = HashMap<String, String>() // (each panel's page last open)

// Settings' own choices for its pages (Look.c, "setpanel.<name>": pc/src/knobs/setpanel.rs); none for the other panels
private fun setpanel(p: Page, k: String) = if (p.key == "settings" || p.key == "customize") Ui.look.c["setpanel.$k"] ?: "" else ""

/** `h`: a page's most, its strip of names not in it; `fit` is told how tall the panel is, `over` of it the panel's head. */
@Composable
fun Slides(p: Page, w: Dp, h: Dp, over: Dp, n: Int, fit: Fit, modifier: Modifier) {
    val den = LocalDensity.current
    val t = types()
    val side = LocalRoom.current.side
    // (Settings' strip as you set it: its dots alone a strip of their own size)
    val strip = setpanel(p, "strip")
    val sh = if (strip == "Dots only") 11.dp else STRIP
    val l = remember(p.blocks, w, h, n, t, sh) { with(den) { leaves(p.blocks, (w - side * 2).toPx(), (h - sh - 16.dp).toPx(), n, t, p.key == "settings" || p.key == "moods") } }
    if (l.isEmpty()) return
    Kept(p, l) { pager ->
        val now by rememberUpdatedState(l)
        val rest = with(den) { (over + sh + 16.dp).toPx() }
        DisposableEffect(pager) {
            val f = {
                val x = pager.currentPage + pager.currentPageOffsetFraction; val i = floor(x).toInt(); val k = x - i; val m = now.size
                rest + now[i.mod(m)].high * (1f - k) + now[(i + 1).mod(m)].high * k
            }
            fit.h = f
            onDispose { if (fit.h === f) fit.h = null }
        }
        Column(modifier) { Strip(l.map { it.t }, pager, w, strip); Leaves(l, pager, n, Modifier.fillMaxWidth().weight(1f)) }
    }
}

/** Where a panel's pages are: at the one that was left, the one asked for, or the one you set Settings to open on. */
@Composable
fun Kept(p: Page, l: List<Leaf>, body: @Composable (PagerState) -> Unit) {
    val opens = setpanel(p, "opens")
    val ctx = LocalContext.current
    val kept = remember(ctx) { ctx.getSharedPreferences("setpanel", Context.MODE_PRIVATE) }
    val fresh = remember(p.key) { booleanArrayOf(true) }
    val told = remember(p.key) { arrayOf(p.at) } // (the page asked for, once it's been gone to)
    val m = l.size
    // (as many pages as before, or not: at the one that was open)
    key(m) {
        // (as it opens: the page left, the first, or the one kept across restarts; after, the one it was on)
        val was = if (!fresh[0]) open[p.key] else when (opens) { "The first page" -> null; "Kept across restarts" -> kept.getString(p.key, null); else -> open[p.key] }
        val asked = if (fresh[0]) p.at else ""
        fresh[0] = false
        val at = asked.ifEmpty { was ?: "" }.let { a -> l.indexOfFirst { it.t == a }.takeIf { it >= 0 } ?: l.indexOfFirst { it.of == a }.coerceAtLeast(0) }
        val pager = rememberPagerState(m * 500 + at) { m * 1000 }
        val now by rememberUpdatedState(l)
        LaunchedEffect(pager.currentPage) { val on = now[pager.currentPage % m].t; open[p.key] = on; if (opens == "Kept across restarts") kept.edit().putString(p.key, on).apply() }
        LaunchedEffect(p.at) { val new = p.at != told[0]; told[0] = p.at; if (new && p.at.isNotEmpty()) { val to = now.indexOfFirst { it.of == p.at }; if (to >= 0 && now[pager.currentPage % m].of != p.at) pager.animateScrollToPage(pager.currentPage - pager.currentPage % m + to) } }
        body(pager)
    }
}

/** The pages themselves, slid sideways, round and round. */
@Composable
fun Leaves(l: List<Leaf>, pager: PagerState, n: Int, modifier: Modifier) {
    val m = l.size
    // (the pages beside it made once the panel stands: there before a finger slides to them)
    var near by remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) { delay(700); near = 1 }
    val spec = LocalBringIntoViewSpec.current
    CompositionLocalProvider(LocalBringIntoViewSpec provides if (Core.tv) STILL else spec) { HorizontalPager(pager, modifier, beyondViewportPageCount = near, verticalAlignment = Alignment.Top, key = { it }, userScrollEnabled = m > 1 || !LocalRoom.current.mag,
        flingBehavior = PagerDefaults.flingBehavior(pager, snapAnimationSpec = spring(1f, 900f, 1f))) { i ->
        // (a page beside the one seen is made as the slide has come to rest, one side after the other: made in the
        // middle of it, it held the finger's own pictures up; one slid to sooner than that, at once)
        val seen by remember { derivedStateOf { abs(i - pager.currentPage - pager.currentPageOffsetFraction) < 1f } }
        var made by remember { mutableStateOf(false) }
        if (!made) LaunchedEffect(Unit) {
            snapshotFlow { pager.isScrollInProgress }.collectLatest { if (!it) { delay(if (i > pager.currentPage) 60 else 160); made = true } }
        }
        if (made || seen) {
            val list = rememberLazyListState()
            CompositionLocalProvider(LocalBringIntoViewSpec provides spec) { LazyColumn(Modifier.fillMaxSize().then(bitwise()).scrolls(list), list, LEAF_ROOM) { blocks(l[i % m].l, n) } }
        }
    } }
}

// (a TV: the open page's name has the remote, left and right turn the pages)
@Composable
private fun turns(pager: PagerState): Modifier {
    val scope = rememberCoroutineScope()
    return Modifier.ring(8.dp, 5.dp).spot(wide = true, arrow = { x, _, _ -> x != 0 && true.also { if (abs(pager.targetPage - pager.currentPage) < 2) { val to = pager.targetPage + x; scope.launch { pager.animateScrollToPage(to) } } } }) {}
}

// The names of the pages: the one before, this one with its line, the next; a dot for each.
@Composable
private fun Strip(l: List<String>, pager: PagerState, across: Dp, show: String = "") {
    val pal = LocalPal.current
    val scope = rememberCoroutineScope()
    val m = l.size
    val t = types()
    // (apart by the widest and a little more, never one over the next; the far ones fade at the edges: the computer's)
    val w = maxOf((across - 24.dp) / 3, with(LocalDensity.current) { l.maxOf { t.chip.wide(it) }.toDp() } + 14.dp)
    val half = (across - 24.dp) / 2
    if (show != "Dots only") Box(Modifier.fillMaxWidth().padding(horizontal = 12.dp).height(34.dp).clipToBounds(), Alignment.Center) {
        Row(Modifier.requiredWidth(w * 5).graphicsLayer { translationX = -pager.currentPageOffsetFraction * w.toPx() }) {
            for (d in -2..2) {
                val k = { (1f - abs(d - pager.currentPageOffsetFraction)).coerceIn(0f, 1f) }
                Box(Modifier.width(w).height(34.dp).graphicsLayer { alpha = ((half - w * abs(d - pager.currentPageOffsetFraction)) / 40.dp).coerceIn(0f, 1f) }.then(if (Core.tv) (if (d == 0) turns(pager) else Modifier) else Modifier.tap(on = d != 0) { scope.launch { pager.animateScrollToPage(pager.currentPage + d) } }), Alignment.Center) { // (the open page's own name: no press)
                    Caps(l[(pager.currentPage + d).mod(m)], Modifier.wrapContentWidth(unbounded = true).drawBehind {
                        val x = k(); if (x > 0f) drawRoundRect(pal.a(x), Offset(0f, size.height + 2.dp.toPx()), Size(size.width, 2.dp.toPx()), CornerRadius(1.dp.toPx()))
                    }, 10.5.sp, ls = 0.1f, color = { lerp(pal.ink(0.5f), pal.a, k()) })
                }
            }
        }
    }
    Spacer(Modifier.fillMaxWidth().then(if (Core.tv && show == "Dots only") turns(pager) else Modifier).padding(top = 3.dp).height(8.dp).drawBehind {
        if (show == "Names only") return@drawBehind
        val gap = minOf(9.dp.toPx(), (size.width - 24.dp.toPx()) / m); val x = size.width / 2 - gap * (m - 1) / 2
        for (i in 0 until m) drawCircle(if (i == pager.currentPage % m) pal.a else pal.ink(0.22f), (if (i == pager.currentPage % m) 2.3f else 1.8f).dp.toPx(), Offset(x + i * gap, size.height / 2))
    })
}
