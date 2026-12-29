// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitTouchSlopOrCancellation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layoutId
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/** The head's icons and everything under the timeline, where the user has them (Settings › Layout). Rust keeps it
 *  (phone.rs, LAY): "at", each part's own place, once any is moved; "off", what's taken away; and each line's order, as
 *  it was kept before parts could go anywhere. */
object Lay {
    /** A part's place: in the head's room or the one under the timeline; its middle, a share of the room's width and so
     *  many dp down it; its size; the song's name's width, a share too. */
    data class Spot(val top: Boolean, val x: Float, val y: Float, val k: Float = 1f, val w: Float = 0f)

    private val ALL = mapOf(
        "top" to listOf("SEARCH", "MIC", "LIBRARY", "TOGETHER", "CAST", "SETTINGS", "EQ", "FULL"),
        "song" to listOf("COVER", "NAME", "HEART", "SING", "QUEUE", "MORE", "VOLUME"),
        "play" to listOf("BACK10", "PREV", "PLAY", "NEXT", "FWD10", "SHUFFLE", "REPEAT"),
        "time" to listOf("TIME", "SOUND", "SYNC"))
    private val ROWS = mapOf("top" to 23f, "song" to 25f, "play" to 90f, "time" to 149f) // (each line's middle in its room, in dp)
    private val NAMES = mapOf("TOGETHER" to "Listen together", "CAST" to "Play on", "EQ" to "Equalizer", "FULL" to "Full screen", "NAME" to "Song and artist", "HEART" to "Like", "PREV" to "Previous", "BACK10" to "Skip back", "FWD10" to "Skip forward")
    const val LEAST = 0.6f
    const val MOST = 2f

    var kept by mutableStateOf(emptyMap<String, List<String>>())
    var edit by mutableStateOf(false)
    var pick by mutableStateOf("") // (the one touched last, while it's edited)
    var steps by mutableIntStateOf(0) // (how many Undo has)
    private var draft by mutableStateOf<Map<String, Spot>?>(null) // (while it's edited: every part's place, as it goes)
    private val before = ArrayDeque<Map<String, List<String>>>()

    private fun whole(line: String): List<String> {
        val all = ALL.getValue(line)
        val k = kept[line].orEmpty().filter { it in all }.distinct()
        return k + (all - k.toSet()) // (one a later version adds: at the end)
    }
    /** What's taken away: the layout's own "off", or the head as it comes — Play on hidden (the user's word, 23 Dec; phone.rs's TOP_OFF). */
    val off get() = ALL.values.flatten().filter { it in (kept["off"] ?: listOf("CAST")) }
    fun of(line: String): List<String> { val o = off; return whole(line).filter { it !in o } }
    fun word(id: String) = NAMES[id] ?: id.lowercase().replaceFirstChar { it.uppercase() }
    fun icon(id: String) = when (id) { "COVER", "NAME" -> "NOTE"; "VOLUME" -> "VOL_HIGH"; "SOUND" -> "HEADPHONES"; "SYNC", "TIME" -> "CLOCK"; else -> id }

    private fun read(k: Map<String, List<String>>) = k["at"].orEmpty().mapNotNull { s ->
        val p = s.split(' '); val f = p.drop(2).mapNotNull { it.toFloatOrNull() }
        if (f.size == 4 && f.all { it.isFinite() } && ALL.values.any { p[0] in it }) p[0] to Spot(p[1] == "t", f[0], f[1], f[2].coerceIn(LEAST, MOST), f[3].coerceIn(0f, 1f)) else null
    }.toMap()
    private val spots by derivedStateOf { read(kept) }
    /** Every part's own place; none: the lines as the app has them. One with none of its own yet (put back, or new): the
     *  widest room between the others of its line. */
    val at by derivedStateOf {
        val m = (draft ?: spots).toMutableMap()
        if (m.isNotEmpty()) for ((line, l) in ALL) for (id in l) if (id !in m) {
            val y = ROWS.getValue(line)
            val xs = (m.filter { it.key !in off && it.value.top == (line == "top") && abs(it.value.y - y) < 20 }.map { it.value.x } + listOf(0f, 1f)).sorted()
            val i = (0 until xs.lastIndex).maxBy { xs[it + 1] - xs[it] }
            m[id] = Spot(line == "top", (xs[i] + xs[i + 1]) / 2, y, 1f, if (id == "NAME") 0.4f else 0f)
        }
        m.toMap()
    }
    fun here(top: Boolean): List<String> { val o = off; return at.filter { it.value.top == top && it.key !in o }.keys.toList() }

    private fun set(k: Map<String, List<String>>) { kept = k; Core.nativeSend("lay", JSONObject(k).toString()) }
    private fun keep(k: Map<String, List<String>>) { before.addLast(kept); if (before.size > 50) before.removeFirst(); steps = before.size; set(k) }
    private fun keepPlaces() = keep(kept + ("at" to at.map { (id, s) -> String.format(Locale.ROOT, "%s %s %.4f %.1f %.2f %.4f", id, if (s.top) "t" else "b", s.x, s.y, s.k, s.w) }))
    fun undo() { if (before.isEmpty()) return; set(before.removeAt(before.lastIndex)); steps = before.size; draft = read(kept).ifEmpty { null } }
    fun reset() { keep(emptyMap()); draft = null; pick = "" }
    /** Taken away: as long as nothing's been moved, the others of its line spread over the room it leaves. */
    fun drop(id: String) { keep(kept + ("off" to off + id)); if (spots.isEmpty()) draft = null; pick = "" }
    fun add(id: String) { keep(kept + ("off" to off - id)); if (spots.isEmpty()) draft = null else pick = id }

    // ---------- while it's edited ----------
    private class Room(val r: Rect, val dp: Float, val x: Float)
    private val rooms = HashMap<Boolean, Room>()
    private val seen = HashMap<String, Rect>() // (each part as the lines have it)
    val size = HashMap<String, IntSize>()
    var scope: CoroutineScope? = null
    fun room(top: Boolean, r: Rect, dp: Float, x: Dp) { rooms[top] = Room(r, dp, x.value * dp) }
    fun saw(id: String, r: Rect) { seen[id] = r }
    val drafted get() = draft != null
    /** The lines as they are now, each part's place read off them: from here it goes anywhere. */
    fun begin() {
        if (draft != null) return
        draft = spots.ifEmpty { null } ?: ALL.keys.flatMap(::of).mapNotNull { id ->
            val r = seen[id] ?: return@mapNotNull null
            val top = id in ALL.getValue("top"); val o = rooms[top] ?: return@mapNotNull null
            id to Spot(top, (r.center.x - o.r.left) / o.r.width, (r.center.y - o.r.top) / o.dp, 1f, if (id == "NAME") r.width / o.r.width else 0f)
        }.toMap().ifEmpty { null }
    }
    fun end() { job?.cancel(); draft = null; pick = ""; held = ""; slip = Offset.Zero; guide = Offset.Unspecified; before.clear(); steps = 0; seen.clear() }

    var held by mutableStateOf("") // (under a finger)
    var guide by mutableStateOf(Offset.Unspecified) // (what it lines up with: a line down at x, one across at y; NaN: none)
    var slip by mutableStateOf(Offset.Zero) // (let go outside: how far it still is from its place)
    private var job: Job? = null
    private var free = Offset.Zero // (its middle on the screen, as the finger has it)
    private fun middle(s: Spot): Offset { val o = rooms[s.top] ?: return Offset.Zero; return Offset(o.r.left + s.x * o.r.width, o.r.top + s.y * o.dp) }
    private fun put(s: Spot, top: Boolean, p: Offset): Spot { val o = rooms[top] ?: return s; return s.copy(top = top, x = (p.x - o.r.left) / o.r.width, y = (p.y - o.r.top) / o.dp) }
    private fun head(y: Float): Boolean { val t = rooms[true]; val b = rooms[false]; return t != null && b != null && y < (t.r.bottom + b.r.top) / 2 }

    // (`p` across, held inside the plate as it's placed)
    private fun kept(id: String, s: Spot, p: Offset, o: Room, least: Boolean): Float { val w = (size[id]?.width ?: 0).toFloat(); val x = o.r.left + w / 2; return x + (p.x - x).coerceIn(Boxes.span(id, w, s.k, o.x, o.r.width, Density(o.dp), least)) }

    fun hold(id: String) {
        val s = at[id] ?: return; val o = rooms[s.top] ?: return
        job?.cancel(); slip = Offset.Zero
        free = middle(s).let { it.copy(x = kept(id, s, it, o, true)) } // (from where it's seen)
        draft = at + (id to put(s, s.top, free)); pick = id; held = id
    }
    fun move(id: String, by: Offset) {
        val s = at[id] ?: return
        free += by
        // (near another's middle, or the room's own: in line with it)
        val top = head(free.y); val o = rooms[top] ?: return; val reach = 6 * o.dp
        val others = here(top).filter { it != id }.mapNotNull { at[it] }.map(::middle)
        val x = (others.map { it.x } + o.r.center.x).minByOrNull { abs(it - free.x) }?.takeIf { abs(it - free.x) < reach }
        val y = others.map { it.y }.minByOrNull { abs(it - free.y) }?.takeIf { abs(it - free.y) < reach }
        guide = Offset(x ?: Float.NaN, y ?: Float.NaN)
        draft = at + (id to put(s, s.top, Offset(x ?: free.x, y ?: free.y)))
    }
    /** Let go: whole inside the nearer room, its box too. */
    fun let(id: String) {
        val s = at[id] ?: return
        val p = middle(s); val top = head(p.y); val o = rooms[top] ?: return; val z = size[id] ?: IntSize.Zero
        fun inside(v: Float, a: Float, b: Float, half: Float) = if (b - a <= 2 * half) (a + b) / 2 else v.coerceIn(a + half, b - half)
        val q = Offset(kept(id, s, p, o, false), inside(p.y, o.r.top, o.r.bottom, z.height / 2f))
        guide = Offset.Unspecified
        draft = at + (id to put(s, top, q))
        keepPlaces()
        slip = p - q
        job = scope?.launch { animate(1f, 0f, animationSpec = tween(170, easing = OUT)) { v, _ -> slip = (p - q) * v }; held = "" }
    }
    fun size(id: String, k: Float, w: Float, done: Boolean) { val s = at[id] ?: return; draft = at + (id to s.copy(k = k, w = w)); if (done) keepPlaces() }
}

/** A line of parts as the app has them, in the order kept. `fill`: the one as wide as there's room for — the song's name left
 *  out where that's a letter or two of it (a small phone held sideways). */
@Composable
fun Arranged(line: String, modifier: Modifier, fill: String = "", has: (String) -> Boolean = { true }, part: @Composable (String) -> Unit) {
    val l = Lay.of(line).filter(has)
    if (line != "song" || fill !in l || !low() || Lay.edit) return Line(line, l, modifier, fill, part)
    // (Part: the cover 46 dp and 12 beside it, a button 38, a name of 64 at the least)
    BoxWithConstraints(modifier) { Line(line, if (maxWidth < l.sumOf { if (it == "COVER") 58 else if (it == fill) 64 else 38 }.dp) l - fill else l, Modifier.fillMaxSize(), fill, part) }
}

@Composable
private fun Line(line: String, l: List<String>, modifier: Modifier, fill: String, part: @Composable (String) -> Unit) {
    // (a narrow phone: all of them closer together, not the last one squeezed)
    val share = !Core.tv && (line == "play" || line == "top" || line == "song" && fill !in l)
    Row(modifier, if (l.size == 1 && fill.isEmpty()) Arrangement.Center else Arrangement.SpaceBetween, Alignment.CenterVertically) {
        for (id in l) key(id) {
            val m = if (id == fill) Modifier.weight(1f) else if (share && id != "PLAY" && id != "COVER") Modifier.weight(1f, false) else Modifier
            if (Lay.edit) Box(m.onGloballyPositioned { Lay.saw(id, it.boundsInRoot()) }) { part(id) } else if (m != Modifier) Box(m, if (id == "SOUND") Alignment.Center else Alignment.TopStart) { part(id) } else part(id)
        }
    }
}

/** One of the parts' two rooms: the head's icons' (`top`), or what's under the timeline. As the app has them (`rows`), or
 *  each at its own place; while it's edited each goes where a finger takes it, from one room to the other too. Behind them
 *  their plate, `x` in from the sides — each group's own box once they have places of their own —, the room `pad` down it. */
@Composable
fun Parts(top: Boolean, outer: Modifier, x: Dp, pad: Dp, inner: Modifier, has: (String) -> Boolean, part: @Composable (String) -> Unit, rows: @Composable () -> Unit) {
    val boxes = remember { Boxes() }
    LaunchedEffect(boxes) { boxes.run() }
    val modifier = outer.plate(x, boxes).padding(top = pad).then(inner)
    val pal = LocalPal.current
    val den = LocalDensity.current
    val own by remember { derivedStateOf { Lay.at.isNotEmpty() } }
    var box by remember { mutableStateOf(Rect.Zero) }
    val m = if (!Lay.edit) modifier else modifier.onGloballyPositioned { box = it.boundsInRoot(); Lay.room(top, box, den.density, x) }.drawBehind {
        drawRoundRect(pal.ink(0.16f), Offset(4.dp.toPx(), 0f), Size(size.width - 8.dp.toPx(), size.height), CornerRadius(12.dp.toPx()), Stroke(1.dp.toPx()))
        if (Lay.held.isNotEmpty()) {
            val y = Lay.guide.y - box.top; val x = Lay.guide.x - box.left
            if (y >= 0f && y <= size.height) drawLine(pal.a(0.8f), Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
            if (x >= 0f && x <= size.width) drawLine(pal.a(0.8f), Offset(x, 0f), Offset(x, size.height), 1.dp.toPx())
        }
    }
    if (!own) { SideEffect { boxes.back() }; Box(m) { rows() }; return }
    val all by remember(top) { derivedStateOf { Lay.here(top) } }
    Layout({ for (id in all.filter(has)) key(id) {
        val k by remember(id) { derivedStateOf { Lay.at[id]?.k ?: 1f } }
        CompositionLocalProvider(LocalDensity provides Density(den.density * k, den.fontScale)) {
            Box(Modifier.layoutId(id).then(if (id == "NAME") Modifier.drawWithContent { clipRect(-size.width, -size.height, boxes.open(id, den), 2 * size.height) { this@drawWithContent.drawContent() } } else Modifier), Alignment.CenterStart) {
                part(id)
                if (Lay.edit) Box(Modifier.matchParentSize().pointerInput(id) {
                    awaitEachGesture {
                        val d = awaitFirstDown(); d.consume(); Lay.pick = id
                        val s = awaitTouchSlopOrCancellation(d.id) { c, _ -> c.consume() } ?: return@awaitEachGesture
                        Lay.hold(id)
                        drag(s.id) { Lay.move(id, it.positionChange()); it.consume() }
                        Lay.let(id)
                    }
                }.border(1.dp, if (Lay.pick == id) pal.a else pal.ink(0.3f), RoundedCornerShape(10.dp)))
            }
        }
    } }, m) { l, c ->
        val put = l.map { q ->
            val id = q.layoutId as String; val s = Lay.at[id]
            val p = q.measure(if (id == "NAME" && s != null) Constraints.fixedWidth(minOf(s.w * c.maxWidth, c.maxWidth - 2 * (x + 12.dp).toPx()).roundToInt().coerceAtLeast(1)) else Constraints())
            if (Lay.edit) Lay.size[id] = IntSize(p.width, p.height)
            Triple(id, s, p) to if (id == "NAME") minOf(q.maxIntrinsicWidth(Constraints.Infinity), p.width) else p.width // (the name: its words, not all of its room)
        }
        layout(c.maxWidth, c.maxHeight) {
            val at = LinkedHashMap<String, Rect>()
            for ((t, wide) in put) {
                val (id, s, p) = t
                if (s == null) continue
                val by = if (Lay.held == id) Lay.slip else Offset.Zero
                val left = s.x * c.maxWidth - p.width / 2f
                val x = ((if (Lay.held == id) left else left.coerceIn(Boxes.span(id, p.width.toFloat(), s.k, x.toPx(), c.maxWidth.toFloat(), this@Layout, true))) + by.x).roundToInt(); val y = (s.y * density - p.height / 2f + by.y).roundToInt()
                p.place(x, y, if (Lay.held == id) 1f else 0f)
                at[id] = Boxes.seen(id, Rect(Offset(x.toFloat(), y + pad.toPx()), Size(wide.toFloat(), p.height.toFloat())), s.k, this@Layout)
            }
            boxes.aim(at, this@Layout)
        }
    }
}

@Composable
private fun Sign(icon: String) {
    val pal = LocalPal.current
    Box(Modifier.size(14.dp).clip(CircleShape).drawBehind { drawRect(pal.bg) }.border(1.dp, pal.a, CircleShape), Alignment.Center) { Icon(icon, 9.dp) { pal.a } }
}

/** Over the middle while it's edited: the one touched last, its size and the way out; what's taken away, each put back by a
 *  tap; Undo, Reset and Done. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Tray() {
    val pal = LocalPal.current
    Lay.scope = rememberCoroutineScope()
    DisposableEffect(Unit) { onDispose { Lay.end() } }
    val drafted = Lay.drafted
    LaunchedEffect(drafted) { if (!drafted) { repeat(3) { withFrameNanos {} }; Lay.begin() } }
    val id = Lay.pick
    val s = Lay.at[id]
    Column(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { Lay.pick = "" } }.drawBehind { drawRect(pal.bg(0.55f)) }.padding(horizontal = 24.dp, vertical = 12.dp), Arrangement.spacedBy(14.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
        Caps("Layout", size = 12.sp, bold = true) { pal.a }
        Caps("Drag to move | Tap one to resize", lines = 3, align = TextAlign.Center) { pal.ink(0.7f) }
        if (s != null && id !in Lay.off) Column(Modifier.widthIn(max = 420.dp).fillMaxWidth().border(1.dp, pal.ink(0.16f), RoundedCornerShape(14.dp)).padding(horizontal = 14.dp, vertical = 10.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Caps(Lay.word(id), Modifier.weight(1f), 12.sp, true) { pal.ink }
                Pill("Take away", "") { Lay.drop(id) }
            }
            Measure("Size", (s.k - Lay.LEAST) / (Lay.MOST - Lay.LEAST), "${(s.k * 100).roundToInt()}%") { f, done -> Lay.size(id, Lay.LEAST + f * (Lay.MOST - Lay.LEAST), s.w, done) }
            if (id == "NAME") Measure("Width", (s.w - 0.15f) / 0.85f, "${(s.w * 100).roundToInt()}%") { f, done -> Lay.size(id, s.k, 0.15f + f * 0.85f, done) }
        }
        val off = Lay.off
        if (off.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (o in off) key(o) { Box(Modifier.size(46.dp).border(1.dp, pal.ink(0.35f), RoundedCornerShape(10.dp)).tap(deep = 0.1f) { Lay.add(o) }, Alignment.Center) {
                Icon(Lay.icon(o), 20.dp) { pal.ink(0.7f) }
                Box(Modifier.align(Alignment.TopEnd)) { Sign("PLUS") }
            } }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Pill("Undo", "", on = Lay.steps > 0) { Lay.undo() }
            Pill("Reset", "", on = Lay.kept.isNotEmpty()) { Lay.reset() }
            Pill("Done", "", main = true) { Lay.edit = false }
        }
    }
}

@Composable
private fun Measure(t: String, k: Float, said: String, f: (Float, Boolean) -> Unit) {
    val pal = LocalPal.current
    Row(verticalAlignment = Alignment.CenterVertically) {
        Caps(t, Modifier.width(56.dp), 10.sp) { pal.ink(0.6f) }
        Slide(k, Modifier.weight(1f).height(36.dp), f = f)
        Caps(said, Modifier.width(52.dp), 11.sp, true, align = TextAlign.End) { pal.a }
    }
}
