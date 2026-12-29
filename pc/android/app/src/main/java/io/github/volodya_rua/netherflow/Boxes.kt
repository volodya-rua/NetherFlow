// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathOperation
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.pow

// The boxes behind the head's icons and the song's controls (Shell.kt: plate) once each part has its own place (Lay.kt), as
// the computer's (place.rs, place_grounds): one round the parts that stand near one another, as large as they are. Under a
// finger a part takes its side of the box along; a longer name, a larger button, one taken away: the box comes after on a
// spring. Two that come near run into one another as drops do and stand as one; pulled apart, the same way back.

/** One of them as it's drawn: a round box (`c`: its corners) — or several on their way to one: their outline, each of them,
 *  and how much they're one already. */
class Drop(val r: Rect, val c: Float, val path: Path? = null, val of: List<Rect> = emptyList(), val one: Float = 1f)

fun rounded(r: Rect, c: Float) = Path().apply { addRoundRect(RoundRect(r, CornerRadius(c))) }

private fun Rect.with(o: Rect) = Rect(minOf(left, o.left), minOf(top, o.top), maxOf(right, o.right), maxOf(bottom, o.bottom))
// (how far apart two are across and down; below 0: that deep in one another)
private fun across(a: Rect, b: Rect) = maxOf(a.left, b.left) - minOf(a.right, b.right)
private fun down(a: Rect, b: Rect) = maxOf(a.top, b.top) - minOf(a.bottom, b.bottom)
private fun gap(a: Rect, b: Rect) = maxOf(across(a, b), down(a, b))
private val Rect.sides get() = floatArrayOf(left, top, right, bottom)

class Boxes {
    // (a part and the box it's to stand in; what's still between that and the one it's in, each of its four sides: how far, how fast)
    private class Live(var part: Rect, var to: Rect) {
        val x = FloatArray(4); val v = FloatArray(4)
        fun now() = Rect(to.left + x[0], to.top + x[1], to.right + x[2], to.bottom + x[3])
        /** Its part at `p`, the box it's to stand in `t`: a side comes after on its spring — but while it's edited (`held`) one
         *  that only goes where the part itself went goes with it. */
        fun turn(p: Rect, t: Rect, held: Boolean) {
            val a = part.sides; val b = p.sides; val c = to.sides; val e = t.sides
            for (i in 0..3) { val by = b[i] - a[i]; if (!(held && by != 0f && (e[i] - c[i]) / by in 0f..1.01f)) x[i] += c[i] - e[i] }
            part = p; to = t
        }
        val still get() = x.all { it == 0f } && v.all { it == 0f }
    }
    private val live = LinkedHashMap<String, Live>()
    private var sets = emptyList<Set<String>>() // (which stood in one)
    private var rows: Boolean? = null // (the lines as the app has them: one box, the plate's whole)
    private var last: Pair<Map<String, Rect>, Density>? = null
    /** The plate's whole box: none, no plate. */
    var bar = Rect.Zero
        set(v) {
            if (v == field) return
            val wide = v.width != field.width; field = v
            if (wide && rows == false) { live.clear(); sets = emptyList() } // (another window: the parts, placed anew in this same pass, have theirs at once)
            else last?.let { (p, d) -> aim(p, d) }
        }
    /** What draws them, told at once: the parts moved while they're placed, it would be a picture late. */
    var told: (() -> Unit)? = null
    /** One more for each change of theirs: what draws them reads it. (Counted aside: read where the parts are placed, they'd be
     *  placed again at each.) */
    var at by mutableIntStateOf(0)
        private set
    private var go by mutableIntStateOf(0)
    private var n = 0

    /** The parts as they're seen now, in the plate's own places. */
    fun aim(parts: Map<String, Rect>, d: Density) {
        last = parts to d
        if (bar.isEmpty) return
        val more = with(d) { maxOf(36.dp.toPx(), 0.12f * bar.width) }; val less = with(d) { 24.dp.toPx() }; val near = with(d) { NEAR.toPx() }
        fun were(a: String, b: String) = sets.any { a in it && b in it }
        fun close(a: String, b: String): Boolean {
            val p = parts.getValue(a); val q = parts.getValue(b)
            val x = across(p, q).coerceAtLeast(0f) / more; val y = down(p, q).coerceAtLeast(0f) / less
            return x * x + y * y <= (if (were(a, b)) 1.8f else 1f)
        }
        // (those near one another in one; so are two whose boxes would touch. Once in one, they part a little later than they met)
        val all = ArrayList<Pair<Set<String>, Rect>>()
        for ((id, r) in parts) {
            var set = setOf(id); var box = air(id, r, d)
            while (true) {
                val o = all.firstOrNull { (s, b) -> s.any { a -> set.any { c -> close(a, c) } } || gap(b, box) < (if (s.any { a -> set.any { c -> were(a, c) } }) 1.5f * near else near) } ?: break
                all.remove(o); set = set + o.first; box = box.with(o.second)
            }
            all += set to box
        }
        val first = live.isEmpty()
        live.keys.retainAll(parts.keys)
        for ((set, box) in all) {
            val to = Rect(box.left.coerceAtLeast(minOf(bar.left, box.right - 1f)), box.top, box.right.coerceAtMost(maxOf(bar.right, box.left + 1f)), box.bottom)
            for (id in set) {
                val p = parts.getValue(id)
                // (one that comes to others: from its own on to theirs; all of them, as the editor opens: the lines' one box lets go of them)
                val l = live.getOrPut(id) { Live(p, if (!first) air(id, p, d) else if (rows == true && Lay.edit) bar else to) }
                l.turn(p, to, Lay.edit)
                if (!Ui.look.motion) { l.x.fill(0f); l.v.fill(0f) }
            }
        }
        sets = all.map { it.first }; rows = false
        changed()
        Snapshot.withoutReadObservation { told?.invoke() }
    }
    /** The lines as the app has them (again). */
    fun back() { last = null; if (rows != true) { val own = rows == false; rows = true; if (own) changed() } }
    private fun changed() { at = ++n; if (rows == true || live.values.any { !it.still }) go = n }

    /** On its way, a picture at a time, for as long as something is. */
    suspend fun run() = snapshotFlow { go }.collect {
        var was = 0L
        while (live.values.any { !it.still } || rows == true && live.isNotEmpty()) withFrameNanos { t -> if (was != 0L) step(((t - was) / 1e9f).coerceAtMost(0.034f)); was = t }
    }
    private fun step(dt: Float) {
        for (l in live.values) {
            if (rows == true) l.turn(l.part, bar, false)
            for (i in 0..3) {
                val w = if ((i < 2) == (l.x[i] > 0f)) 24f else 18f // (opening a little quicker than closing; critically damped: no bounce)
                val a = l.v[i] + w * l.x[i]; val e = exp(-w * dt)
                l.x[i] = (l.x[i] + a * dt) * e; l.v[i] = (l.v[i] - w * a * dt) * e
                if (abs(l.x[i]) < 0.4f && abs(l.v[i]) < 9f || !Ui.look.motion) { l.x[i] = 0f; l.v[i] = 0f }
            }
        }
        if (rows == true && live.values.all { it.still }) live.clear()
        at = ++n
    }

    // ---------- as they're drawn ----------
    private var made = -1; private var by = 0f; private var face = ""; private var drops = emptyList<Drop>()
    /** The boxes now (none: every part of the room taken away); null: the plate's own whole one. */
    fun drops(d: Density): List<Drop>? {
        val now = at
        if (live.isEmpty()) return if (rows == false) emptyList() else null
        if (made == now && by == d.density && face == skin) return drops
        val left = ArrayList<Rect>()
        for (l in live.values) { val r = l.now(); if (r.width > 1f && r.height > 1f && left.none { abs(it.left - r.left) + abs(it.top - r.top) + abs(it.right - r.right) + abs(it.bottom - r.bottom) < 2f }) left += r }
        val near = with(d) { NEAR.toPx() }
        val out = ArrayList<Drop>()
        while (left.isNotEmpty()) {
            val g = arrayListOf(left.removeAt(left.lastIndex)); var i = 0
            while (i < g.size) { val a = g[i++]; val (t, f) = left.partition { gap(a, it) < near }; g += t; left.clear(); left += f }
            out += if (g.size == 1) Drop(g[0], corner(g[0], d)) else melted(g, near, d)
        }
        made = now; by = d.density; face = skin; drops = out
        return out
    }
    /** How much of a part, from its left, its box is there for already: a longer name comes with it, never past its side. */
    fun open(id: String, d: Density): Float {
        at
        val l = live[id] ?: return Float.MAX_VALUE
        return if (!Ui.look.plate || l.x[2] > -1f) Float.MAX_VALUE else l.to.right + l.x[2] - l.part.left - with(d) { out(id).first.toPx() }
    }

    private fun melted(g: List<Rect>, near: Float, d: Density): Drop {
        val p = rounded(g[0], corner(g[0], d)); var ok = true
        fun add(q: Path) { ok = ok && p.op(p, q, PathOperation.Union) }
        for (i in 1 until g.size) add(rounded(g[i], corner(g[i], d)))
        for (i in g.indices) for (j in 0 until i) neck(g[j], g[i], near, d)?.let(::add)
        val deep = g.minOf { a -> g.maxOf { b -> if (a === b) -near else -gap(a, b) } }
        val k = (deep / (1.4f * near)).coerceIn(0f, 1f)
        val out = if (ok) p else Path().apply { for (r in g) addRoundRect(RoundRect(r, CornerRadius(corner(r, d)))) } // (one over the other, all wound the same way: filled)
        return Drop(g.reduce { a, b -> a.with(b) }, 0f, out, g, k * k * (3f - 2f * k))
    }

    // (what runs between two beside one another, or one over the other: thick where they touch, a thread as they part)
    private fun neck(a: Rect, b: Rect, near: Float, d: Density): Path? {
        val x = across(a, b); val y = down(a, b); val g = maxOf(x, y); val c = minOf(corner(a, d), corner(b, d))
        if (g >= near || g <= -c || minOf(x, y) >= 0f) return null
        val side = x > y
        val (u, v) = if (if (side) a.left < b.left else a.top < b.top) a to b else b to a
        val from = (if (side) u.right else u.bottom) - c; val to = (if (side) v.left else v.top) + c; val mid = (from + to) / 2
        val s0 = if (side) maxOf(a.top, b.top) else maxOf(a.left, b.left); val s1 = if (side) minOf(a.bottom, b.bottom) else minOf(a.right, b.right)
        val sag = (s1 - s0) / 2 * ((g + c) / (near + c)).coerceIn(0f, 1f).pow(1.5f) * 4 / 3
        return Path().apply {
            if (side) { moveTo(from, s0); cubicTo(mid, s0 + sag, mid, s0 + sag, to, s0); lineTo(to, s1); cubicTo(mid, s1 - sag, mid, s1 - sag, from, s1) }
            else { moveTo(s0, from); cubicTo(s0 + sag, mid, s0 + sag, mid, s0, to); lineTo(s1, to); cubicTo(s1 - sag, mid, s1 - sag, mid, s1, from) }
            close()
        }
    }

    companion object {
        private val NEAR = 12.dp // (two nearer than this stand in one)
        /** A plate's corners: the theme's own — square in Blocks and Tactical, small in Ops. */
        fun corner(r: Rect, d: Density) = with(d) { when (skin) { "Blocks", "Tactical" -> 0f; "Ops" -> 4.dp.toPx(); else -> minOf(26.dp.toPx(), r.height / 2, r.width / 2) } }
        // (round a part so much more: a button has room of its own, words and the cover little)
        private fun out(id: String): Pair<Dp, Dp> = when (id) { "COVER", "NAME" -> 12.dp to 8.dp; "TIME" -> 14.dp to 9.dp; "PLAY" -> 8.dp to 4.dp; "SYNC" -> 4.dp to 1.dp; else -> 6.dp to 2.dp }
        private fun air(id: String, r: Rect, d: Density): Rect = with(d) { val (x, y) = out(id); Rect(r.left - x.toPx(), r.top - y.toPx(), r.right + x.toPx(), r.bottom + y.toPx()) }
        /** Where a part `w` wide may begin in a room `room` wide, its plate `x` in from the sides: its box, held inside the plate,
         *  has it whole, clear of its sides (`least`: a button only just, as the lines have their last ones). */
        fun span(id: String, w: Float, k: Float, x: Float, room: Float, d: Density, least: Boolean): ClosedFloatingPointRange<Float> {
            val s = seen(id, Rect(0f, 0f, w, w), k, d); val o = out(id).first
            val air = with(d) { (if (o > 8.dp) 12.dp else if (least) 2.dp else o).toPx() }
            val a = x + air - s.left; val b = room - x - air - s.right
            return if (a <= b) a..b else ((a + b) / 2).let { it..it }
        }
        /** A part's box, `r`, as large as what's seen of it (`k`: its size): the cover without the room beside it, play without the
         *  one its words went round in. */
        fun seen(id: String, r: Rect, k: Float, d: Density): Rect = with(d) {
            when {
                id == "COVER" -> Rect(r.left, r.top, r.right - 12.dp.toPx() * k, r.bottom)
                id == "PLAY" && Ui.look.c["playwords"] == "Off" -> r.deflate((if (coreK > 1f) 2.5.dp else 13.dp).toPx() * k)
                else -> r
            }
        }
    }
}
