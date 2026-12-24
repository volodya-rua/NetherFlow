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
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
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
    private var bm: Bitmap? = null
    /** The blurred picture, the whole screen's, once Rust has made one (the same picture, its pixels new, till its size
     *  changes). Read only as a panel's frost is drawn: what's composed asks `has`. */
    var img: ImageBitmap? = null
        private set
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

    /** Something frosted on screen (`on`), or gone: Rust makes the picture only while there's one. */
    fun want(on: Boolean) {
        val was = wants > 0
        wants += if (on) 1 else -1
        if (was != wants > 0) Core.nativeSend("frost", if (wants > 0) "1" else "0")
    }

    // (on Rust's thread: copied here at once, as Rust's own is written again; put in the picture on the main thread)
    fun took(b: ByteBuffer, w: Int, h: Int, t: Color): Boolean {
        if (busy) return false
        val n = w * h * 4
        if (b.capacity() < n) return false
        val s = spare?.takeIf { it.capacity() >= n } ?: ByteBuffer.allocateDirect(n).also { spare = it }
        s.clear(); b.limit(n); s.put(b); s.flip()
        busy = true
        Core.main.post {
            val p = bm?.takeIf { it.width == w && it.height == h } ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { bm = it; img = it.asImageBitmap() }
            p.copyPixelsFromBuffer(s)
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

/** Something frosted on screen while this is composed and `on`. */
@Composable
fun FrostWant(on: Boolean) { DisposableEffect(on) { if (on) Frost.want(true); onDispose { if (on) Frost.want(false) } } }

/** Real frost behind what follows (a panel's box, the controls' plate), under its tint: `k` how much of it shows (0: none
 *  drawn), `cut` its outline in the box (null: the box's own, as it's clipped). Nothing till Rust's first picture. */
fun Modifier.frost(k: () -> Float = { 1f }, cut: (DrawScope.() -> Path)? = null): Modifier = this then FrostEl(k, cut)

private class FrostEl(val k: () -> Float, val cut: (DrawScope.() -> Path)?) : ModifierNodeElement<FrostNode>() {
    override fun create() = FrostNode(k, cut)
    override fun update(node: FrostNode) { node.k = k; node.cut = cut }
    override fun equals(other: Any?) = other is FrostEl && other.k === k && other.cut === cut
    override fun hashCode() = k.hashCode() * 31 + cut.hashCode()
}

internal class FrostNode(var k: () -> Float, var cut: (DrawScope.() -> Path)?) : Modifier.Node(), DrawModifierNode, LayoutAwareModifierNode, GlobalPositionAwareModifierNode {
    private var layer: GraphicsLayer? = null
    private var at: LayoutCoordinates? = null
    private var was = Rect.Zero // (where on the screen it was last made for)
    private var made: List<Any?>? = null // (all that record was made of: redo)

    override fun onAttach() { made = null; layer = requireGraphicsContext().createGraphicsLayer(); Frost.add(this) }
    override fun onDetach() { Frost.remove(this); layer?.let { requireGraphicsContext().releaseGraphicsLayer(it) }; layer = null; at = null }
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
        val of = listOf(Frost.pic, r, z, screen, tone, cut, skin, requireDensity().density, requireLayoutDirection())
        if (of == made) return
        made = of
        l.record(requireDensity(), requireLayoutDirection(), z) {
            val all: DrawScope.() -> Unit = {
                scale(z.width / r.width, z.height / r.height, Offset.Zero) {
                    translate(-r.left, -r.top) {
                        drawImage(img, IntOffset.Zero, IntSize(img.width, img.height), IntOffset.Zero, screen, filterQuality = FilterQuality.Low)
                        if (tone.alpha > 0f) drawRect(tone, size = screen.toSize())
                    }
                }
            }
            val p = cut?.invoke(this)
            if (p != null) clipPath(p) { all() } else all()
        }
    }

    override fun ContentDrawScope.draw() {
        val v = k()
        val l = layer
        if (v > 0f && l != null && Frost.has) {
            redo()
            l.alpha = v.coerceAtMost(1f)
            drawLayer(l)
        }
        drawContent()
    }
}
