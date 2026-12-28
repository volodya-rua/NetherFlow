// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.os.SystemClock
import android.view.Choreographer
import android.view.KeyEvent
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.GlobalPositionAwareModifierNode
import androidx.compose.ui.node.LayoutAwareModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.TraversableNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.node.requireDensity
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.node.traverseAncestors
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.relocation.bringIntoView
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs

// A TV, worked with its remote by 1.6.5's own rules (its page's tvMove): an arrow goes to the nearest thing that way, OK
// presses it, OK held (or the Menu button) opens its options, and only what's on top takes them. Everything pressed says
// where it is by a `spot` — Theme.kt's tap has one, a slider, a text box, the timeline their own —, so every screen has it
// from this one place. On a phone none of it is there.

/** What a spot belongs to: a page, a panel, the app's one screen. Null: to nothing the remote gets to (Shell.kt's Warm). */
val LocalLayer = staticCompositionLocalOf<String?> { null }
/** What OK held opens where the thing itself has nothing: a setting's own menu. */
val LocalHold = staticCompositionLocalOf<(() -> Unit)?> { null }

/** The screen's edges: a phone's bars and camera; a TV's, what some of them cut off (5 %: what's in them is 16 dp further in). */
val edges: WindowInsets @Composable get() = if (Core.tv) SAFE else WindowInsets.systemBars.union(WindowInsets.displayCutout)
private val SAFE = WindowInsets(32.dp, 27.dp, 32.dp, 27.dp)

/** What the remote's on is brought in sight with some of what's next to it (`k` of the list), and no further; under 0: never moved. */
class Near(private val k: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float {
        if (k < 0f) return 0f
        val m = minOf(k * containerSize, (containerSize - size) / 2).coerceAtLeast(0f)
        return if (size > containerSize || offset < m) offset - m else (offset + size - containerSize + m).coerceAtLeast(0f)
    }
}

object Tv {
    private class Layer(val name: String, val of: String) { var at: Spot? = null; var rect: Rect? = null }
    private val spots = LinkedHashSet<Spot>()
    private val lists = LinkedHashSet<Lists>()
    private val open = ArrayDeque<Layer>() // (what's on top, and what it's over: gone back to, the remote is where it was)
    private var at: Spot? = null
    private var rect: Rect? = null // (where that is, or was)
    private var col = 0f // (going up and down keeps to where it went from, over what's as wide as the page)
    private var fresh = true // (nothing pressed here yet: the best place to start changes as more comes)
    private var want: Rect? = null
    private var rows = false // (a search asked for: on to what it finds)
    private var read: Lists? = null // (a list scrolled past what the remote was on: its words read)
    private var down: Spot? = null
    private var eaten = 0
    private var moved = 0L

    /** Hide controls (Player.kt): are they gone, and how many times the remote has asked them back. */
    var asleep: () -> Boolean = { false }
    var woke by mutableIntStateOf(0)
    /** The controls back, if they were gone: that press did only this. */
    fun wake() = Core.tv && asleep().also { woke++ }

    // ---------- what's there ----------

    fun add(s: Spot) { spots.add(s) }
    fun drop(s: Spot) {
        spots.remove(s)
        if (down === s) down = null
        if (at !== s) return
        at = null
        if (read == null) { if (!fresh) { want = rect; fresh = true }; soon() }
    }
    fun add(l: Lists) { lists.add(l) }
    fun drop(l: Lists) { lists.remove(l); if (read === l) read = null }
    fun saw(s: Spot, c: LayoutCoordinates) {
        if (s === at) c.boundsInRoot().let { if (!it.isEmpty) rect = it }
        if (fresh && s.layer == open.lastOrNull()?.of) soon()
    }

    private fun all() = spots.filter { it.layer == open.lastOrNull()?.of }.mapNotNull { s -> s.rect()?.let { s to it } }

    // ---------- where the remote is ----------

    /** `name` is on top now: new, the remote starts at its beginning; gone back to, where it was. */
    fun top(name: String) {
        if (open.lastOrNull()?.name == name) return
        open.lastOrNull()?.let { it.at = at; it.rect = rect }
        val i = open.indexOfLast { it.name == name }
        if (i >= 0) while (open.size > i + 1) open.removeLast() else open.addLast(Layer(name, if (name == "home" || name == "song") "front" else name))
        val l = open.last()
        off(); read = null; fresh = true; want = l.rect; rect = l.rect
        if (i >= 0 && l.at?.isAttached == true) { fresh = false; return on(l.at!!) }
        soon()
    }
    /** The one it's on goes `y` down (Edit order: Blocks.kt), and the list with it: it stays in sight. */
    fun along(y: Float) { rect = rect?.translate(0f, y); at?.show() }
    /** On to the first of what's found, once it's there. */
    fun found() { if (Core.tv) { rows = true; fresh = true; want = null; soon() } }

    private var due = false
    fun soon() { if (!due) { due = true; Choreographer.getInstance().postFrameCallback { due = false; land() } } }
    private fun land() {
        if (!fresh) return
        val l = all().ifEmpty { return }
        val w = want
        val to = if (w != null) l.minBy { (it.second.center - w.center).getDistanceSquared() } else {
            val from = l.filter { rows && (it.first.fill || it.second.height > 100 * Ui.ppp) }.ifEmpty { l.filter { it.first.first } }.ifEmpty { l.filter { !it.first.last } }.ifEmpty { l }
            from.minWith(compareBy({ (it.second.top / 40).toInt() }, { it.second.left }))
        }
        if (to.first !== at) { on(to.first); if (w == null) Core.main.postDelayed({ if (fresh && at === to.first && to.first.cut()) to.first.show() }, 500) }
        if (w != null && to.second.contains(w.center)) { fresh = false; to.first.show() } // (there again)
    }
    private fun off() { at?.let { it.on(false); it.leave?.invoke() }; at = null }
    private fun on(s: Spot) {
        if (s !== at) off()
        at = s; read = null; col = 0f; rect = s.rect() ?: rect; s.on(true)
        if (Core.debug) android.util.Log.d("NetherFlow", "tv ${s.layer} ${rect?.let { "${it.left.toInt()} ${it.top.toInt()} ${it.right.toInt()} ${it.bottom.toInt()}" }}")
    }

    // ---------- its buttons ----------

    /** A button of the remote: true, dealt with here. Volume, play and the like go on to Android, and Back to Shell.kt. */
    fun key(e: KeyEvent): Boolean {
        val c = e.keyCode; val first = e.action == KeyEvent.ACTION_DOWN && e.repeatCount == 0
        // (nothing played yet: Android has no player to give Play to)
        if (Core.tv && PlaybackService.running == null && (c == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE || c == KeyEvent.KEYCODE_MEDIA_PLAY)) { if (first) Core.press("toggle"); return true }
        if (!Core.tv || c == KeyEvent.KEYCODE_BACK || c == KeyEvent.KEYCODE_VOLUME_UP || c == KeyEvent.KEYCODE_VOLUME_DOWN || c == KeyEvent.KEYCODE_VOLUME_MUTE || c == KeyEvent.KEYCODE_HEADSETHOOK || c in KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE..KeyEvent.KEYCODE_MUTE || c in KeyEvent.KEYCODE_MEDIA_PLAY..KeyEvent.KEYCODE_MEDIA_RECORD) return false
        if (first) {
            eaten = 0
            if (Ui.intro) { Core.nativeSend("touch", "0 0"); eaten = c } else if (wake()) eaten = c
        }
        if (eaten == c) return true
        val dx = when (c) { KeyEvent.KEYCODE_DPAD_LEFT -> -1; KeyEvent.KEYCODE_DPAD_RIGHT -> 1; else -> 0 }
        val dy = when (c) { KeyEvent.KEYCODE_DPAD_UP -> -1; KeyEvent.KEYCODE_DPAD_DOWN -> 1; else -> 0 }
        if (dx != 0 || dy != 0) { if (e.action == KeyEvent.ACTION_DOWN) arrow(dx, dy, e.repeatCount); return true }
        val a = at
        if (c == KeyEvent.KEYCODE_MENU) { if (first && a != null) { finger(); a.hold()?.invoke() }; return true }
        if (c != KeyEvent.KEYCODE_DPAD_CENTER && (c != KeyEvent.KEYCODE_ENTER && c != KeyEvent.KEYCODE_NUMPAD_ENTER || Typing.on)) return false
        when {
            first -> { down = a; fresh = false; rows = false; a?.down(); if (a?.again == true) a.f() }
            a == null || a !== down -> {}
            e.action == KeyEvent.ACTION_DOWN -> if (a.again) { if (e.repeatCount > 1 && e.repeatCount % 2 == 0) a.f() } else a.hold()?.let { a.up(); down = null; finger(); it() }
            else -> { down = null; a.up(); if (!a.again) { finger(); a.f() } }
        }
        return true
    }
    // (what's opened from here opens beside it: Shell.kt)
    private fun finger() { rect?.let { r -> val d = Ui.ppp; Ui.finger = if (r.width > 400 * d) Offset(r.right - 36 * d, r.center.y) else r.center } }

    private fun arrow(dx: Int, dy: Int, n: Int) {
        if (n > 0 && at == null && due && fresh && want != null) return // (what it was on is made anew just now: there again by the next frame, and on from it)
        if (at?.arrow?.invoke(dx, dy, n) == true) { fresh = false; return }
        if (!paced(n)) return
        fresh = false; rows = false
        if (at == null && rect == null) { fresh = true; return land() }
        go(dx, dy, true)
    }
    /** An arrow's next step, or too soon for one: held (`n`: how long), eleven a second. */
    fun paced(n: Int): Boolean { val now = SystemClock.uptimeMillis(); return (n == 0 || now - moved >= 90).also { if (it) moved = now } }
    private fun go(dx: Int, dy: Int, scroll: Boolean) {
        val list = read ?: rect?.let { r -> lists.filter { it.layer == open.lastOrNull()?.of }.mapNotNull { x -> x.rect()?.takeIf { it.contains(r.center) }?.let { x to it } }.minByOrNull { it.second.height }?.first }
        val room = list?.rect()
        val here = at?.rect() ?: if (list === read && room != null) rect.let { r -> val y = if (dy < 0) room.bottom else room.top; Rect(r?.left ?: room.left, y, r?.right ?: room.right, y) } else rect ?: return
        // (a row's one stop — the pages' names: right over or under everything in line with the row)
        val l = all().filter { it.first !== at }.map { (s, r) -> s to if (dy != 0 && s.wide) r.copy(left = minOf(r.left, here.left), right = maxOf(r.right, here.right)) else r }
        // (up and down: what's in the same list first, and the list to its end; then what's under it)
        if (dy != 0 && list != null && room != null) {
            nearest(here, col(here), l.filter { room.contains(it.second.center) }, dx, dy)?.let { return to(it, dx) }
            if (list.state.isScrollInProgress) return
            if (list.more(dy)) { if (scroll) { read = list; list.by(dy * 0.6f * room.height) { go(dx, dy, false) } }; return }
        }
        nearest(here, col(here), l, dx, dy)?.let { return to(it, dx) }
        if (dy != 0 && scroll) lists.firstOrNull { it.layer == open.lastOrNull()?.of && it !== list && it.more(dy) && it.rect() != null }?.let { x -> x.by(dy * 0.6f * x.rect()!!.height) {} }
    }
    private fun col(r: Rect) = if (col in r.left..r.right) col else r.center.x
    private fun to(s: Spot, dx: Int) {
        val c = rect?.let(::col); on(s)
        col = if (dx != 0 || c == null) rect!!.center.x else c
        s.show()
    }

    /** 1.6.5's choice: how far off it is that way, thrice how far to the side, and a little for its middle not being in line
     *  (`col`: where up and down go from). Left and right stay in the row. */
    fun <T> nearest(f: Rect, col: Float, l: List<Pair<T, Rect>>, dx: Int, dy: Int): T? = l.mapNotNull { (e, r) ->
        val h = dx != 0
        val side = if (h) maxOf(0f, r.top - f.bottom, f.top - r.bottom) else maxOf(0f, r.left - f.right, f.left - r.right)
        val that = if (h) (r.center.x - f.center.x) * dx else (r.center.y - f.center.y) * dy
        if (that <= 1f || side > 0f && (h || minOf(r.bottom, f.bottom) - maxOf(r.top, f.top) > minOf(r.height, f.height) / 2)) return@mapNotNull null // (beside it: not above or under it)
        val ahead = if (dx > 0) r.left - f.right else if (dx < 0) f.left - r.right else if (dy > 0) r.top - f.bottom else f.top - r.bottom
        e to maxOf(0f, ahead) + side * 3 + (if (h) abs(r.center.y - f.center.y) else abs(r.center.x - col)) / 4
    }.minByOrNull { it.second }?.first
}

// ---------- what it stops at ----------

/** The remote stops here: OK does `f`, held `held`. `first`: where it starts; `last`: only with nothing else there;
 *  `again`: OK held goes on pressing; `lit`: told while it's on it; `fill`: a row, filled then; `leave`: gone from it;
 *  `arrow`: an arrow it may keep for itself (across, down, how long held: true, kept); `wide`: up and down find it from all along its row;
 *  `near`: its press's word, told as the remote comes to it and once it's rested there a tenth of a second (Core.near). */
fun Modifier.spot(held: (() -> Unit)? = null, deep: Float = 0f, first: Boolean = false, last: Boolean = false, again: Boolean = false, lit: MutableState<Boolean>? = null, fill: Boolean = false, leave: (() -> Unit)? = null, wide: Boolean = false, arrow: ((Int, Int, Int) -> Boolean)? = null, near: String = "", f: () -> Unit) =
    if (Core.tv) then(SpotOf(held, deep, first, last, again, lit, fill, leave, wide, arrow, near, f)) else this
private data class SpotOf(val held: (() -> Unit)?, val deep: Float, val first: Boolean, val last: Boolean, val again: Boolean, val lit: MutableState<Boolean>?, val fill: Boolean, val leave: (() -> Unit)?, val wide: Boolean, val arrow: ((Int, Int, Int) -> Boolean)?, val near: String, val f: () -> Unit) : ModifierNodeElement<Spot>() {
    override fun create() = Spot(deep).also(::update)
    override fun update(node: Spot) { node.held = held; node.deep = deep; node.first = first; node.last = last; node.again = again; node.lit = lit; node.fill = fill; node.leave = leave; node.wide = wide; node.arrow = arrow; node.near = near; node.f = f }
    override fun InspectorInfo.inspectableProperties() {}
}
class Spot(deep: Float) : Press(deep), LayoutAwareModifierNode, GlobalPositionAwareModifierNode {
    var held: (() -> Unit)? = null
    var first = false
    var last = false
    var again = false
    var lit: MutableState<Boolean>? = null
    var fill = false
    var leave: (() -> Unit)? = null
    var wide = false
    var near = ""
    var arrow: ((Int, Int, Int) -> Boolean)? = null
    var f: () -> Unit = {}
    var layer: String? = null; private set
    private var placed = false
    private var here = false
    private var ring: Ring? = null

    override fun onAttach() { layer = currentValueOf(LocalLayer) }
    override fun onDetach() = gone()
    override fun onReset() = gone() // (a list's row out of sight, kept to be used again: it still says where it was)
    private fun gone() { Tv.drop(this); if (here) on(false); placed = false }
    override fun onPlaced(coordinates: LayoutCoordinates) { if (!placed) { placed = true; if (layer != null) { Tv.add(this); Tv.soon() } } }
    override fun onGloballyPositioned(coordinates: LayoutCoordinates) = Tv.saw(this, coordinates)
    fun rect() = if (placed && isAttached) requireLayoutCoordinates().boundsInRoot().takeIf { it.width >= 1f && it.height >= 1f } else null
    fun cut() = requireLayoutCoordinates().let { it.boundsInRoot().height < it.size.height - 1 } // (part of it out of sight)
    fun hold() = held ?: currentValueOf(LocalHold)

    fun on(v: Boolean) {
        here = v; lit?.value = v
        if (v && near.isNotEmpty() && isAttached) coroutineScope.launch { delay(100); if (here) Core.near(near) }
        if (v && !fill) traverseAncestors(Ring) { ring = it as Ring; false }
        ring?.on = v
        if (!v) ring = null
        if (isAttached) invalidateDraw()
    }
    /** All of it in sight, its ring too. */
    fun show() { coroutineScope.launch { val m = with(requireDensity()) { 6.dp.toPx() }; bringIntoView { requireLayoutCoordinates().size.let { Rect(-m, -m, it.width + m, it.height + m) } } } }
    override fun ContentDrawScope.draw() { if (here && fill) fill(currentValueOf(LocalPal).base); pressed() }
}

/** A row the remote's on, as each theme has it (1.6.5's `.row:focus-visible`). */
private fun DrawScope.fill(pal: Pal) {
    fun line(c: Color, w: Dp) = w.toPx().let { drawRect(c, Offset(it / 2, it / 2), Size(size.width - it, size.height - it), style = Stroke(it)) }
    fun bar(w: Dp) = drawRect(pal.a, size = Size(w.toPx(), size.height))
    when (skin) {
        "" -> drawRect(pal.a)
        "Stickman" -> drawRect(Color(0xfffff27a))
        "Spider" -> { drawRect(pal.a); line(Color.Black, 3.dp) }
        "Blocks" -> { drawRect(Color.White.copy(alpha = 0.18f)); line(Color.White, 2.dp) }
        "Tactical" -> { drawRect(Brush.horizontalGradient(0f to pal.a(0.22f), 0.7f to pal.a(0f))); bar(4.dp) }
        "Ops" -> { drawRect(pal.a(0.13f)); bar(3.dp) }
        else -> drawRect(Brush.horizontalGradient(0f to pal.a, 0.55f to pal.a, 1f to pal.a(0f)))
    }
}
/** A row, its words in the colours it has while the remote's on it. */
@Composable
fun Lit(row: @Composable (MutableState<Boolean>?) -> Unit) {
    if (!Core.tv) return row(null)
    val on = remember { mutableStateOf(false) }
    val pal = LocalPal.current
    CompositionLocalProvider(LocalPal provides if (on.value) pal.lit() else pal) { row(on) }
}

/** The line round a thing the remote's on, 3 dp off it, following its shape (`r`: its corners; `y`, `x`: in from its box). */
fun Modifier.ring(r: Dp = 99.dp, y: Dp = 0.dp, x: Dp = 0.dp) = if (Core.tv) then(RingOf(r, y, x)) else this
private data class RingOf(val r: Dp, val y: Dp, val x: Dp) : ModifierNodeElement<Ring>() {
    override fun create() = Ring(r, y, x)
    override fun update(node: Ring) { node.r = r; node.y = y; node.x = x }
    override fun InspectorInfo.inspectableProperties() {}
}
private class Ring(var r: Dp, var y: Dp, var x: Dp) : Modifier.Node(), DrawModifierNode, TraversableNode, CompositionLocalConsumerModifierNode {
    companion object { }
    override val traverseKey get() = Ring
    var on = false; set(v) { field = v; if (isAttached) invalidateDraw() }
    override fun onDetach() { on = false }
    override fun ContentDrawScope.draw() {
        drawContent()
        if (!on) return
        val g = 4.dp.toPx(); val o = Offset(x.toPx() - g, y.toPx() - g); val s = Size(size.width - 2 * o.x, size.height - 2 * o.y)
        drawRoundRect(currentValueOf(LocalPal).a, o, s, CornerRadius(minOf(r.toPx() + g, s.minDimension / 2)), Stroke(2.dp.toPx()))
    }
}

/** A list the arrows scroll on to its end, its words too. */
fun Modifier.scrolls(state: ScrollableState) = if (Core.tv) then(ListsOf(state)) else this
private data class ListsOf(val state: ScrollableState) : ModifierNodeElement<Lists>() {
    override fun create() = Lists(state)
    override fun update(node: Lists) { node.state = state }
    override fun InspectorInfo.inspectableProperties() {}
}
class Lists(var state: ScrollableState) : Modifier.Node(), CompositionLocalConsumerModifierNode {
    var layer: String? = null; private set
    override fun onAttach() { layer = currentValueOf(LocalLayer); if (layer != null) Tv.add(this) }
    override fun onDetach() = Tv.drop(this)
    fun rect() = if (isAttached) requireLayoutCoordinates().boundsInRoot().takeIf { !it.isEmpty } else null
    fun more(dy: Int) = if (dy > 0) state.canScrollForward else state.canScrollBackward
    fun by(px: Float, then: () -> Unit) { coroutineScope.launch { state.animateScrollBy(px); then() } }
}

// ---------- text boxes ----------

/** A text box: the remote on it brings no keyboard; OK does, the TV's own, and it's put away as the box is left. */
class Typing {
    val box = FocusRequester()
    var may by mutableStateOf(!Core.tv)
    var on by mutableStateOf(false) // (typed in now)
    fun start() { may = true; runCatching { box.requestFocus() } }
    companion object { var on = false }
}
/** The box itself. */
fun Modifier.types(t: Typing) = focusProperties { canFocus = t.may }.focusRequester(t.box).onFocusChanged { if (t.on != it.isFocused) { t.on = it.isFocused; Typing.on = t.on; if (!t.on) t.may = !Core.tv } }
/** What's round it, for the remote. */
@Composable
fun Modifier.typed(t: Typing, first: Boolean = false, last: Boolean = false, lit: MutableState<Boolean>? = null): Modifier {
    if (!Core.tv) return this
    val keys = LocalFocusManager.current
    val board = LocalSoftwareKeyboardController.current
    return spot(first = first, last = last, lit = lit, leave = { if (t.on) keys.clearFocus() }) { t.start(); board?.show() }
}
