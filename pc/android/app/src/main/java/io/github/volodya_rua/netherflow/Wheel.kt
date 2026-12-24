// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.view.HapticFeedbackConstants
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2

// Wheel mode (Settings › Car › Wheel mode › Start; Rust's over.rs says its lists): a small screen above — lists to turn
// through, and Now playing — and a round wheel below. A finger going round it moves the light a row a step, with a light
// tick; turned quicker, several rows a step. Its middle picks; its four marks: back a level (out, from the top), previous,
// next, play or pause — previous or next held seeks. On Now playing, turning is the volume. The phone's Back: up a level,
// then out. Nothing is drawn again while nothing changes: the song's line moves a pixel at a time, only while it plays.

private const val NOW = -1 // (a level that is Now playing, not one of the lists)
private const val STEP = (2 * PI / 24).toFloat() // (one step of the wheel: a 24th of a turn)
private val WROW = 48.dp
private val QUICK = spring<Float>(1f, 1500f) // (the panels' own quick spring: Shell.kt's steps in and back)

private class Level(val menu: Int, val depth: Int) { var at by mutableIntStateOf(0) }

@Composable
fun Wheel() {
    val p = Ui.sheet?.takeIf { it.key == "wheel" }
    var last by remember { mutableStateOf<Page?>(null) }
    if (p != null) last = p
    val open = remember { Sprung(0f) }
    LaunchedEffect(p != null) { if (p != null) open.open(1f) else { open.close(0f); last = null } }
    val page = last ?: return
    val pal = LocalPal.current
    val view = LocalView.current
    val levels = remember { mutableStateListOf(Level(0, 0)) }
    var vol by remember { mutableLongStateOf(0L) } // (when the wheel last moved the volume: its line shows a moment)
    fun menu(l: Level) = page.blocks.getOrNull(l.menu)
    fun back() { if (levels.size > 1) levels.removeAt(levels.lastIndex) else Core.press("back") }
    fun turn(by: Int) {
        val l = levels.last()
        if (l.menu == NOW) {
            Ui.louder((Ui.loud + by * 0.04f).coerceIn(0f, maxOf(1f, Ui.loud)))
            vol = System.currentTimeMillis()
        } else {
            val n = menu(l)?.items?.size ?: 0
            val to = (l.at + by).coerceIn(0, maxOf(0, n - 1))
            if (to == l.at) return
            l.at = to
        }
        view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
    }
    fun pick() {
        val l = levels.last()
        if (l.menu == NOW) return Core.press("toggle")
        val m = menu(l) ?: return
        val it = m.items.getOrNull(l.at) ?: return
        val deeper = l.depth + 1
        when {
            it.n == "now" -> levels.add(Level(NOW, deeper))
            it.n.isNotEmpty() -> it.n.toIntOrNull()?.let { n -> levels.add(Level(n, deeper)) }
            it.go.isNotEmpty() -> { Core.press(it.go); levels.add(Level(NOW, deeper)) }
            m.go.isNotEmpty() -> { Core.press("${m.go}:${l.at}"); levels.add(Level(NOW, deeper)) }
        }
    }
    BackHandler(p != null) { back() }
    val win = LocalWindowInfo.current.containerSize
    val wide = win.width > win.height
    // (over everything, on the mood's own ground: nothing under it takes a finger)
    Box(Modifier.fillMaxSize().zIndex(2.5f).graphicsLayer { val k = open.x.coerceIn(0f, 1f); alpha = k; scaleX = 0.97f + 0.03f * k; scaleY = scaleX }
        .drawBehind { drawRect(pal.bg) }.pointerInput(Unit) { detectTapGestures {} }) {
        val screen = @Composable { m: Modifier ->
            Box(m.slab(pal, glass = false)) {
                AnimatedContent(levels.last(), Modifier.fillMaxSize(), {
                    // (a step in comes from the right, a step back from the left)
                    val d = if (targetState.depth < initialState.depth) -1 else 1
                    (fadeIn(tween(120, 20)) + slideInHorizontally(spring(1f, 1500f)) { d * it / 7 }) togetherWith (fadeOut(tween(70)) + slideOutHorizontally(spring(1f, 1500f)) { -d * it / 12 })
                }, label = "wheel") { l ->
                    if (l.menu == NOW) Playing(vol) else menu(l)?.let { Lines(it, l) }
                }
            }
        }
        val dial = @Composable { across: Dp, m: Modifier -> Dial(across, m, { turn(it) }, { pick() }, { mark ->
            when (mark) { 0 -> back(); 1 -> Core.press("next"); 2 -> Core.press("toggle"); else -> Core.press("prev") }
        }) }
        val pad = Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.systemBars.union(WindowInsets.displayCutout)).padding(18.dp)
        BoxWithConstraints(pad) {
            val (mw, mh) = maxWidth to maxHeight
            if (wide) Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                screen(Modifier.weight(1f).fillMaxHeight())
                val across = minOf(mh, mw * 0.42f)
                Box(Modifier.width(across + 36.dp), contentAlignment = Alignment.Center) { dial(across, Modifier) }
            } else Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
                screen(Modifier.fillMaxWidth().weight(1f))
                val across = minOf(mw - 24.dp, mh * 0.5f)
                Spacer(Modifier.height(minOf(28.dp, (mh - across) * 0.06f)))
                dial(across, Modifier)
                Spacer(Modifier.height(10.dp))
            }
        }
    }
}

// A list on the small screen: its name over it, the light on the row the wheel is at, sliding there; the list follows it.
@Composable
private fun Lines(m: Block, l: Level) {
    val pal = LocalPal.current
    val row = with(LocalDensity.current) { WROW.toPx() }
    val list = rememberLazyListState(maxOf(0, l.at - 2))
    val y = remember { Animatable(l.at * row) }
    fun scrolled() = list.firstVisibleItemIndex * row + list.firstVisibleItemScrollOffset
    LaunchedEffect(l) {
        snapshotFlow { l.at }.collect { at ->
            launch { y.animateTo(at * row, QUICK) }
            val h = list.layoutInfo.viewportSize.height.toFloat(); val now = scrolled()
            val want = when { at * row < now -> at * row; (at + 1) * row > now + h -> (at + 1) * row - h; else -> now }
            if (want != now) launch { list.animateScrollBy(want - now, QUICK) }
        }
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(start = 18.dp, end = 16.dp, top = 12.dp, bottom = 9.dp), verticalAlignment = Alignment.CenterVertically) {
            Caps(m.t, Modifier.weight(1f), 10.sp, bold = true) { pal.ink(0.6f) }
            Icon(if (Ui.now?.playing == true) "PLAY" else "PAUSE", 12.dp) { if (Ui.now == null) pal.ink(0f) else pal.a }
        }
        Hair(Modifier.padding(horizontal = 12.dp))
        if (m.items.isEmpty()) return@Column Txt("Nothing here yet.", mono(12.sp), Modifier.padding(18.dp)) { pal.ink(0.55f) }
        LazyColumn(Modifier.fillMaxSize().clipToBounds().padding(horizontal = 8.dp).drawBehind {
            val at = y.value - scrolled()
            drawRoundRect(pal.a(0.13f), Offset(0f, at), Size(size.width, row), CornerRadius(if (skin.isEmpty()) 9.dp.toPx() else 0f))
            drawRect(pal.a, Offset(0f, at + row * 0.24f), Size(2.dp.toPx(), row * 0.52f))
        }, list, userScrollEnabled = false) {
            itemsIndexed(m.items) { i, it ->
                val lit = { l.at == i }
                Row(Modifier.fillMaxWidth().height(WROW).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        val s = if (it.n == "now") Ui.now?.t.orEmpty() else it.s
                        Txt(it.t, mono(13.sp, true)) { pal.ink(if (lit()) 1f else 0.66f) }
                        if (s.isNotEmpty()) Txt(s, mono(10.sp)) { pal.ink(if (lit()) 0.62f else 0.4f) }
                    }
                    if (it.x.isNotEmpty()) Txt(it.x, mono(11.sp), Modifier.padding(start = 10.dp)) { pal.ink(if (lit()) 0.7f else 0.4f) }
                }
            }
        }
    }
}

// Now playing: the cover, the song and who made it, where it is and how long it is, and its line; the volume's a moment
// after the wheel moves it.
@Composable
private fun Playing(vol: Long) {
    val pal = LocalPal.current
    val n = Ui.now ?: return Box(Modifier.fillMaxSize(), Alignment.Center) { Txt("Nothing playing.", mono(12.sp)) { pal.ink(0.55f) } }
    var t by remember { mutableFloatStateOf(Ui.place()) }
    val wpx = LocalWindowInfo.current.containerSize.width.toFloat()
    // (a pixel of the line at a time, only while it plays: no picture drawn again for nothing)
    LaunchedEffect(n.id, n.playing, n.wait, n.dur) {
        t = Ui.place()
        val every = if (n.dur > 0) (n.dur / wpx * 1000).toLong().coerceIn(16, 1000) else 1000
        while (n.playing && !n.wait) { delay(every); t = Ui.place() }
    }
    var showVol by remember { mutableStateOf(false) }
    LaunchedEffect(vol) { if (vol > 0) { showVol = true; delay(1400); showVol = false } }
    val secs by remember { derivedStateOf { t.toInt() } }
    BoxWithConstraints(Modifier.fillMaxSize().padding(18.dp)) {
        val art = minOf(maxWidth * 0.42f, maxHeight * 0.56f, 190.dp)
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.fillMaxWidth().weight(1f), verticalAlignment = Alignment.CenterVertically) {
                Cover(n.art, art, Modifier.size(art).graphicsLayer { clip = true; shape = corner(8.dp) })
                Column(Modifier.weight(1f).padding(start = 16.dp)) {
                    Caps("Now playing", size = 9.sp) { pal.a }
                    Txt(named(n.t), name(22.sp), Modifier.padding(top = 6.dp), lines = 3)
                    Txt(n.a, mono(11.sp), Modifier.padding(top = 6.dp), lines = 2) { pal.ink(0.6f) }
                }
            }
            Row(Modifier.fillMaxWidth().padding(top = 14.dp, bottom = 8.dp)) {
                if (showVol) Txt("Volume ${(Ui.loud * 100).toInt()} %", mono(11.sp)) { pal.ink(0.7f) }
                else Txt(if (n.dur > 0) "${clock(secs)} | ${clock(n.dur.toInt())}" else clock(secs), mono(11.sp)) { pal.ink(0.7f) }
                Spacer(Modifier.weight(1f))
                if (!showVol && n.dur > 0) Txt("-${clock(maxOf(0, n.dur.toInt() - secs))}", mono(11.sp)) { pal.ink(0.45f) }
            }
            Spacer(Modifier.fillMaxWidth().height(3.dp).drawBehind {
                val k = if (showVol) Ui.loud.coerceIn(0f, 1f) else if (n.dur > 0) (t / n.dur).coerceIn(0f, 1f) else 0f
                drawRect(pal.ink(0.14f))
                drawRect(pal.a, size = Size(size.width * k, size.height))
            })
        }
    }
}

// The wheel: a ring a finger goes round, its middle, four marks. `turn` a step (several when it goes quickly), `pick` its
// middle, `mark` one of its marks pressed (0 top, 1 right, 2 bottom, 3 left); previous or next held: seeks, till let go.
@Composable
private fun Dial(across: Dp, modifier: Modifier, turn: (Int) -> Unit, pick: () -> Unit, mark: (Int) -> Unit) {
    val pal = LocalPal.current
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    val finger = remember { mutableFloatStateOf(0f) } // (where on the ring the finger is: its angle)
    val lit = remember { Animatable(0f) }
    var mid by remember { mutableStateOf(false) }
    var held by remember { mutableIntStateOf(-1) }
    val press = { view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY) }
    Spacer(modifier.size(across).drawBehind {
        val c = center; val r0 = size.minDimension / 2 - 1.dp.toPx(); val ri = r0 * 0.36f; val line = 1.dp.toPx()
        drawCircle(pal.ink(0.045f), r0, c)
        drawCircle(pal.ink(0.16f), r0, c, style = Stroke(line))
        if (lit.value > 0f) {
            val r = r0 - 6.dp.toPx(); val deg = Math.toDegrees(finger.floatValue.toDouble()).toFloat()
            drawArc(pal.a(lit.value), deg - 16f, 32f, false, Offset(c.x - r, c.y - r), Size(2 * r, 2 * r), style = Stroke(3.dp.toPx(), cap = StrokeCap.Round))
        }
        val rm = (r0 + ri) / 2; val s = 22.dp.toPx()
        fun ink(i: Int) = if (held == i) pal.a else pal.ink(0.72f)
        icon("BACK", Offset(c.x, c.y - rm), s, ink(0))
        icon("NEXT", Offset(c.x + rm, c.y), s * 0.9f, ink(1))
        icon(if (Ui.now?.playing == true) "PAUSE" else "PLAY", Offset(c.x, c.y + rm), s * 0.9f, ink(2))
        icon("PREV", Offset(c.x - rm, c.y), s * 0.9f, ink(3))
        drawCircle(if (mid) pal.a(0.22f) else pal.bg, ri, c)
        drawCircle(pal.ink(0.16f), ri, c, style = Stroke(line))
    }.pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            val c = Offset(size.width / 2f, size.height / 2f); val r0 = minOf(size.width, size.height) / 2f
            val d0 = down.position - c
            if (d0.getDistance() > r0 * 1.08f) return@awaitEachGesture
            down.consume()
            if (d0.getDistance() < r0 * 0.36f) {
                mid = true
                val up = waitForUpOrCancellation()
                mid = false
                if (up != null) { press(); pick() }
                return@awaitEachGesture
            }
            var a = atan2(d0.y, d0.x)
            val at = when ((((a + PI / 4 + 2 * PI) % (2 * PI)) / (PI / 2)).toInt()) { 0 -> 1; 1 -> 2; 2 -> 3; else -> 0 }
            held = at; finger.floatValue = a
            scope.launch { lit.animateTo(1f, tween(90)) }
            var acc = 0f; var turned = false; var seeking = false; var lifted = false; var stepAt = 0L
            // (previous or next held: seeks, further the longer it's held)
            val hold = if (at == 1 || at == 3) scope.launch {
                delay(450); seeking = true; press()
                var k = 0
                while (true) { Core.press("skip:${(if (at == 1) 1 else -1) * (if (k < 8) 3 else if (k < 20) 6 else 12)}"); k++; delay(220) }
            } else null
            while (true) {
                val e = awaitPointerEvent()
                val ch = e.changes.firstOrNull { it.id == down.id } ?: break
                if (!ch.pressed) { lifted = true; break }
                val b = atan2(ch.position.y - c.y, ch.position.x - c.x)
                var da = b - a
                if (da > PI) da -= (2 * PI).toFloat() else if (da < -PI) da += (2 * PI).toFloat()
                a = b; acc += da; finger.floatValue = b
                if (!turned && !seeking && abs(acc) > STEP * 0.7f) { turned = true; hold?.cancel(); held = -1 }
                // (a step a 24th of a turn; quicker steps go further)
                while (turned && abs(acc) >= STEP) {
                    val dir = if (acc > 0) 1 else -1
                    acc -= dir * STEP
                    val gap = ch.uptimeMillis - stepAt; stepAt = ch.uptimeMillis
                    turn(dir * if (gap < 28) 4 else if (gap < 50) 2 else 1)
                }
                ch.consume()
            }
            hold?.cancel(); held = -1
            scope.launch { lit.animateTo(0f, tween(260)) }
            if (lifted && !turned && !seeking) { press(); mark(at) }
        }
    })
}
