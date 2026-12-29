// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Build
import android.util.LruCache
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import org.json.JSONObject
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingDeque
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

// The covers: got by Rust (kept ones, files' own, the internet), decoded on threads of their own, the ones asked for
// last first — those flung past are never made —, and held as the graphics card's own pictures.
object Images {
    private val held = object : LruCache<String, ImageBitmap>((Runtime.getRuntime().maxMemory() / 6).toInt().coerceIn(12 shl 20, 96 shl 20)) {
        override fun sizeOf(k: String, v: ImageBitmap) = v.width * v.height * 4
    }
    private val none = LruCache<String, Long>(400) // (those with no picture, and when that was found)
    private val work = object : LinkedBlockingDeque<Runnable>() {
        override fun offer(r: Runnable) = super.offerFirst(r)
    }
    private val pool = ThreadPoolExecutor(3, 3, 5, TimeUnit.SECONDS, work) { r -> Thread({ android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND + 1); r.run() }, "covers") }.apply { allowCoreThreadTimeOut(true) }

    class Want(val key: String, val art: String, val px: Int, val out: MutableState<ImageBitmap?>) : Runnable {
        @Volatile var on = true
        override fun run() {
            if (!on) return
            val b = held[key] ?: make(art, px)?.also { held.put(key, it) }
            if (b == null) none.put(key, System.currentTimeMillis())
            if (on && b != null) Core.main.post { out.value = b }
        }
    }

    // (as the files come: phone.rs's cover_urls — 300 px across for the first two, 600, 1000)
    fun size(px: Int) = when { px <= 160 -> 160; px <= 240 -> 240; px <= 480 -> 480; else -> 1000 }
    fun have(art: String, px: Int): ImageBitmap? = held["$px $art"]
    fun ask(art: String, px: Int, out: MutableState<ImageBitmap?>): Want? {
        val key = "$px $art"
        if (art.isBlank() || none[key]?.let { System.currentTimeMillis() - it < 60_000 } == true) return null
        return Want(key, art, px, out).also { pool.execute(it) }
    }
    fun drop(w: Want?) { if (w != null) { w.on = false; pool.remove(w) } }
    // (those that didn't come asked for once more: the terms agreed to — none's asked of the internet before. Told by way of
    // Ui: what the screens read is made before Rust starts, never here — this may be made first on Rust's thread, by `warm`,
    // while a screen is being composed, and that screen could read nothing made since it began: the app stopped)
    fun again() = Core.main.post { none.evictAll(); Ui.covers++ }

    // (a finger down, or a page gliding — Motion.kt says so at each of its pictures —: warming waits, the pictures keep their time)
    @Volatile var touched = false
    @Volatile var moved = 0L

    // (the library's first screens, once their pictures are kept on the device — said by Rust at the start: warm.rs —
    // made ready one at a time on a thread of its own, at the covers' own priority (a lower one can hold back the frames
    // waiting on what it holds), a frame apart: the cards' quarters, then the rows; half the room at most)
    private val warmer = Executors.newSingleThreadExecutor { r -> Thread({ android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND + 1); r.run() }, "covers-warm") }
    fun warm(data: String) = warmer.execute {
        val d = (Core.act?.resources?.displayMetrics?.density ?: return@execute) * Ui.look.size
        val j = try { JSONObject(data) } catch (e: Exception) { return@execute }
        val all = ArrayList<Pair<String, Int>>()
        val faces = j.optJSONArray("faces")
        for (i in 0 until (faces?.length() ?: 0)) faces!!.getJSONArray(i).let { f -> if (f.length() >= 4) for (k in 0 until 4) all += f.getString(k) to size((85 * d).roundToInt()) }
        val rows = j.optJSONArray("rows")
        for (i in 0 until (rows?.length() ?: 0)) all += rows!!.getString(i) to size((48 * d).roundToInt())
        for ((art, px) in all) {
            while (touched || android.os.SystemClock.uptimeMillis() - moved < 100) Thread.sleep(32)
            if (held.size() > held.maxSize() / 2) break
            val key = "$px $art"
            if (held[key] == null) make(art, -px)?.let { held.put(key, it); Thread.sleep(16) }
        }
    }

    /** A cover's lower half as one colour, from its small copy (on a thread that may wait); none: 0. */
    fun foot(art: String): Int = try {
        Core.nativeCover(art, 160)?.let { b ->
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(b, 0, b.size, o)
            o.inJustDecodeBounds = false; o.inSampleSize = (minOf(o.outWidth, o.outHeight) / 12).coerceAtLeast(1)
            BitmapFactory.decodeByteArray(b, 0, b.size, o)?.let { m ->
                val y = m.height / 2; val px = IntArray(m.width * (m.height - y)); m.getPixels(px, 0, m.width, 0, y, m.width, m.height - y)
                android.graphics.Color.rgb(px.sumOf { android.graphics.Color.red(it) } / px.size, px.sumOf { android.graphics.Color.green(it) } / px.size, px.sumOf { android.graphics.Color.blue(it) } / px.size)
            }
        } ?: 0
    } catch (e: Throwable) {
        0
    }

    // (`px` less than none: only one kept on the device, never asked of the internet)
    private fun make(art: String, px: Int): ImageBitmap? = try {
        Core.nativeCover(art, px)?.let { b ->
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(b, 0, b.size, o)
            var n = 1
            while (minOf(o.outWidth, o.outHeight) / (n * 2) >= kotlin.math.abs(px)) n *= 2
            o.inJustDecodeBounds = false
            o.inSampleSize = n
            // (the graphics card's own: put there now, on this thread, never as it's first drawn)
            if (Build.VERSION.SDK_INT >= 28) o.inPreferredConfig = Bitmap.Config.HARDWARE
            BitmapFactory.decodeByteArray(b, 0, b.size, o)?.asImageBitmap()
        }
    } catch (e: Throwable) {
        null
    }
}

/** A cover, filling its place (`wide`: how wide that is, where it's less than `across`); none (yet): the quiet fill, and `icon` on it. */
@Composable
fun Cover(art: String, across: Dp, modifier: Modifier = Modifier, icon: String = "NOTE", wide: Dp = across) {
    val pal = LocalPal.current
    val px = Images.size(with(LocalDensity.current) { wide.roundToPx() })
    val pic = remember(art, px) { mutableStateOf(Images.have(art, px)) }
    val seen = remember(art, px) { Animatable(if (pic.value != null) 1f else 0f) }
    if (pic.value == null) DisposableEffect(art, px, Ui.covers) {
        val w = Images.ask(art, px, pic)
        onDispose { Images.drop(w) }
    }
    if (pic.value != null && seen.value < 1f) LaunchedEffect(art, px) { seen.animateTo(1f, tween(220)) }
    Box(modifier.drawBehind {
        val b = pic.value
        if (b == null || seen.value < 1f) drawRect(pal.ink(0.08f))
        if (b != null) {
            // (its middle, as much as fills the place)
            val s = minOf(b.width / size.width, b.height / size.height)
            val w = (size.width * s).toInt().coerceAtMost(b.width); val h = (size.height * s).toInt().coerceAtMost(b.height)
            drawImage(b, IntOffset((b.width - w) / 2, (b.height - h) / 2), IntSize(w, h), IntOffset.Zero, IntSize(size.width.toInt(), size.height.toInt()), alpha = seen.value, filterQuality = FilterQuality.Medium)
        }
    }, Alignment.Center) {
        if (pic.value == null && icon.isNotEmpty()) Icon(icon, across * 0.34f) { pal.ink(0.4f) }
    }
}

/** A list's picture: four of its songs' covers, its one, or its icon. */
@Composable
fun Face(art: String, arts: List<String>, icon: String, across: Dp, round: Boolean = false, modifier: Modifier = Modifier, wide: Dp = across) {
    val shape = if (round) CircleShape else RoundedCornerShape(if (across > 100.dp) 6.dp else 4.dp)
    val m = modifier.clip(shape)
    when {
        art.isNotEmpty() -> Cover(art, across, m, icon.ifEmpty { "NOTE" }, wide)
        arts.size >= 4 -> Column(m) {
            for (r in 0..1) Row(Modifier.weight(1f)) { for (c in 0..1) Cover(arts[r * 2 + c], across / 2, Modifier.weight(1f).fillMaxSize(), "", wide / 2) }
        }
        arts.isNotEmpty() -> Cover(arts[0], across, m, icon.ifEmpty { "NOTE" }, wide)
        else -> Cover("", across, m, icon.ifEmpty { "NOTE" })
    }
}
