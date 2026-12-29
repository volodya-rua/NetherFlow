// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.graphics.Bitmap
import android.view.View
import android.view.ViewTreeObserver
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.GlobalPositionAwareModifierNode
import androidx.compose.ui.node.LayoutAwareModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.requireDensity
import androidx.compose.ui.node.requireGraphicsContext
import androidx.compose.ui.node.requireLayoutDirection
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.toSize
import java.nio.ByteBuffer

// Real frost (Settings › Controls › Frosted background, Frosted panels): what Rust draws behind the screens — the
// background, the lyrics and their looks, the music video, Extreme lyrics — blurred by Rust as the computer's panels have
// it (gfx.rs: frost_screen; the page's tone in it then, none drawn over it here), while something
// frosted is on screen, and handed over here. Each frosted panel draws it at its own place on the screen, in a layer of its
// own (what's on the panel kept as another, so a new picture draws none of its words or shapes again): made again as a new one comes and as the panel moves, so it stays glued to it as it slides, and nothing else in the
// panel is drawn again for it.
object Frost {
    private var wants = 0
    private var pages = 0 // (… a page's sheet: Glass.kt)
    private val near = Pic()
    private val deep = Pic()
    /** The blurred picture, the whole screen's, once Rust has made one (the same picture, its pixels new, till its size
     *  changes) — Glass: the light at its panels' sides. Read only as a panel's frost is drawn: what's composed asks `has`. */
    val img get() = near.img
    /** … and their body's: Glass alone has it. */
    val soft get() = deep.img
    /** Rust's first picture has come (once a run: the panels' plain look till then). */
    var has by mutableStateOf(false)
        private set
    var tone = Color.Transparent // (the page's colour over the backdrop, as much as Rust tones it: phone.wgsl)
        private set
    private val sites = ArrayList<FrostNode>()
    @Volatile private var busy = false
    private var spare: ByteBuffer? = null
    var pic = 0; private set // (which picture this is: a panel's frost is recorded anew only for another one)
    private var seen: View? = null // (the screen watched for panels that moved: watch)
    private val asked get() = if (wants > 0) "1" else if (pages > 0) "2" else "0"

    /** Something frosted on screen (`on`), or gone — a page's sheet (`page`), the soft one alone behind it: Rust makes its
     *  pictures only while there's one. */
    fun want(on: Boolean, page: Boolean = false) {
        val was = asked
        if (page) pages += if (on) 1 else -1 else wants += if (on) 1 else -1
        if (was != asked) Core.nativeSend("frost", asked)
    }

    // (on Rust's thread: copied here at once, as Rust's own is written again; put in the pictures on the main thread)
    fun took(b: ByteBuffer, w: Int, h: Int, w2: Int, h2: Int, t: Color): Boolean {
        if (busy) return false
        val n = (w * h + w2 * h2) * 4
        if (b.capacity() < n) return false
        val s = spare?.takeIf { it.capacity() >= n } ?: ByteBuffer.allocateDirect(n).also { spare = it }
        s.clear(); b.limit(n); s.put(b); s.flip()
        busy = true
        Core.main.post {
            if (w > 0) near.put(s, w, h)
            if (w2 > 0) deep.put(s, w2, h2) else deep.img = null
            if (w == 0) near.img = deep.img // (a panel opens over the page before a clear one has come: what's there now, not where it was)
            tone = t
            has = true
            busy = false
            pic++
            for (x in sites) x.redo()
            Core.act?.window?.decorView?.invalidate()
        }
        return true
    }

    internal fun add(n: FrostNode) { sites += n; watch() }
    internal fun remove(n: FrostNode) { sites -= n }

    // (before each picture of the screen: a panel some layer above it has moved has its frost made again where it is now)
    private fun watch() {
        val v = Core.act?.window?.decorView ?: return
        if (v === seen) return
        seen = v
        v.viewTreeObserver.addOnPreDrawListener(ViewTreeObserver.OnPreDrawListener { for (x in sites) if (x.moved()) x.redo(); true })
    }
}

// (one of them: its pixels new in the same bitmap till its size changes; Glass: in two by turns, the one before drawn still
// while the next comes)
private class Pic {
    var img: ImageBitmap? = null
    private var bm: Bitmap? = null
    private var last: Bitmap? = null
    fun put(s: ByteBuffer, w: Int, h: Int) {
        if (glassy > 0) { val b = last; last = bm; bm = b } else last = null
        val p = bm?.takeIf { it.width == w && it.height == h } ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { bm = it }
        p.copyPixelsFromBuffer(s)
        if (img?.asAndroidBitmap() !== p) img = p.asImageBitmap()
    }
}

/** Something frosted on screen while this is composed and `on` (a page's sheet: `page`). */
@Composable
fun FrostWant(on: Boolean, page: Boolean = false) { DisposableEffect(on) { if (on) Frost.want(true, page); onDispose { if (on) Frost.want(false, page) } } }

/** Real frost behind what follows (a panel's box, the controls' plate), under its tint: `k` how much of it shows (0: none
 *  drawn), `cut` its outline in the box (null: the box's own, as it's clipped), `lens`: a sheet of glass there instead
 *  (Glass.kt), `boxes`: the plate's own boxes, that outline theirs (Boxes.kt). Nothing till Rust's first picture. */
fun Modifier.frost(k: () -> Float = { 1f }, lens: Lens? = null, boxes: Boxes? = null, cut: (DrawScope.() -> Path)? = null): Modifier = this then FrostEl(k, cut, lens, boxes)

private class FrostEl(val k: () -> Float, val cut: (DrawScope.() -> Path)?, val lens: Lens?, val boxes: Boxes?) : ModifierNodeElement<FrostNode>() {
    override fun create() = FrostNode(k, cut, lens, boxes)
    override fun update(node: FrostNode) { node.k = k; node.cut = cut; node.lens = lens; if (node.boxes !== boxes) { node.tell(false); node.boxes = boxes; node.tell(true) } }
    override fun equals(other: Any?) = other is FrostEl && other.k === k && other.cut === cut && other.lens === lens && other.boxes === boxes
    override fun hashCode() = (k.hashCode() * 31 + cut.hashCode()) * 31 + lens.hashCode()
}

internal class FrostNode(var k: () -> Float, var cut: (DrawScope.() -> Path)?, var lens: Lens?, var boxes: Boxes?) : Modifier.Node(), DrawModifierNode, LayoutAwareModifierNode, GlobalPositionAwareModifierNode {
    private var layer: GraphicsLayer? = null
    private var at: LayoutCoordinates? = null
    private var was = Rect.Zero // (where on the screen it was last made for)
    private var made: List<Any?>? = null // (all that record was made of: redo)

    private val again = { redo() }
    /** The boxes' own moves come here at once (Boxes.told), or no more. */
    fun tell(on: Boolean) { val b = boxes ?: return; if (on) b.told = again else if (b.told === again) b.told = null }

    override fun onAttach() { made = null; layer = requireGraphicsContext().createGraphicsLayer(); Frost.add(this); tell(true) }
    override fun onDetach() { tell(false); Frost.remove(this); layer?.let { requireGraphicsContext().releaseGraphicsLayer(it) }; layer = null; at = null }
    override fun onPlaced(coordinates: LayoutCoordinates) { at = coordinates }
    // (moved by a layout alone — done after the screen's look before each picture —: made again in time for this one)
    override fun onGloballyPositioned(coordinates: LayoutCoordinates) { if (moved()) redo() }

    // (where it is on the screen now, through every layer that moves or sizes it)
    private fun place(): Rect? {
        val c = at?.takeIf { it.isAttached } ?: return null
        return Rect(c.localToRoot(Offset.Zero), c.localToRoot(Offset(c.size.width.toFloat(), c.size.height.toFloat())))
    }
    fun moved() = layer != null && place().let { it != null && it != was }

    // the screen's blurred picture, stretched over the screen, seen through this box where it is, the page's tone over it
    fun redo() {
        val l = layer ?: return
        val c = at?.takeIf { it.isAttached } ?: return
        val img = Frost.img ?: return
        val r = place() ?: return
        val z = c.size
        if (z.width <= 0 || z.height <= 0 || r.width <= 0f || r.height <= 0f) return
        was = r
        val screen = c.findRootCoordinates().size
        val tone = Frost.tone
        // (nothing it's made of has changed — the picture, the place, the size, the tone, the outline —: the record stands)
        val of = listOf(Frost.pic, r, z, screen, tone, cut, boxes?.at, skin, requireDensity().density, requireLayoutDirection(), lens?.let { listOf(it, glassy, it.pal.bg, it.pal.a, it.r(requireDensity(), z.height.toFloat())) })
        if (of == made) return
        made = of
        val m = if (boxes != null) (24 * requireDensity().density).toInt() else 0
        l.topLeft = IntOffset(-m, -m)
        l.record(requireDensity(), requireLayoutDirection(), IntSize(z.width + 2 * m, z.height + 2 * m)) { inset(m.toFloat()) {
            val all: DrawScope.(ImageBitmap, ColorFilter?) -> Unit = { i, f ->
                scale(z.width / r.width, z.height / r.height, Offset.Zero) {
                    translate(-r.left, -r.top) {
                        drawImage(i, IntOffset.Zero, IntSize(i.width, i.height), IntOffset.Zero, screen, colorFilter = f, filterQuality = FilterQuality.Low)
                        if (tone.alpha > 0f) drawRect(tone, size = screen.toSize())
                    }
                }
            }
            val p = cut?.invoke(this)
            val g = lens
            if (g != null) sheet(g, img, screen, r, all) else if (p != null) clipPath(p) { all(img, null) } else all(img, null)
        } }
    }

    override fun ContentDrawScope.draw() {
        val v = k() * (1f - (lens?.give?.invoke(was) ?: 0f))
        boxes?.at // (drawn again as they change)
        val l = layer
        if (v > 0f && l != null && Frost.has) {
            redo()
            l.alpha = v.coerceAtMost(1f)
            drawLayer(l)
        }
        drawContent()
    }
}
