// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.layoutId
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

// The blocks a page or a panel is made of (pc/src/phone.rs says each kind), as pieces of one long list, looking as they do
// on the computer: words in the mono face's capitals, names in the serif, thin lines between, the mood's colour on what
// counts.
class Room(val side: Dp, val panel: Boolean, val menu: Boolean = false, val mag: Boolean = false) // (a page's sides, or a panel's; a small menu's; a panel's that is a page: Spread.kt)
val LocalRoom = staticCompositionLocalOf { Room(16.dp, false) }
val RED = Color(0xFFFF6B6B)

@Composable
fun across(): Int = (LocalConfiguration.current.screenWidthDp / 190).coerceIn(2, 6)

fun LazyListScope.blocks(l: List<Block>, n: Int, p: String = "") = l.forEachIndexed { i, b ->
    // (few across, and how far apart)
    fun grid(k: String, n: Int, gap: Dp, high: Dp, one: @Composable (Item, Modifier) -> Unit) {
        val rows = b.items.chunked(n)
        items(rows.size, { "$p$i:$it" }, { k }) { Rise { Line(rows[it], n, gap, high, one) } }
    }
    when (b.k) {
        // (one gone, or put in: the others move over — each known by its song, one there twice by which of them it is; a long list's by their places)
        "songs" -> if (b.move.isNotEmpty()) item("$p$i") { Rise { Movable(b) } } else {
            val of = HashMap<String, Int>()
            val keys = if (b.items.size > 99) null else b.items.map { "$p$i:${it.id}:${of.merge(it.id, 1, Int::plus)}" }
            itemsIndexed(b.items, { j, it -> keys?.get(j) ?: "$p$i:$j:${it.id}" }, { _, _ -> "song" }) { j, it -> Rise(Modifier.animateItem(null, spring(1f, 420f), tween(140))) { SongRow(it, it.go.ifEmpty { "row:${b.at + j}" }, it.menu.ifEmpty { if (it.go.isEmpty()) "more:${b.at + j}" else "" }) } }
        }
        "rows" -> itemsIndexed(b.items, { j, _ -> "$p$i:$j" }, { _, _ -> "row" }) { _, it -> Rise { RowItem(it) } }
        "grid" -> grid("grid", n, 22.dp, 8.dp) { c, m -> Card(c, m) }
        "tiles" -> grid("tiles", n, 8.dp, 4.dp) { c, m -> Tile(c, m) }
        "moods" -> grid("moods", n, 2.dp, 1.dp) { c, m -> Mood(c, m) }
        "themes" -> grid("themes", n + 1, 6.dp, 3.dp) { c, m -> if (LocalRoom.current.mag) Sight(c, m) else Theme(c, m) }
        else -> item("$p$i ${b.id}", b.k) { Rise { One(b) } }
    }
}

// one line of a grid
@Composable
private fun Line(l: List<Item>, n: Int, gap: Dp, high: Dp, one: @Composable (Item, Modifier) -> Unit) {
    val side = LocalRoom.current.side
    Row(Modifier.padding(horizontal = side, vertical = high), Arrangement.spacedBy(gap)) {
        for (it in l) one(it, Modifier.weight(1f))
        repeat(n - l.size) { Spacer(Modifier.weight(1f)) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun One(b: Block) {
    val pal = LocalPal.current
    val side = LocalRoom.current.side
    val panel = LocalRoom.current.panel
    if (LocalRoom.current.mag && b.k in PIECES) return Piece(b)
    when (b.k) {
        "hero" -> Hero(b)
        // (somebody's picture, round, and their name beside it as they write it)
        "me" -> Row(Modifier.padding(horizontal = side, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(100.dp).border(1.5.dp, pal.a, CircleShape).padding(5.dp)) { Face(b.art, emptyList(), "", 90.dp, true, Modifier.size(90.dp)) }
            BoxWithConstraints(Modifier.padding(start = 18.dp)) { Fit(b.t, ::serif, maxWidth, 12f, 34f) { pal.ink } }
        }
        "title" -> Row(Modifier.fillMaxWidth().padding(start = side, end = side, top = if (panel || Core.tv) 8.dp else 20.dp), verticalAlignment = Alignment.CenterVertically) {
            Caps(b.t, Modifier.weight(1f).padding(top = 12.dp, end = 10.dp, bottom = 12.dp), 11.sp) { pal.a }
            if (b.x.isNotEmpty()) Stub(b.x, color = { pal.ink(0.75f) }) { Core.press(b.go) }
        }
        "cards" -> LazyRow(Modifier.padding(vertical = 4.dp), contentPadding = PaddingValues(horizontal = side), horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            itemsIndexed(b.items, { j, it -> "$j:${it.t}" }, { _, _ -> "card" }) { _, it -> Card(it, Modifier.width(133.dp)) }
        }
        "top" -> Top(b)
        "terms" -> FlowRow(Modifier.padding(horizontal = side, vertical = 6.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
            for (it in b.items) Box(Modifier.height(40.dp).ring(endsRing).then(if (glassy > 0) Modifier.bead() else Modifier.border(1.dp, pal.ink.copy(alpha = 0.17f), ends)).clip(ends).tap(deep = 0.05f) { Core.press(it.go) }.padding(horizontal = 16.dp), Alignment.Center) { Txt(it.t, serif(19.sp)) }
        }
        // (one with a "menu": held, that's pressed — one of your own presets, removed)
        "chips" -> if (panel) FlowRow(Modifier.padding(horizontal = side, vertical = 6.dp), Arrangement.spacedBy(6.dp)) { for (it in b.items) Chip(it.t, it.on, holdOf(it.menu)) { Core.press(it.go) } }
            else LazyRow(Modifier.padding(vertical = 6.dp), contentPadding = PaddingValues(horizontal = side), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                items(b.items) { Chip(it.t, it.on, holdOf(it.menu)) { Core.press(it.go) } }
            }
        "choice" -> Choice(b)
        "slider" -> Set(b) { SliderRow(b) }
        "step" -> Set(b) { Step(b) }
        "switch" -> Lit { lit -> Row(Modifier.fillMaxWidth().tap(lit = lit) { Core.press(b.go) }.padding(horizontal = side, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Txt(b.t, serif(27.sp), Modifier.weight(1f))
            Caps(if (b.cur == "On") "On" else "Off", Modifier.padding(end = 10.dp))
            Switch(b.cur == "On")
        } }
        "btns" -> if (b.t.isEmpty()) Buttons(b.items, Modifier.padding(horizontal = side, vertical = 6.dp)) else Set(b) {
            // (a setting's own few: chips, as its choices are)
            if (b.items.any { it.main }) Buttons(b.items) else FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (it in b.items) Chip(it.t, it.on) { Core.press(it.go) } }
        }
        "text" -> when (b.style) {
            "kick" -> Caps(b.t, Modifier.padding(horizontal = side, vertical = 8.dp), lines = 3) { pal.a }
            "body" -> Txt(b.t, mono(12.sp), Modifier.padding(horizontal = side, vertical = 7.dp), 80) { pal.ink(0.82f) }
            else -> Txt(b.t, mono(11.sp), Modifier.padding(horizontal = side, vertical = 8.dp), 30) { pal.ink(0.55f) }
        }
        "input" -> Input(b)
        "stats" -> Column { for (l in b.items.chunked(2)) Line(l, 2, 10.dp, 5.dp) { it, m ->
            Column((if (glassy > 0) m.bead(12.dp, { pal.a }, { 0.14f }) else m.clip(RoundedCornerShape(12.dp)).drawBehind { drawRect(pal.a(0.12f)) }.border(1.dp, pal.ink.copy(alpha = 0.16f), RoundedCornerShape(12.dp))).padding(horizontal = 14.dp, vertical = 12.dp)) {
                Txt(it.v.ifEmpty { it.x }, poster(27.sp))
                Caps(it.t, Modifier.padding(top = 3.dp)) { pal.ink(0.6f) }
            }
        } }
        "bars" -> Bars(b)
        "eq" -> Eq(b)
        "empty" -> Column(Modifier.fillMaxWidth().padding(horizontal = side + 8.dp, vertical = 30.dp)) {
            if (b.icon.isNotEmpty()) Icon(b.icon, 30.dp, Modifier.padding(bottom = 14.dp)) { pal.a }
            Txt(b.t, serif(26.sp), lines = 3)
            if (b.s.isNotEmpty()) Txt(b.s, mono(12.sp), Modifier.padding(top = 8.dp), 6) { pal.ink(0.55f) }
            if (b.x.isNotEmpty()) Box(Modifier.padding(top = 18.dp)) { Pill(b.x, "") { Core.press(b.go) } }
        }
        "busy" -> Column(Modifier.padding(horizontal = side)) { Busy(b.t.ifEmpty { "Loading" }, Modifier.padding(vertical = 18.dp)); if (!panel) Hair() }
        "meter" -> Column(Modifier.padding(horizontal = side, vertical = 10.dp)) {
            if (b.t.isNotEmpty()) Caps(b.t, Modifier.padding(bottom = 8.dp), lines = 2) { pal.ink(0.7f) }
            val k by animateFloatAsState(b.num.coerceIn(0f, 1f), tween(300), label = "meter")
            Spacer(Modifier.fillMaxWidth().height(3.dp).clip(CircleShape).drawBehind { drawRect(pal.ink(0.14f)); drawRect(pal.a, size = Size(size.width * k, size.height)) })
        }
        "code" -> Row(Modifier.padding(horizontal = side, vertical = 8.dp).fillMaxWidth().ring(12.dp).then(if (glassy > 0) Modifier.bead(12.dp) else Modifier.border(1.dp, pal.ink.copy(alpha = 0.16f), RoundedCornerShape(12.dp))).clip(RoundedCornerShape(12.dp)).tap { Core.press(b.go) }.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Txt(b.t, mono(13.sp, true), Modifier.weight(1f), 6)
            Caps("Copy", Modifier.padding(start = 12.dp), bold = true) { pal.a }
        }
        "qr" -> Qr(b)
        "news" -> News(b)
        "colour" -> Colour(b)
        // (n: no taller than that, in the middle)
        "picture" -> if (b.n > 0) Box(Modifier.fillMaxWidth().padding(vertical = 8.dp), Alignment.Center) { Cover(b.art, 320.dp, Modifier.height(minOf(b.n, 330).dp).aspectRatio(if (b.num > 0) b.num else 1f).clip(RoundedCornerShape(10.dp)), "") } else Cover(b.art, 320.dp, Modifier.padding(horizontal = side, vertical = 8.dp).fillMaxWidth().aspectRatio(if (b.num > 0) b.num else 1f).clip(RoundedCornerShape(6.dp)))
        "line" -> Hair(Modifier.padding(horizontal = side))
        "gap" -> Spacer(Modifier.height(14.dp))
    }
}

/** What a version brought (pc/src/about/news.rs): each part's name, then what each point is and what's said of it — as long as it is, or (`n`) in a box no taller than that, scrolled inside. */
@Composable
private fun News(b: Block) {
    val pal = LocalPal.current
    val side = LocalRoom.current.side
    val small = b.n > 0
    val words = @Composable {
        b.items.forEachIndexed { i, it ->
            if (it.x.isNotEmpty()) Caps(it.x, Modifier.padding(top = if (i > 0) 8.dp else 0.dp, bottom = 8.dp), 11.sp) { pal.a }
            Txt(it.t, serif(if (small) 19.sp else 23.sp), lines = 3)
            Txt(it.s, mono(if (small) 11.sp else 12.sp), Modifier.padding(top = 3.dp, bottom = 14.dp), 60) { pal.ink(0.7f) }
        }
    }
    if (!small) return Column(Modifier.fillMaxWidth().padding(horizontal = side, vertical = 7.dp)) { words() }
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    val step = with(LocalDensity.current) { 90.dp.toPx() }
    val edge = RoundedCornerShape(if (LocalRoom.current.mag) 0.dp else 12.dp) // (a page itself: lines, no round corners)
    // (a TV: the arrows go through it, and on from its ends)
    Column(Modifier.padding(horizontal = side, vertical = 8.dp).fillMaxWidth().ring(12.dp).spot(arrow = { _, y, _ ->
        (if (y > 0) scroll.canScrollForward else y < 0 && scroll.canScrollBackward).also { if (it) scope.launch { scroll.animateScrollBy(y * step) } }
    }) {}.then(if (glassy > 0 && !LocalRoom.current.mag) Modifier.bead(12.dp) else Modifier.border(1.dp, pal.ink.copy(alpha = 0.16f), edge)).clip(edge).padding(horizontal = 15.dp)) {
        Caps(b.t, Modifier.padding(top = 14.dp, bottom = 10.dp), 11.sp)
        // (how far down it is: a thin line at its right, as a long panel's)
        Column(Modifier.heightIn(max = b.n.dp).drawWithContent {
            drawContent()
            val most = scroll.maxValue
            if (most !in 1 until Int.MAX_VALUE) return@drawWithContent
            val w = 3.dp.toPx(); val h = size.height * size.height / (size.height + most)
            drawRoundRect(pal.a, Offset(size.width + 7.dp.toPx(), (size.height - h) * scroll.value / most), Size(w, h), CornerRadius(w / 2), alpha = 0.6f)
        }.verticalScroll(scroll)) { words() }
    }
}

/** A setting: a thin line, its name in capitals, what it's set by, its note under. */
@Composable
private fun Set(b: Block, body: @Composable () -> Unit) {
    val pal = LocalPal.current
    val side = LocalRoom.current.side
    // (a row of Settings held: its menu, Hide | Pin — pc/src/phone/panels.rs)
    val held = if (b.say.startsWith("rowmenu:")) Modifier.pointerInput(b.say) { detectTapGestures(onLongPress = { Core.press(b.say) }) } else Modifier
    Column(Modifier.fillMaxWidth().then(held)) {
        Hair(Modifier.padding(horizontal = side - 8.dp))
        Column(Modifier.padding(horizontal = side).padding(top = 14.dp, bottom = 15.dp)) {
            if (b.t.isNotEmpty()) Caps(b.t, Modifier.padding(bottom = 7.dp), 11.5.sp, lines = 2)
            if (Core.tv && held !== Modifier) CompositionLocalProvider(LocalHold provides { Core.press(b.say) }, body) else body()
            if (b.s.isNotEmpty()) Txt(b.s, SMALL, Modifier.padding(top = 6.dp), 8) { pal.ink(0.55f) }
        }
    }
}

/** A dot going bright and dim, and what's being waited for. */
@Composable
fun Busy(t: String, modifier: Modifier = Modifier) {
    val pal = LocalPal.current
    val turn = turning(true, 1.4f, 30)
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Spacer(Modifier.size(8.dp).drawBehind { drawCircle(pal.a(0.25f + 0.75f * kotlin.math.abs(1f - 2f * (turn.floatValue % 1f)))) })
        Caps(t, Modifier.padding(start = 11.dp), 11.sp, lines = 3) { pal.a }
    }
}

/** A button: the main one filled with the mood's colour, the others a line round them; nothing to do: half as strong. */
@Composable
fun Pill(t: String, icon: String, main: Boolean = false, bad: Boolean = false, on: Boolean = true, go: String = "", f: () -> Unit) {
    val pal = LocalPal.current
    val kind = if (main) Key.PILL else Key.GHOST
    val ink = { if (skin.isNotEmpty()) keyInk(pal, kind, false, bad) else if (main) pal.bg else if (bad) RED else if (glassy > 0) pal.ink else pal.a }
    Row(Modifier.graphicsLayer { alpha = if (on) 1f else 0.5f }.height(38.dp).ring(if (skin.isEmpty()) endsRing else 4.dp).then(if (skin.isNotEmpty()) Modifier.key(pal, kind, false, bad) else if (glassy > 0) Modifier.bead(gem = { pal.a }, lit = { if (main) 1f else 0f }).clip(ends) else Modifier.clip(ends).drawBehind {
        if (main) drawRect(pal.a) else drawRoundRect(if (bad) RED else pal.a, Offset(0.6.dp.toPx(), 0.6.dp.toPx()), Size(size.width - 1.2.dp.toPx(), size.height - 1.2.dp.toPx()), CornerRadius(ends(size.height)), Stroke(1.2.dp.toPx()))
    }).tap(on = on, deep = 0.05f, first = main && LocalRoom.current.panel, go = go, f = f).padding(horizontal = if (main) 20.dp else 15.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon.isNotEmpty() && icon in ICONS && !main) { Icon(icon, 14.dp, color = ink); Spacer(Modifier.width(9.dp)) }
        Caps(t, bold = true, color = ink)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Buttons(l: List<Item>, modifier: Modifier = Modifier) = Column(modifier) {
    val pal = LocalPal.current
    val (words, pills) = l.partition { it.icon.isEmpty() && !it.main && it.next }
    if (pills.isNotEmpty()) FlowRow(Modifier.padding(vertical = 4.dp), Arrangement.spacedBy(10.dp), Arrangement.spacedBy(12.dp)) { for (b in pills) Pill(b.t, b.icon, b.main, b.bad, b.go.isNotEmpty(), if (b.main) b.go else "") { Core.press(b.go) } }
    if (words.isNotEmpty()) FlowRow(Modifier.padding(top = 4.dp), Arrangement.spacedBy(20.dp)) { for (b in words) Stub(b.t, color = { if (b.bad) pal.a else pal.ink }) { Core.press(b.go) } }
}

private fun holdOf(m: String): (() -> Unit)? = if (m.isEmpty()) null else ({ Core.press(m) })

@Composable
fun Chip(t: String, on: Boolean, held: (() -> Unit)? = null, f: () -> Unit) {
    val pal = LocalPal.current
    val k by animateFloatAsState(if (on) 1f else 0f, tween(180), label = "chip")
    // (31 high as on the computer, a little more of it for a finger)
    val themed = skin.isNotEmpty()
    Box(Modifier.height(38.dp).padding(vertical = 3.dp).ring(if (themed) 4.dp else endsRing).then(if (themed) Modifier.key(pal, Key.SEG, on) else if (glassy > 0) Modifier.bead(gem = { pal.a }, lit = { k }).clip(ends) else Modifier.clip(ends).drawBehind {
        val w = 1.1.dp.toPx()
        drawRoundRect(lerp(pal.ink(0.17f), pal.a, k), Offset(w / 2, w / 2), Size(size.width - w, size.height - w), CornerRadius(ends(size.height)), Stroke(w))
    }).tap(held, deep = 0.05f, f = f).padding(horizontal = 14.dp), Alignment.Center) {
        Caps(t, size = 10.5.sp, ls = 0.1f, color = { if (themed) keyInk(pal, Key.SEG, on) else lerp(pal.ink, if (glassy > 0) pal.bg else pal.a, k) })
    }
}

/** A picture and its name under it; `small`: home's. */
@Composable
fun Card(c: Item, modifier: Modifier, small: Boolean = false) {
    val pal = LocalPal.current
    Column(modifier.ring(8.dp).tap(c.menu.takeIf { it.isNotEmpty() }?.let { { Core.press(it) } }, deep = 0.04f, go = c.go) { Core.press(c.go) }) {
        val all = Modifier.fillMaxWidth()
        when {
            c.look == 2 -> Folder(c, all)
            c.look == 3 -> Case(c, all)
            // (an artist with no picture: their first letter)
            c.round && c.art.isEmpty() && c.arts.isEmpty() && c.n.isNotEmpty() -> Box(all.aspectRatio(1f).clip(CircleShape).drawBehind { drawRect(pal.ink(0.08f)) }, Alignment.Center) { Txt(c.n.uppercase(), serif(56.sp)) { pal.a } }
            c.art.isEmpty() && c.arts.isEmpty() && !c.round -> RingTile(c.icon.ifEmpty { "NOTE" }, c.t, c.n, all.aspectRatio(1f), c.ghost)
            else -> Face(c.art, c.arts, c.icon, 170.dp, c.round, all.aspectRatio(1f).then(if (c.round) Modifier else Modifier.sheen()), if (small) 84.dp else 170.dp)
        }
        val at = if (c.round) TextAlign.Center else TextAlign.Start
        Txt(c.t, serif(if (small) 14.5.sp else 17.sp), all.padding(top = if (small) 6.dp else 8.dp), 1, at)
        if (small) Caps(c.s, all.padding(top = 1.dp, bottom = 6.dp), 8.sp, align = at) { pal.ink(0.5f) }
        else if (c.s.isNotEmpty()) Caps(c.s, all.padding(top = 4.dp, bottom = 10.dp), 9.sp, lines = 3, align = at) { pal.ink(0.5f) } else Spacer(Modifier.height(10.dp))
    }
}

@Composable
private fun Tile(c: Item, modifier: Modifier) {
    val pal = LocalPal.current
    Row(modifier.height(52.dp).ring(8.dp).then(if (glassy > 0) Modifier.bead(8.dp) else Modifier).clip(RoundedCornerShape(8.dp)).drawBehind {
        if (glassy == 0) { drawRect(pal.ink(0.04f)); drawRoundRect(pal.ink(0.15f), cornerRadius = CornerRadius(8.dp.toPx()), style = Stroke(2.dp.toPx())) }
        drawRect(c.c.firstOrNull()?.let(::rgb) ?: pal.a, size = Size(4.dp.toPx(), size.height))
    }.tap(deep = 0.04f) { Core.press(c.go) }, verticalAlignment = Alignment.CenterVertically) {
        if (c.art.isNotEmpty() || c.arts.isNotEmpty()) Face(c.art, c.arts, c.icon, 52.dp, false, Modifier.size(52.dp))
        Txt(c.t, serif(17.sp), Modifier.padding(start = 14.dp, end = 8.dp), 2)
    }
}

/** The best of what was found, a card of its own (the computer's: find.rs, top_hit): its picture, its name as a poster's,
 *  what it is, and a round button that plays it or opens it. Held: a song's options. */
@Composable
private fun Top(b: Block) {
    val pal = LocalPal.current
    val r = RoundedCornerShape(16.dp)
    Column(Modifier.padding(start = LocalRoom.current.side, end = LocalRoom.current.side, top = 2.dp, bottom = 6.dp).fillMaxWidth().ring(16.dp).then(if (glassy > 0) Modifier.bead(16.dp, { pal.a }, { 0.14f }).clip(r) else Modifier.clip(r).drawBehind { drawRect(pal.a(0.1f)) }.border(1.dp, pal.ink.copy(alpha = 0.17f), r))
        .tap(b.say.takeIf { it.isNotEmpty() }?.let { { Core.press(it) } }, deep = 0.02f, go = b.go) { Core.press(b.go) }.padding(20.dp)) {
        val s = if (b.round) CircleShape else RoundedCornerShape(8.dp)
        Box(Modifier.size(112.dp).drawBehind { drawCircle(Brush.radialGradient(listOf(Color.Black.copy(alpha = 0.42f), Color.Transparent), center + Offset(0f, 16.dp.toPx()), size.width * 0.72f), size.width * 0.72f, center + Offset(0f, 16.dp.toPx())) }) { Face(b.art, emptyList(), b.icon, 112.dp, b.round, Modifier.fillMaxSize().clip(s)) }
        Row(Modifier.fillMaxWidth().padding(top = 18.dp), verticalAlignment = Alignment.Bottom) {
            Column(Modifier.weight(1f).padding(end = 18.dp)) {
                Txt(b.t.uppercase(), poster(30.sp), lines = 3)
                Caps(b.s, Modifier.padding(top = 9.dp), 10.sp, lines = 2) { pal.ink(0.6f) }
            }
            Box(Modifier.size(52.dp).then(if (glassy > 0) Modifier.bead(26.dp, { pal.a }, { 1f }) else Modifier.drawBehind { drawCircle(pal.a) }), Alignment.Center) { Icon("GO", 22.dp) { pal.bg } }
        }
    }
}

// a mood: its dot and its name
@Composable
private fun Mood(c: Item, modifier: Modifier) {
    val pal = LocalPal.current
    val l = remember(c.c) { c.c.map(::rgb) }
    val k by animateFloatAsState(if (c.on) 1f else 0f, tween(180), label = "mood")
    Row(modifier.heightIn(min = 40.dp).ring(10.dp).then(if (glassy > 0 && c.on) Modifier.bead(10.dp, { pal.a }, { 0.26f * k }) else Modifier).clip(RoundedCornerShape(10.dp)).drawBehind { if (k > 0f && glassy == 0) drawRect(pal.a(0.18f * k)) }.tap { Core.press(c.go) }.padding(horizontal = 8.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Spacer(Modifier.size(18.dp).drawBehind { orb(l, center, size.width / 2) })
        Caps(c.t, Modifier.padding(start = 10.dp), lines = 2, ls = 0.1f, color = { lerp(pal.ink, pal.a, k) })
    }
}

private val THEMES = mapOf("NetherFlow" to R.drawable.theme_netherflow, "Stickman" to R.drawable.theme_stickman, "Spider" to R.drawable.theme_spider, "Blocks" to R.drawable.theme_blocks, "Tactical" to R.drawable.theme_tactical, "Ops" to R.drawable.theme_ops, "Redline" to R.drawable.theme_redline, "Glass" to R.drawable.theme_glass)

// (each opened once, off the screens' own thread, and kept)
val THEME_PICS by lazy { val r = Core.act?.resources; THEMES.mapNotNull { (k, id) -> r?.let { android.graphics.BitmapFactory.decodeResource(it, id) }?.let { b -> k to b.asImageBitmap() } }.toMap() }

@Composable
private fun Theme(c: Item, modifier: Modifier) {
    val pal = LocalPal.current
    val k by animateFloatAsState(if (c.on) 1f else 0f, tween(180), label = "theme")
    Box(modifier.aspectRatio(1.41f).ring(9.dp).clip(RoundedCornerShape(9.dp)).tap(deep = 0.05f) { Core.press(c.go) }, Alignment.Center) {
        val pic = THEME_PICS[c.t]
        if (pic != null) Image(pic, c.t, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds)
        else { Spacer(Modifier.fillMaxSize().drawBehind { drawRect(rgb(c.c.getOrElse(0) { 0 })) }); Txt(c.t, serif(18.sp)) { rgb(c.c.getOrElse(1) { 0xffffff }) } }
        Spacer(Modifier.fillMaxSize().drawBehind { if (k > 0f) drawRoundRect(pal.a(k), Offset(1.dp.toPx(), 1.dp.toPx()), Size(size.width - 2.dp.toPx(), size.height - 2.dp.toPx()), CornerRadius(9.dp.toPx()), Stroke(2.dp.toPx())) })
    }
}

@Composable
fun SongRow(s: Item, go: String, menu: String, modifier: Modifier = Modifier, grip: (@Composable () -> Unit)? = null) = Lit { lit ->
    val pal = LocalPal.current
    val room = LocalRoom.current
    val here by remember(s.id) { derivedStateOf { s.id.isNotEmpty() && Ui.now?.id == s.id } }
    val side = if (room.mag) 44.dp else if (room.panel) 40.dp else 48.dp
    val round = RoundedCornerShape(if (room.mag) 0.dp else 4.dp)
    // (whether it has lyrics, before its artist, as the computer's rows — not one saved here, its ↓ there, nor the queue's)
    val mark by remember(s.id) { derivedStateOf { Ui.marks[s.id] } }
    val had = remember(s.id) { mark != null }
    if (!s.off && !room.panel) DisposableEffect(menu) { Core.row(menu, true); onDispose { Core.row(menu, false) } }
    Row(modifier.fillMaxWidth().height(tall(room)).tap(menu.takeIf { it.isNotEmpty() }?.let { { Core.press(it) } }, lit = lit, go = go) { Core.press(go) }.drawBehind {
        val y = size.height - 0.5.dp.toPx(); val a = room.side.toPx()
        if (!room.panel) drawLine(pal.ink(0.13f), Offset(a, y), Offset(size.width - a, y), 1.dp.toPx())
        if (s.heard > 0f) drawLine(pal.a, Offset(a, y), Offset(a + (size.width - 2 * a) * s.heard.coerceAtMost(1f), y), 1.5.dp.toPx())
    }.padding(start = room.side, end = room.side - 13.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(contentAlignment = Alignment.Center) {
            Cover(s.art, side, Modifier.size(side).clip(round))
            if (here) Box(Modifier.size(side).clip(round).drawBehind { drawRect(Color.Black.copy(alpha = 0.5f)) }, Alignment.Center) { Beats(Ui.now?.playing == true) }
        }
        Column(Modifier.weight(1f).padding(start = 12.dp, end = 8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (s.liked) { Icon("HEART_ON", 11.dp) { pal.a }; Spacer(Modifier.width(6.dp)) }
                Txt(if (room.mag) named(s.t) else s.t, serif(if (room.mag) 23.sp else if (room.panel) 18.sp else 19.5.sp)) { if (here) pal.a else pal.ink }
            }
            Row(Modifier.padding(top = if (room.mag) 0.dp else 2.dp), verticalAlignment = Alignment.CenterVertically) {
                if (s.off) { Icon("DOWN", 10.dp) { pal.a }; Spacer(Modifier.width(6.dp)) }
                else if (!room.panel) mark?.let { Mark(it, had) }
                Caps(s.a, size = 9.5.sp) { pal.ink(0.5f) }
            }
        }
        if (s.x.isNotEmpty()) Caps(s.x, if (Core.tv) Modifier.padding(end = 6.dp) else Modifier, 10.sp) { // (a TV: clear of the ring round the button after it)
            if (s.x == "Add") pal.a else pal.ink(0.5f) }
        if (grip != null) grip() else if (menu.isNotEmpty() && s.drop.isEmpty()) Tool("MORE", 16.dp, 42.dp) { Core.press(menu) }
        if (s.drop.isNotEmpty()) Tool("X", 14.dp, 42.dp) { Core.press(s.drop) }
    }
}

private val MARKS = mapOf("synced" to "Lyrics", "plain" to "Unsynced lyrics", "none" to "No lyrics")

// Whether a song has lyrics (the computer's lyrics_mark, 1.6.5's .lyb): found out while its row shows, it fades in, the
// artist making room for it; `had`: known before the row came.
@Composable
private fun Mark(k: String, had: Boolean) {
    val t = MARKS[k] ?: return
    val pal = LocalPal.current
    val show = remember { Animatable(if (had || !Ui.look.motion) 1f else 0f) }
    LaunchedEffect(Unit) { show.animateTo(1f, tween(400)) }
    val col = { (0.55f * show.value).let { if (k == "synced") pal.a(it) else pal.ink(it) } }
    Caps(t, Modifier.layout { m, c -> val p = m.measure(c); layout((p.width * OUT.transform(show.value)).roundToInt(), p.height) { p.place(0, 0) } }.padding(end = 8.dp).drawBehind {
        val d = 1.dp.toPx()
        val m = 1.75f * d // (above and below its line: the row's no higher for it)
        drawRoundRect(col(), Offset(d / 2, d / 2 - m), Size(size.width - d, size.height - d + 2 * m), CornerRadius(4 * d), Stroke(d, pathEffect = if (k == "none") PathEffect.dashPathEffect(floatArrayOf(3 * d, 3 * d)) else null))
    }.padding(horizontal = 6.dp), 8.5.sp, ls = 0.1f, color = col)
}

/** A round button with an icon alone. */
@Composable
fun Tool(icon: String, size: Dp = 20.dp, box: Dp = 44.dp, color: (() -> Color)? = null, turn: Float = 0f, f: () -> Unit) {
    val pal = LocalPal.current
    Box(Modifier.size(box).ring(endsRing).clip(ends).tap(deep = 0.16f, last = icon == "BACK", f = f), Alignment.Center) { Icon(icon, size, if (turn == 0f) Modifier else Modifier.graphicsLayer { rotationZ = turn }, color ?: { pal.ink(0.8f) }) }
}

// the song playing: three bars going up and down
@Composable
private fun Beats(on: Boolean) {
    val pal = LocalPal.current
    if (!on) { Icon("PAUSE", 14.dp) { pal.a }; return }
    val turn = turning(true, 0.9f, 30)
    Spacer(Modifier.size(18.dp, 16.dp).drawBehind {
        val w = size.width / 5
        for (i in 0..2) {
            val h = size.height * (0.35f + 0.6f * kotlin.math.abs(kotlin.math.sin((turn.floatValue + i * 0.31f) * Math.PI)).toFloat())
            drawRoundRect(pal.a, Offset(i * 2 * w, size.height - h), Size(w, h), CornerRadius(w / 2))
        }
    })
}

@Composable
fun Spin(size: Dp) {
    val pal = LocalPal.current
    val turn = turning(true, 0.9f)
    Spacer(Modifier.size(size).drawBehind { drawArc(pal.a, turn.floatValue * 360f, 250f, false, style = Stroke(1.6.dp.toPx(), cap = StrokeCap.Round)) })
}

// Songs put in another order by their handles: the one held follows the finger, the others make room. One block as high
// as all its rows, of which only those near the screen are made (a playlist of thousands at once froze), and the one held,
// wherever the list is. A TV's is held by OK, and up and down take it a row on: all the way it's the same handle the
// remote's on, and Rust hears of the order once, as it's put down (told at each row, the whole page came back each time,
// older than what was on the screen).
private const val NEAR = 8 // (rows made beyond the screen, each side: there before a fling or a shift brings them in)

@Composable
private fun Movable(b: Block) {
    val high = tall(LocalRoom.current)
    val row = with(LocalDensity.current) { high.roundToPx() }
    val screen = LocalWindowInfo.current.containerSize.height
    val held = remember { mutableIntStateOf(-1) }
    val dy = remember { mutableFloatStateOf(0f) }
    var l by remember(b.items) { mutableStateOf(b.items) }
    var first by remember { mutableIntStateOf(0) }
    val order = remember(b.items) { { from: Int, at: Int -> l = l.toMutableList().also { m -> val x = m.removeAt(from); if (at >= 0) m.add(at, x) }; Core.press("${b.move}:${b.n + from}:${b.n + at}") } } // (`n`: the queue's first, its cover — Spread.kt)
    Layout({
        val h = held.intValue
        val made = first until minOf(l.size, first + screen / row + 1 + 2 * NEAR)
        for (i in if (h < 0 || h >= l.size || h in made) made.toList() else (made + h).sorted()) key(i, l[i].id) { MoveRow(b, l, i, held, dy, order) }
    }, Modifier.onGloballyPositioned { first = ((-it.positionInWindow().y / row).toInt() - NEAR).coerceIn(0, maxOf(0, l.size - 1)) }) { m, c ->
        val rows = m.map { (it.layoutId as Int) to it.measure(c.copy(minHeight = 0)) }
        layout(c.maxWidth, l.size * row) { for ((i, p) in rows) p.placeRelative(0, i * row) }
    }
}

@Composable
private fun MoveRow(b: Block, l: List<Item>, i: Int, held: MutableIntState, dy: MutableFloatState, order: (Int, Int) -> Unit) {
    val pal = LocalPal.current
    val px = with(LocalDensity.current) { tall(LocalRoom.current).let { if (Core.tv) it.roundToPx().toFloat() else it.toPx() } } // (a TV's step: a whole row, hundreds of them never a bit off)
    val it = l[i]
    val h = held.intValue
    val to = if (h < 0) -1 else (h + (dy.floatValue / px).roundToInt()).coerceIn(0, l.lastIndex)
    val shift = when { h < 0 || i == h -> 0f; i in (h + 1)..to -> -px; i in to until h -> px; else -> 0f }
    val y by animateFloatAsState(shift, tween(if (h < 0) 0 else 180, easing = OUT), label = "make room")
    val put: () -> Unit = {
        val at = (i + (dy.floatValue / px).roundToInt()).coerceIn(-b.n, l.lastIndex) // (over the first, onto the queue's cover: that's the next one)
        if (at != i) order(i, at)
        held.intValue = -1; dy.floatValue = 0f
    }
    if (Core.tv && i == h) BackHandler(onBack = put)
    SongRow(it, it.go.ifEmpty { "row:${b.at + i}" }, it.menu, Modifier.layoutId(i).zIndex(if (i == h) 1f else 0f).graphicsLayer { translationY = if (i == held.intValue) dy.floatValue else y }.drawBehind { if (i == held.intValue) drawRect(lerp(pal.bg, pal.a, 0.18f)) }) {
        // (a TV: OK takes it, and puts it down; so do Back, and left and right, which then go on from there)
        Box(Modifier.size(42.dp).ring().spot(arrow = { _, y, n -> when {
            held.intValue != i -> false
            y == 0 -> { put(); false }
            else -> { if (Tv.paced(n) && i + (dy.floatValue / px).roundToInt() + y in l.indices) { dy.floatValue += y * px; Tv.along(y * px) }; true }
        } }) { if (held.intValue == i) put() else { held.intValue = i; dy.floatValue = 0f } }.pointerInput(i, l) {
            detectDragGestures(
                onDragStart = { held.intValue = i; dy.floatValue = 0f },
                onDragEnd = put,
                onDragCancel = { held.intValue = -1; dy.floatValue = 0f },
            ) { c, d -> c.consume(); dy.floatValue += d.y }
        }, Alignment.Center) { Icon("GRIP", 16.dp) { if (Core.tv && i == held.intValue) pal.a else pal.ink(0.5f) } }
    }
}

@Composable
private fun RowItem(r: Item) = Lit { lit ->
    val pal = LocalPal.current
    val room = LocalRoom.current
    val pic = r.art.isNotEmpty() || r.arts.isNotEmpty() || r.round
    if (room.mag && !pic) return@Lit Link(r)
    Row(Modifier.fillMaxWidth().heightIn(min = if (pic) 68.dp else if (room.menu) 40.dp else 46.dp).tap(r.menu.takeIf { it.isNotEmpty() }?.let { { Core.press(it) } }, r.go.isNotEmpty(), lit = lit) { Core.press(r.go) }.drawBehind {
        val a = room.side.toPx()
        if (!room.panel) drawLine(pal.ink(0.13f), Offset(a, size.height), Offset(size.width - a, size.height), 1.dp.toPx())
    }.padding(horizontal = room.side, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        val ink = { if (r.bad) RED else if (r.main) pal.a else pal.ink }
        if (pic) { Face(r.art, r.arts, r.icon, 48.dp, r.round, Modifier.size(48.dp)); Spacer(Modifier.width(13.dp)) }
        else if (r.icon.isNotEmpty()) { Icon(r.icon, 15.dp) { if (r.bad) RED else pal.a }; Spacer(Modifier.width(15.dp)) }
        Column(Modifier.weight(1f)) {
            if (pic) { Txt(r.t, serif(19.5.sp), color = ink); if (r.s.isNotEmpty()) Caps(r.s, Modifier.padding(top = 2.dp), 9.5.sp) { pal.ink(0.5f) } }
            else { if (room.menu) Txt(r.t, mono(12.sp, true).copy(letterSpacing = 0.06.em), lines = 2, color = ink) else Caps(r.t, size = 11.sp, lines = 2, color = ink); if (r.s.isNotEmpty()) Txt(r.s, SMALL, Modifier.padding(top = 3.dp), 3) { pal.ink(0.55f) } }
        }
        if (r.x.isNotEmpty()) Caps(r.x, Modifier.padding(start = 10.dp), 10.sp) { pal.ink(0.5f) }
        if (r.switch) { Spacer(Modifier.width(12.dp)); Switch(r.on) }
        if (r.drop.isNotEmpty()) Tool("X", 13.dp) { Core.press(r.drop) }
        if (r.next) Icon("BACK", 12.dp, Modifier.padding(start = 10.dp).graphicsLayer { rotationZ = 180f }) { pal.ink(0.55f) }
    }
}

@Composable
private fun Switch(on: Boolean) {
    val pal = LocalPal.current
    val k by animateFloatAsState(if (on) 1f else 0f, tween(180, easing = OUT), label = "switch")
    Spacer(Modifier.size(44.dp, 24.dp).then(if (glassy > 0) Modifier.bead(gem = { pal.a }, lit = { k }) else Modifier).drawBehind {
        val r = size.height / 2; val at = Offset(r + (size.width - 2 * r) * k, r); val c = ends(size.height); val n = r - 3.dp.toPx()
        if (glassy == 0) drawRoundRect(lerp(pal.ink(0.16f), pal.a, k), cornerRadius = CornerRadius(c))
        if (boxy) return@drawBehind drawRoundRect(lerp(pal.ink, pal.bg, k), at - Offset(n, n), Size(2 * n, 2 * n), CornerRadius(c * 0.75f))
        drawCircle(lerp(pal.ink, pal.bg, k), n, at)
        if (glassy > 0) dome(at, n, pal.a)
    })
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Choice(b: Block) {
    // (what's pressed shows at once; Rust's word of it comes a moment later)
    var cur by remember(b.cur) { mutableStateOf(b.cur) }
    Set(b) { FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (o in b.opts) Chip(o, o == cur) { cur = o; Core.press(b.go, o) } } }
}

fun said(b: Block, v: Float) = (if (b.step >= 1f || b.step == 0f && b.to - b.from > 20) v.roundToInt().toString() else ((v * 100).roundToInt() / 100f).toString()) + b.unit

@Composable
private fun SliderRow(b: Block) {
    val pal = LocalPal.current
    var v by remember(b.num) { mutableFloatStateOf(b.num) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Slide(if (b.to > b.from) (v - b.from) / (b.to - b.from) else 0f, Modifier.weight(1f).height(36.dp), if (b.step > 0 && b.to > b.from) b.step / (b.to - b.from) else 0.01f) { f, _ ->
            val x = b.from + f * (b.to - b.from)
            val y = if (b.step > 0) (x / b.step).roundToInt() * b.step else x
            if (y != v) { v = y; Core.press(b.go, if (b.step >= 1f) y.roundToInt().toString() else y.toString()) }
        }
        Caps(said(b, v), Modifier.widthIn(min = 62.dp).padding(start = 12.dp), 12.sp, true, align = TextAlign.End) { pal.a }
    }
}

// a number and its − and +: held down, it keeps counting
@Composable
fun Step(b: Block) {
    val pal = LocalPal.current; val mag = LocalRoom.current.mag
    var v by remember(b.num) { mutableFloatStateOf(b.num) }
    val by = { n: Int -> val to = (v + n * b.step.coerceAtLeast(1f)).coerceIn(b.from, b.to); if (to != v) { v = to; Core.press(b.go, v.roundToInt().toString()) } }
    Row(verticalAlignment = Alignment.CenterVertically) {
        for (d in listOf(-1, 1)) {
            if (d > 0) { if (mag) Txt(said(b, v).uppercase(), poster(28.sp), Modifier.widthIn(min = 96.dp).padding(horizontal = 10.dp), align = TextAlign.Center) else Caps(said(b, v), Modifier.widthIn(min = 84.dp).padding(horizontal = 12.dp), 14.sp, true, align = TextAlign.Center) { pal.a } }
            Box(Modifier.size(40.dp).ring(endsRing).spot(again = true) { by(d) }.pointerInput(b.go, d) {
                awaitEachGesture {
                    awaitFirstDown().consume()
                    var n = 0
                    while (true) {
                        by(d * if (n > 5) 5 else 1)
                        val up = withTimeoutOrNull(if (n++ == 0) 450L else 110L) { while (awaitPointerEvent().changes.any { it.pressed }) {} ; true }
                        if (up == true) break
                    }
                }
            }.then(if (glassy > 0 && !mag) Modifier.padding(1.dp).bead() else Modifier.drawBehind { val o = 1.dp.toPx(); if (!mag) drawRoundRect(pal.ink(0.17f), Offset(o, o), Size(size.width - 2 * o, size.height - 2 * o), CornerRadius(ends(size.height - 2 * o)), Stroke(o)) }), if (mag && d < 0) Alignment.CenterStart else Alignment.Center) { Icon(if (d < 0) "MINUS" else "PLUS", if (mag) 18.dp else 14.dp) { pal.ink } }
        }
    }
}

/** A line slid along, 0 … 1: `f(where, let go)`; a finger that goes up or down scrolls what it's in. `by`: a step of a TV's
 *  left and right; `draw`: how it looks (a line and its dot). */
@Composable
fun Slide(k: Float, modifier: Modifier, by: Float = 0.05f, draw: (DrawScope.(Float) -> Unit)? = null, f: (Float, Boolean) -> Unit) {
    val pal = LocalPal.current
    val go by rememberUpdatedState(f)
    Spacer(modifier.ring(8.dp, 2.dp).spot(arrow = { x, _, n -> x != 0 && true.also { go((k + x * by * if (n > 10) 4 else 1).coerceIn(0f, 1f), true) } }) {}.pointerInput(Unit) {
        val r = if (draw == null) 8.dp.toPx() else 0f
        awaitEachGesture {
            val d = awaitFirstDown()
            val at = { x: Float -> ((x - r) / (size.width - 2 * r)).coerceIn(0f, 1f) }
            var last = at(d.position.x)
            val s = awaitHorizontalTouchSlopOrCancellation(d.id) { c, _ -> c.consume() }
            if (s != null) {
                last = at(s.position.x); go(last, false)
                horizontalDrag(s.id) { it.consume(); last = at(it.position.x); go(last, false) }
                go(last, true)
            } else if (currentEvent.changes.all { !it.pressed && !it.isConsumed }) go(last, true)
        }
    }.drawBehind {
        if (draw != null) return@drawBehind draw(k.coerceIn(0f, 1f))
        val r = 8.dp.toPx(); val y = size.height / 2; val w = size.width - 2 * r; val x = r + w * k.coerceIn(0f, 1f)
        drawLine(pal.ink(0.17f), Offset(r, y), Offset(size.width - r, y), 2.dp.toPx(), StrokeCap.Round)
        drawLine(pal.a, Offset(r, y), Offset(x, y), 2.dp.toPx(), StrokeCap.Round)
        drawCircle(pal.ink, r * 0.8f, Offset(x, y))
        if (glassy > 0) dome(Offset(x, y), r * 0.8f, pal.a)
    })
}

// the accent line and what a list holds, over its name
@Composable
private fun Kick(t: String) {
    val pal = LocalPal.current
    Row(Modifier.padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Spacer(Modifier.size(34.dp, 1.dp).drawBehind { drawRect(pal.a) })
        Caps(t, Modifier.padding(start = 12.dp), 11.sp, lines = 3) { pal.a }
    }
}

@Composable
private fun Hero(b: Block) {
    val pal = LocalPal.current
    val side = LocalRoom.current.side
    val face = b.art.isNotEmpty() || b.arts.isNotEmpty() || b.icon.isNotEmpty()
    Column(Modifier.fillMaxWidth().padding(horizontal = side).padding(top = 12.dp)) {
        // (beside its cover where there's room, as the computer's; a small one always)
        val room = with(androidx.compose.ui.platform.LocalDensity.current) { androidx.compose.ui.platform.LocalWindowInfo.current.containerSize.width.toDp() } >= 600.dp
        val beside = face && !LocalRoom.current.panel
        val small = !room || b.small
        val across = if (small) 104.dp else if (Core.tv) 140.dp else if (low()) 156.dp else 190.dp
        if (beside) Row(verticalAlignment = Alignment.CenterVertically) {
            Sleeve(b, across)
            Column(Modifier.padding(start = if (b.round) 18.dp else across * 0.606f)) {
                if (b.s.isNotEmpty()) Kick(b.s)
                Txt(b.t.uppercase(), poster(if (small) 36.sp else 46.sp), lines = 2)
                if (!small && b.note.isNotEmpty()) Caps(b.note, Modifier.padding(top = 8.dp), lines = 3)
                if (b.items.isNotEmpty()) Buttons(b.items, Modifier.padding(top = 6.dp))
            }
        } else {
            if (face) { Sleeve(b, 180.dp); Spacer(Modifier.height(20.dp)) }
            if (b.s.isNotEmpty()) Kick(b.s)
            Txt(b.t.uppercase(), poster(44.sp), lines = 3)
        }
        if (b.note.isNotEmpty() && !(beside && !small)) Caps(b.note, Modifier.padding(top = 8.dp), lines = 3)
        if (b.items.isNotEmpty() && !beside) Buttons(b.items, Modifier.padding(top = 10.dp))
        Spacer(Modifier.height(16.dp))
        Hair()
    }
}

// (its capitals letter for letter, so each stays where it's typed)
private val CAPITALS = VisualTransformation { TransformedText(AnnotatedString(String(CharArray(it.text.length) { i -> it.text[i].uppercaseChar() })), OffsetMapping.Identity) }

@Composable
fun Input(b: Block, modifier: Modifier = Modifier) {
    val pal = LocalPal.current
    val side = LocalRoom.current.side
    val keys = LocalFocusManager.current
    var v by remember(b.id) { mutableStateOf(TextFieldValue(b.v, TextRange(b.v.length))) }
    val box = remember { Typing() }
    val typing = box.on
    val here = remember { mutableStateOf(false) } // (a TV: the remote's on it)
    var sent by remember(b.id) { mutableStateOf(b.v) }
    val said = remember(b.id) { mutableListOf<String>() } // (typed here and sent, not come back yet: in Search, words that aren't among them are the app's own — a suggestion or a recent search pressed)
    // (changed by the app itself — a search picked, cleared —, never under the finger that's typing)
    LaunchedEffect(b.v) { val i = said.indexOf(b.v); said.subList(0, i + 1).clear(); if (b.v != sent && (!typing || b.v.isEmpty() || b.id == "find" && i < 0)) { v = TextFieldValue(b.v, TextRange(b.v.length)); sent = b.v } }
    if (b.live) LaunchedEffect(v.text) { if (v.text != sent) { delay(280); sent = v.text; said += v.text; Core.press(b.go, v.text) } }
    val big = b.id == "find" // (Search's own: what's typed, large)
    val go = { if (v.text != sent) said += v.text; sent = v.text; Core.press(b.go, v.text); keys.clearFocus(); if (big) Tv.found() }
    if (b.focus) LaunchedEffect(b.id) { delay(280); box.start() }
    val style = if (big) poster(if (v.text.isEmpty()) 44.sp else 30.sp) else if (b.lines > 1) mono(12.sp) else serif(22.sp)
    val lit by animateFloatAsState(if (typing || here.value) 1f else 0f, tween(180), label = "typing")
    Row(modifier.padding(start = side, end = side, top = if (big) 14.dp else 6.dp, bottom = 6.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).heightIn(min = 48.dp).ring(10.dp).typed(box, b.focus, lit = here).drawBehind { drawLine(lerp(pal.ink(0.17f), pal.a, lit), Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx()) }, verticalAlignment = Alignment.CenterVertically) {
            if (b.icon.isNotEmpty() && !big) { Icon(b.icon, 14.dp) { pal.a }; Spacer(Modifier.width(12.dp)) }
            Box(Modifier.weight(1f).padding(vertical = 8.dp), Alignment.CenterStart) {
                if (v.text.isEmpty()) Txt(if (big) b.hint.uppercase() else b.hint, if (big) style else serif(if (b.lines > 1) 18.sp else 22.sp)) { pal.ink(if (big) 0.3f else 0.4f) }
                BasicTextField(v, { v = it }, Modifier.fillMaxWidth().types(box), textStyle = style.copy(color = pal.ink), cursorBrush = SolidColor(pal.a),
                    singleLine = b.lines <= 1 && !(b.id == "import" && '\n' in v.text), minLines = b.lines, maxLines = if (b.lines > 1 || b.id == "import") 8 else 1, visualTransformation = if (big) CAPITALS else VisualTransformation.None,
                    keyboardOptions = KeyboardOptions(imeAction = if (b.lines > 1) ImeAction.Default else if (b.icon == "FIND") ImeAction.Search else ImeAction.Done), keyboardActions = KeyboardActions { go() })
            }
            if (v.text.isNotEmpty() && b.icon == "FIND") Tool("X", 13.dp) { v = TextFieldValue(""); sent = ""; Core.press(b.go, "") }
            if (b.mic.isNotEmpty() && v.text.isEmpty()) Tool("MIC", 18.dp) { Core.press(b.mic) }
        }
        if (b.say.isNotEmpty()) { if (LocalRoom.current.mag) Box(Modifier.height(48.dp).tap(deep = 0.06f) { go() }.padding(start = 18.dp), Alignment.Center) { Txt(b.say.uppercase(), poster(24.sp)) { pal.acc } } else Box(Modifier.padding(start = 12.dp)) { Pill(b.say, "") { go() } } }
    }
}

@Composable
private fun Bars(b: Block) {
    val pal = LocalPal.current
    val side = LocalRoom.current.side
    // (few of them, each with a name: lines across, as the computer's top artists; many: a chart that stands)
    if (b.items.size <= 12 && b.items.any { it.x.isNotEmpty() }) Column(Modifier.padding(horizontal = side, vertical = 6.dp), Arrangement.spacedBy(8.dp)) {
        if (b.t.isNotEmpty()) Caps(b.t, size = 11.sp) { pal.a }
        for (it in b.items) Row(Modifier.fillMaxWidth().height(38.dp).clip(RoundedCornerShape(9.dp)).drawBehind { drawRect(pal.ink(0.05f)); drawRect(pal.a(0.26f), size = Size(size.width * it.num.coerceIn(0f, 1f), size.height)) }.padding(horizontal = 13.dp), verticalAlignment = Alignment.CenterVertically) {
            Txt(it.t, mono(12.sp, true), Modifier.weight(1f)); Caps(it.x, size = 10.sp) { pal.ink(0.7f) }
        }
    } else Column(Modifier.padding(horizontal = side, vertical = 8.dp)) {
        if (b.t.isNotEmpty()) Caps(b.t, Modifier.padding(bottom = 6.dp), 11.sp) { pal.a }
        Row(Modifier.fillMaxWidth().height(110.dp), Arrangement.spacedBy(3.dp), Alignment.Bottom) {
            for (it in b.items) Spacer(Modifier.weight(1f).fillMaxHeight(it.num.coerceIn(0.015f, 1f)).drawBehind { drawRoundRect(Brush.verticalGradient(listOf(lerp(pal.a, pal.ink, 0.45f), pal.a(0.85f))), cornerRadius = CornerRadius(2.dp.toPx())) })
        }
        Row(Modifier.fillMaxWidth().padding(top = 5.dp), Arrangement.SpaceBetween) {
            val few = (b.items.size / 4).coerceAtLeast(1)
            b.items.forEachIndexed { i, it -> if (i % few == 0) Txt(it.t, mono(9.sp)) { pal.ink(0.6f) } }
            if (b.items.size == 24) Txt("24", mono(9.sp)) { pal.ink(0.6f) } // (the hours of a day)
        }
    }
}

/** The equalizer's curve as Customize's Sound page has it (knobs/sound.rs): its colour (`own`: the mood's), its points' size. */
fun curveColour(pal: Pal, own: Color = pal.a) = when (Ui.look.c["sound.colour"]) { "Secondary" -> pal.b; "Ink" -> pal.ink; "Yours" -> Ui.look.c["sound.colour.rgb"]?.removePrefix("#")?.toIntOrNull(16)?.let(::rgb) ?: own; else -> own }
fun curveDot() = when (Ui.look.c["sound.points"]) { "Small" -> 4.dp; "Big" -> 8.dp; else -> 6.dp }

// The equalizer: a curve through its ten points, each held and moved up or down.
@Composable
private fun Eq(b: Block) {
    val pal = LocalPal.current
    val side = LocalRoom.current.side
    // (its points kept while one is held — the core sends its sheet back with every step, and a drag started afresh on
    // each lost the rest of the finger's way: the checks', 23 Dec —; the core's values taken in once nothing's held: a
    // preset picked, a reset)
    val v = remember(b.items.size) { b.items.map { mutableFloatStateOf(it.num) } }
    if (v.isEmpty()) return
    var held by remember { mutableStateOf(false) }
    // (a TV: the point the remote's on, and the one it moves: OK, then up and down, OK again to stop)
    val lit = remember(v) { v.map { mutableStateOf(false) } }
    var edit by remember { mutableIntStateOf(-1) }
    LaunchedEffect(b.items, held, edit) { if (!held && edit < 0) b.items.forEachIndexed { i, it -> v[i].floatValue = it.num } }
    val now by rememberUpdatedState(b)
    val col = curveColour(pal)
    val shade = when (Ui.look.c["sound.shade"]) { "Off" -> 0f; "60 %" -> 0.22f * 60 / 35; else -> 0.22f }
    val dot = curveDot()
    Column(Modifier.fillMaxWidth().padding(horizontal = side - 4.dp).padding(top = 14.dp)) {
        Box {
            Spacer(Modifier.fillMaxWidth().height(if (Core.tv) 150.dp else 190.dp).pointerInput(v) {
                awaitEachGesture {
                    val d = awaitFirstDown()
                    val i = (d.position.x / size.width * v.size).toInt().coerceIn(0, v.lastIndex)
                    val top = 14.dp.toPx(); val h = size.height - 2 * top
                    val set = { y: Float ->
                        val x = ((now.to - ((y - top) / h).coerceIn(0f, 1f) * (now.to - now.from)) * 2).roundToInt() / 2f
                        if (x != v[i].floatValue) { v[i].floatValue = x; Core.press(now.go, "$i:$x") }
                    }
                    held = true
                    try {
                        d.consume(); set(d.position.y)
                        while (true) { val e = awaitPointerEvent().changes.firstOrNull { c -> c.id == d.id } ?: break; if (!e.pressed) break; e.consume(); set(e.position.y) }
                    } finally { held = false }
                }
            }.drawBehind {
                val top = 14.dp.toPx(); val h = size.height - 2 * top
                val y = { x: Float -> top + h * (b.to - x) / (b.to - b.from) }
                val at = v.mapIndexed { i, x -> Offset(size.width * (i + 0.5f) / v.size, y(x.floatValue)) }
                for (l in listOf(b.to, b.from)) drawLine(pal.ink(0.17f), Offset(0f, y(l)), Offset(size.width, y(l)), 1.dp.toPx())
                drawLine(pal.ink(0.25f), Offset(0f, y(0f)), Offset(size.width, y(0f)), 1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(2.dp.toPx(), 2.dp.toPx())))
                val line = Path().apply {
                    moveTo(0f, at[0].y); lineTo(at[0].x, at[0].y)
                    for (i in 1 until at.size) { val m = (at[i - 1].x + at[i].x) / 2; cubicTo(m, at[i - 1].y, m, at[i].y, at[i].x, at[i].y) }
                    lineTo(size.width, at.last().y)
                }
                if (shade > 0f) drawPath(Path().apply { addPath(line); lineTo(size.width, size.height); lineTo(0f, size.height); close() }, Brush.verticalGradient(listOf(col.copy(alpha = shade), col.copy(alpha = 0f)), at.minOf { it.y }, size.height))
                drawPath(line, col, style = Stroke(1.8.dp.toPx()))
                at.forEachIndexed { i, o ->
                    if (i == edit) { drawCircle(col, dot.toPx() * 1.4f, o); drawCircle(pal.ink, dot.toPx() * 1.4f, o, style = Stroke(2.dp.toPx())) }
                    else { drawCircle(lerp(pal.bg, Color.Black, 0.3f), dot.toPx(), o); drawCircle(col, dot.toPx(), o, style = Stroke(1.6.dp.toPx())) }
                    if (lit[i].value) drawCircle(pal.a, dot.toPx() * 1.4f + 5.dp.toPx(), o, style = Stroke(2.dp.toPx()))
                }
            })
            if (Core.tv) Row(Modifier.matchParentSize()) {
                for (i in v.indices) Spacer(Modifier.weight(1f).fillMaxHeight().spot(lit = lit[i], leave = { edit = -1 }, arrow = { _, y, _ ->
                    edit == i && y != 0 && true.also { val x = (v[i].floatValue.roundToInt() - y.toFloat()).coerceIn(now.from, now.to); if (x != v[i].floatValue) { v[i].floatValue = x; Core.press(now.go, "$i:$x") } }
                }) { edit = if (edit == i) -1 else i })
            }
            Txt("+${b.to.roundToInt()}", mono(8.sp)) { pal.ink(0.6f) }
            Txt("${b.from.roundToInt()}", mono(8.sp), Modifier.align(Alignment.BottomStart)) { pal.ink(0.6f) }
        }
        Row(Modifier.fillMaxWidth().padding(top = 4.dp)) {
            b.items.forEachIndexed { i, it -> Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                val x = v[i].floatValue
                Txt((if (x > 0) "+" else "") + (if (x % 1f == 0f) "${x.toInt()}" else "$x"), mono(8.sp)) { col }
                Txt(it.t.uppercase(), mono(8.sp, true)) { pal.ink(0.75f) }
            } }
        }
        Caps(if (Core.tv) "Choose a point, then up and down change it | choose it again to stop" else "Drag the points", Modifier.padding(start = 4.dp, top = 12.dp, bottom = 10.dp), lines = 2) { pal.ink(0.55f) }
    }
}

@Composable
private fun Qr(b: Block) {
    if (b.n <= 0) return
    Box(Modifier.fillMaxWidth().padding(vertical = 10.dp), Alignment.Center) {
        Spacer(Modifier.size(210.dp).clip(RoundedCornerShape(12.dp)).squares(b))
    }
}
fun Modifier.squares(b: Block) = drawBehind {
    drawRect(Color.White)
    val c = size.width / (b.n + 6)
    for (y in 0 until b.n) for (x in 0 until b.n) if (b.bits.getOrNull(y * b.n + x) == '1') drawRect(Color.Black, Offset((x + 3) * c, (y + 3) * c), Size(c + 0.6f, c + 0.6f))
}

// A colour of your own: its hue, how strong, how bright.
@Composable
private fun Colour(b: Block) {
    val hsv = remember(b.id, b.t) { FloatArray(3).also { android.graphics.Color.colorToHSV(0xFF000000.toInt() or b.num.toInt(), it) } }
    var n by remember { mutableIntStateOf(0) }
    val col = remember(n) { android.graphics.Color.HSVToColor(hsv) and 0xFFFFFF }
    Column(Modifier.padding(horizontal = LocalRoom.current.side, vertical = 6.dp)) {
        Row(Modifier.padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Caps(b.t, Modifier.weight(1f), 11.5.sp)
            Spacer(Modifier.size(30.dp).clip(CircleShape).drawBehind { drawRect(rgb(col)) })
        }
        for (i in 0..2) Slide(if (i == 0) hsv[0] / 360f else hsv[i], Modifier.fillMaxWidth().height(36.dp)) { f, _ ->
            hsv[i] = if (i == 0) f * 359.9f else f
            n++
            Core.press(b.go, "#%06x".format(android.graphics.Color.HSVToColor(hsv) and 0xFFFFFF))
        }
    }
}
