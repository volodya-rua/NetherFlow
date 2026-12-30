// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.isSpecified
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.text.drawText
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.sqrt

/** A phone on its side: little height, so what's under each other elsewhere is side by side. */
@Composable
fun low(): Boolean { val s = LocalWindowInfo.current.containerSize; return s.width > s.height && s.height < 480 * LocalDensity.current.density }
/** … and Settings › Player › Horizontal layout is Classic: 1.6.5's, its controls along the foot (Side by side, a TV and the
 *  layout being edited have their own). */
@Composable
fun classic(): Boolean { val s = LocalWindowInfo.current.containerSize; return s.width > s.height && Ui.look.old && !Ui.look.side && !Core.tv && !Lay.edit }
private val clockAt = mutableFloatStateOf(0f) // (its head: where the theme's clock ends)
private val HEAD_H = 66.dp // (the head's first line: a panel opens under it, over its icons)
private val RISE = 120.dp // (what a finger pulls the song's page up by)

/** How far the song's page is up: 0, home's words or a page over it; 1, the song. A finger moves it, or it glides. */
class Lift(private val scope: CoroutineScope) {
    private val s = Sprung(0f)
    private var job: Job? = null
    var tall = 300f
    var goal by mutableFloatStateOf(0f)
    val k get() = s.x.coerceIn(0f, 1f)
    fun to(v: Float, speed: Float = 0f) { goal = v; job?.cancel(); job = scope.launch { s.to(v, 0.42f, 1f, speed) } }
    fun by(dy: Float) { job?.cancel(); s.put((s.x - dy / tall).coerceIn(0f, 1f)) }
    fun let(speed: Float) = to(if (speed < -500) 1f else if (speed > 500) 0f else if (s.x > 0.5f) 1f else 0f, (-speed / tall).coerceIn(-9f, 9f))
}

fun home(key: String) = key.isEmpty() || Ui.pages[key]?.kind == "home"

@Composable
fun Shell() {
    val scope = rememberCoroutineScope()
    val up = remember { Lift(scope) }
    val turn = remember { Turn() }
    val den = LocalDensity.current
    val h = LocalWindowInfo.current.containerSize.height.toFloat()
    SideEffect { up.tall = with(den) { RISE.toPx() }; turn.tall = h }
    var asked by remember { mutableIntStateOf(Ui.asked) }
    // (Wheel mode open: the song's page stays down under it — nothing of the stage drawn under its own ground: Wheel.kt)
    val wheel = Ui.sheet?.key == "wheel"
    LaunchedEffect(Ui.asked) { if (Ui.asked != asked) { asked = Ui.asked; if (!wheel) up.to(1f) } }
    // (what a link opened is seen, not the song's page that was up over the same page)
    var low by remember { mutableIntStateOf(Ui.low) }
    var under by remember { mutableStateOf<String?>(null) } // (the song's page was up over this one as a screen opened: back up as it's left)
    LaunchedEffect(Ui.low) { if (Ui.low != low) { low = Ui.low; under = null; up.to(0f) } }
    LaunchedEffect(wheel) { if (wheel) up.to(0f) }
    val on = Ui.now != null
    LaunchedEffect(on) { if (!on) up.to(0f) }
    // (Settings and the Equalizer are screens of their own, not panels: the page that's open till they're left. What opens
    // small over them — a row's menu, the name box — leaves them there)
    val sheet = Ui.sheet
    var kept by remember { mutableStateOf<Page?>(null) }
    val screen = when { sheet == null -> null; sheet.key in SCREENS -> sheet; sheet.full || sheet.key == "wheel" -> null; else -> kept }
    val screens = remember { mutableStateMapOf<String, Page>() }
    val at = screen?.let { "screen:" + if (it.key == "customize") "settings" else it.key }
    SideEffect { kept = screen; if (screen != null) screens[at!!] = screen }
    // (a page opened from the song's — Go to artist, a mood from its panel —: that goes down to show it)
    turn.to(at ?: Ui.page)
    LaunchedEffect(turn.key) {
        if (turn.moving) {
            if (at != null && up.goal > 0.5f) under = Ui.page
            if (up.goal > 0f) up.to(0f)
            if (at == null) { if (under == Ui.page && turn.was.startsWith("screen:")) up.to(1f); under = null }
            clock(0.8f) { turn.t = it }; turn.was = ""
        }
    }
    // (a theme's clock or dash in the head: where, while the head's there)
    val room = LocalWindowInfo.current.containerSize
    val top = if (Core.tv) edges.getTop(den) / Ui.ppp + 26 else WindowInsets.statusBars.union(WindowInsets.displayCutout).getTop(den) / Ui.ppp + (if (classic() || room.width > room.height && (Ui.look.side && !Lay.edit || room.height < 480 * Ui.ppp * Ui.front(room.width, room.height))) 26 else 38) * Ui.front(room.width, room.height)
    val right = if (Core.tv) room.width / Ui.ppp / 2 + 75 else if (classic()) clockAt.floatValue / Ui.ppp else room.width / Ui.ppp - WindowInsets.displayCutout.getRight(den, androidx.compose.ui.unit.LayoutDirection.Ltr) / Ui.ppp - 18 * Ui.front(room.width, room.height)
    val head by remember { derivedStateOf { Ui.look.skin in HUDS && Ui.sheet?.key != "wheel" && (home(turn.key) || up.k > 0.5f) } }
    LaunchedEffect(head, top, right) { Core.nativeSend("hud", if (head) "$right $top" else "0 0") }
    // (the backdrop under home's words and the library's toned down, a page's own ground plain, as 1.6.5's: Rust draws it so,
    // and lifts it for the song)
    // (Glass: a page is a sheet of it over the backdrop as it is under home — Ground)
    val dim = if (wheel) 1f else if (home(turn.key) || glassy > 0) 0.25f else if (turn.key == "Some(Library)") 0.42f else 1f
    LaunchedEffect(dim) { Core.nativeSend("dim", "$dim") }
    // (a TV: what's on top, and so what its remote works — Tv.kt)
    if (Core.tv) LaunchedEffect(Unit) {
        snapshotFlow {
            val s = Ui.sheet?.takeUnless { it.key in SCREENS }; val k = turn.key
            if (s != null) "sheet:${s.key}" else if (up.goal > 0.5f) "song" else if (home(k)) "home" else if (k.startsWith("screen:")) "screen:${screens[k]?.key}" else k
        }.collect { Tv.top(it) }
    }
    BackHandler {
        if (Tv.wake()) return@BackHandler // (its controls hidden: back, and nothing else)
        when {
            Ui.sheet?.must == true -> Core.act?.moveTaskToBack(true) // (a question that has to be answered)
            Ui.sheet != null -> Core.press("back")
            Lay.edit -> Lay.edit = false
            up.goal > 0f -> up.to(0f)
            !home(Ui.page) || Ui.pages[Ui.page]?.back == true -> Core.press("back")
            else -> Core.act?.moveTaskToBack(true)
        }
    }
    val all: @Composable () -> Unit = { Box(Modifier.fillMaxSize()) {
        // the app's one screen — its head, home's words or the song, the song's controls — and the other pages over it
        val front by remember { derivedStateOf { home(turn.key) || up.k > 0.5f } }
        Front(up, turn, Modifier.zIndex(if (front) 1f else 0f))
        Ground(up, glassy > 0 && !wheel && !home(turn.key))
        Pages(up, turn) { k -> if (k == at) screen else screens[k] }
        Sheets()
        if (!Core.tv) Quick()
        Wheel()
        Toasts(up, turn, Modifier.align(Alignment.BottomCenter).zIndex(3f))
    } }
    if (Core.tv) CompositionLocalProvider(LocalBringIntoViewSpec provides Near(0.2f)) { all() } else all()
}

// The Glass theme: a page is a thick frosted sheet of it the screen over (Glass.kt), there as it opens and gone as the
// song's page comes up.
@Composable
private fun Ground(up: Lift, on: Boolean) {
    val k = animateFloatAsState(if (on) 1f else 0f, tween(260), label = "ground")
    val there by remember { derivedStateOf { k.value > 0f && up.k < 1f } }
    if (!there) return
    FrostWant(true, page = true)
    val pal = LocalPal.current
    Spacer(Modifier.fillMaxSize().zIndex(0.4f).frost({ k.value * (1f - up.k * 1.7f).coerceAtLeast(0f) }, Lens(pal, whole = true)))
}

// Every page but home: what comes rises in row by row from the top (Blocks.kt, Rise), what goes moves on a little and
// fades under it; back, the way it came. They lift away as the song's page comes up.
@Composable
private fun Pages(up: Lift, turn: Turn, screen: (String) -> Page?) {
    val keep = rememberSaveableStateHolder()
    val low by remember { derivedStateOf { up.k < 0.999f } }
    // (`key` right in the loop: a page that goes is moved, as it is — inside the `if` it was made anew, at its top)
    for (k in listOf(turn.was, turn.key).distinct()) key(k) { if (!home(k)) {
        val p = if (k.startsWith("screen:")) screen(k) else Ui.pages[k]
        val here = k == turn.key
        Box(Modifier.fillMaxSize().zIndex(if (here) 0.6f else 0.5f).graphicsLayer {
            val x = up.k
            val g = if (here) 0f else settle(turn.t, ROW)
            alpha = (1f - x * 1.7f).coerceIn(0f, 1f) * (if (here) 1f else turn.seen * (1f - g * g))
            translationY = -x * 60.dp.toPx() + (if (turn.back) 18f else -18f) * density * g
            compositingStrategy = CompositingStrategy.ModulateAlpha
        }.then(if (here && low) Modifier.pointerInput(Unit) { detectTapGestures {} } else Modifier)) {
            if (low && p != null) keep.SaveableStateProvider(k) { CompositionLocalProvider(LocalHere provides remember { Here(turn, k) }) { if (k.startsWith("screen:")) ScreenView(p) else CompositionLocalProvider(LocalLayer provides k) { PageView(p) } } }
        }
    } }
}

/** The soft panel behind the icons and the controls (Settings › Controls › Frosted background: Rust says when), `x` in from the
 *  sides; `boxes`: one round each group of them, where the user has them (Boxes.kt). */
@Composable
fun Modifier.plate(x: Dp, boxes: Boxes? = null): Modifier {
    val pal = LocalPal.current
    val on = animateFloatAsState(if (Ui.look.plate) 1f else 0f, tween(250), label = "plate")
    // (as the PC's: what's behind really blurred — Frost.kt —, the page's colour deep at the top, the background coming through
    // towards the foot, a hairline lit from above; its corners the theme's own — square in Blocks and Tactical, small in Ops.
    // Till Rust's first blurred picture: the page's colour alone, deeper)
    val den = LocalDensity.current
    val all = { d: DrawScope -> boxes?.drops(d) ?: with(d) { val b = Rect(Offset(x.toPx(), 0f), Size(size.width - 2 * x.toPx(), size.height)); listOf(Drop(b, Boxes.corner(b, d))) } }
    val here = if (boxes == null) this else onSizeChanged { val i = with(den) { x.toPx() }; boxes.bar = Rect(i, 0f, it.width - i, it.height.toFloat()) }
    val real = Frost.has
    if (real && glassy > 0) {
        val at = remember { mutableStateOf(Rect.Zero) }
        return here.onGloballyPositioned { at.value = it.boundsInRoot() }.frost({ on.value }, Lens(pal, x, give = { under(it) }, boxes = boxes) { h -> minOf(26.dp.toPx(), h / 2) }, boxes)
            .graphicsLayer { alpha = 1f - under(at.value); compositingStrategy = CompositingStrategy.ModulateAlpha }
    }
    return here.frost({ on.value }, boxes = boxes) { Path().apply { for (p in all(this@frost)) if (p.path != null) addPath(p.path) else addRoundRect(RoundRect(p.r, CornerRadius(p.c))) } }.drawBehind {
        val k = on.value
        if (k > 0f) for (p in all(this)) {
            val at = p.r.topLeft; val s = p.r.size; val r = CornerRadius(p.c)
            val body = Brush.verticalGradient(if (real) listOf(pal.bg(0.75f * k), pal.bg(0.39f * k)) else listOf(pal.bg(0.92f * k), pal.bg(0.66f * k)), 0f, size.height) // (the whole plate's, whatever stands in it: no box changes as two join)
            val rim = Brush.verticalGradient(if (real) listOf(pal.ink(0.34f * k), pal.ink(0.12f * k)) else listOf(pal.ink(0.3f * k), pal.ink(0.1f * k)), 0f, size.height)
            if (p.path != null) { drawPath(p.path, body); drawPath(p.path, rim, style = Stroke(1.dp.toPx())) }
            else { drawRoundRect(body, at, s, r); drawRoundRect(rim, at, s, r, style = Stroke(1.dp.toPx())) }
        }
    }
}

/** The app's head, as 1.6.5's: its logo and name, the mood, and under them what opens over everything. `k`: how far the
 *  song's page is up — the way back to home comes in beside the logo with it. `old`: the mood in the middle, a little
 *  smaller all of it (classic()). */
@Composable
fun Top(k: () -> Float, flat: Boolean, old: Boolean, has: (String) -> Boolean, part: @Composable (String) -> Unit, back: () -> Unit) {
    val pal = LocalPal.current
    val l = Ui.look
    val one = low() && !(LocalWindowInfo.current.containerSize.height > 480 * LocalDensity.current.density)
    val there by remember { derivedStateOf { k() > 0.02f } }
    val den = LocalDensity.current
    val e = edges
    val wide = LocalWindowInfo.current.containerSize.width - e.getLeft(den, LayoutDirection.Ltr) - e.getRight(den, LayoutDirection.Ltr) // (a bar at its side: not the head's)
    val slim = one && !flat && wide < 700 * den.density // (New on a small phone: "FM" would be under the mood)
    val small = old || slim || one && !flat && l.skin in HUDS // (half the screen's width, and a clock in it)
    val own by remember { derivedStateOf { Lay.edit || Lay.at.isNotEmpty() } }
    val any = Lay.of("top").any(has) // (all of them taken away: no box with nothing in it)
    Column(Modifier.fillMaxWidth().padding(top = if (one || flat) 0.dp else 12.dp)) {
        Box(Modifier.fillMaxWidth().height(52.dp)) {
            if (there) Box(Modifier.align(Alignment.CenterStart).padding(start = 2.dp).graphicsLayer { alpha = k(); translationX = (k() - 1f) * 18.dp.toPx() }) { Tool("BACK", 20.dp, 44.dp, { pal.ink }, f = back) }
            Row(Modifier.fillMaxSize().padding(start = 16.dp, end = if (old) 4.dp else 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Row(Modifier.graphicsLayer { translationX = k() * 26.dp.toPx() }, verticalAlignment = Alignment.CenterVertically) {
                    Image(painterResource(R.drawable.logo), null, Modifier.height(if (small) 34.dp else 44.dp))
                    Txt(if (skin == "Tactical") l.app.uppercase() else l.app, name(if (skin.isEmpty()) (if (small) 22.sp else 28.sp) else if (small) 19.sp else 25.sp), Modifier.padding(start = if (small) 8.dp else 11.dp))
                    if (!slim) Caps("FM", Modifier.padding(start = 9.dp, top = 1.dp), 9.sp, true, ls = 0.15f) { pal.a }
                }
                if (old) {
                    Box(Modifier.weight(1f), Alignment.Center) { Mood(l) }
                    if (any) Arranged("top", Modifier.plate(0.dp), has = has, part = part)
                } else if (flat && !Core.tv && any) Arranged("top", Modifier.weight(1f).plate(18.dp).padding(horizontal = 30.dp), has = has, part = part) else Spacer(Modifier.weight(1f).widthIn(min = 6.dp))
                if (!Core.tv && !old) Mood(l)
            }
            // (a TV: the mood in the middle and the icons at the right, as 1.6.5's)
            if (Core.tv) {
                Box(Modifier.fillMaxSize(), Alignment.Center) { Mood(l) }
                val n = Lay.of("top").count(has)
                Arranged("top", Modifier.align(Alignment.CenterEnd).padding(end = 8.dp).width(48.dp * n).fillMaxHeight(), has = has, part = part)
            }
        }
        if (!flat && !Core.tv && (own || any)) Parts(true, Modifier.fillMaxWidth().height(46.dp), 8.dp, 0.dp, Modifier, has, part) { Arranged("top", Modifier.fillMaxSize().padding(horizontal = 16.dp), has = has, part = part) }
    }
}

// the mood, pressed for its panel
@Composable
private fun Mood(l: Look) {
    val pal = LocalPal.current
    // (Tactical's and Ops' clock, Redline's dash: Rust draws them there)
    if (l.skin in HUDS) Spacer(Modifier.size(150.dp, 44.dp).onGloballyPositioned { clockAt.floatValue = it.boundsInRoot().right }.ring(8.dp).tap { Ui.panel("moods") }) else Row(Modifier.ring(y = 4.dp).clip(RoundedCornerShape(22.dp)).tap(deep = 0.05f) { Ui.panel("moods") }.height(44.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Spacer(Modifier.size(14.dp).drawBehind { orb(listOf(pal.a, pal.b, pal.ink, pal.a, pal.a), center, size.width / 2) })
        Caps(l.name, Modifier.padding(start = 10.dp).widthIn(max = 104.dp), 11.sp, bold = true) { pal.a }
    }
}

@Composable
private fun PageView(p: Page) {
    val pal = LocalPal.current
    val list = rememberLazyListState()
    // (a finger moving the list: the keyboard out of its way)
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    val dragged by list.interactionSource.collectIsDraggedAsState()
    LaunchedEffect(dragged) { if (dragged) focus.clearFocus() }
    val foot = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + 24.dp
    val n = across()
    Column(Modifier.fillMaxSize().windowInsetsPadding((if (Core.tv) edges else WindowInsets.statusBars.union(WindowInsets.displayCutout)).only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)).imePadding()) {
        Rise {
            Box(Modifier.fillMaxWidth().height(if (Core.tv) 44.dp else 56.dp).padding(horizontal = 16.dp)) {
                Stub("Back", Modifier.align(Alignment.CenterStart), "ARROW", 11.5.sp) { Core.press("back") }
                Caps(p.blocks.firstOrNull()?.takeIf { it.k == "hero" && it.over.isNotEmpty() }?.over ?: p.t, Modifier.align(Alignment.CenterEnd).padding(start = 96.dp), 11.sp) { pal.ink(0.5f) }
            }
        }
        LazyColumn(Modifier.fillMaxSize().then(bitwise()).scrolls(list), list, PaddingValues(bottom = foot)) { blocks(p.blocks, n) }
    }
}
// Settings and the Equalizer as screens: what their panels held, on a page's own ground, the whole screen theirs.
@Composable
private fun ScreenView(p: Page) {
    if (magazine()) return Spread(p)
    Box(Modifier.fillMaxSize().windowInsetsPadding(edges.union(WindowInsets.ime)).padding(horizontal = 16.dp, vertical = 10.dp), Alignment.TopCenter) {
        Box(Modifier.widthIn(max = 560.dp).fillMaxSize()) {
            CompositionLocalProvider(LocalRoom provides PANEL) {
                // (Settings to Customize and back: a step, as in the panel)
                AnimatedContent(p, Modifier.fillMaxSize(), { step() }, contentKey = { it.key }, label = "screen") { CompositionLocalProvider(LocalLayer provides "screen:${it.key}") { SheetView(it, remember { Fit() }, true) } }
            }
        }
    }
}
// (a step in comes from the right, a step back from the left)
private fun AnimatedContentTransitionScope<Page>.step(): ContentTransform {
    val d = if (initialState.deep && !targetState.deep) -1 else 1
    return (fadeIn(tween(120, 20)) + slideInHorizontally(spring(1f, 1500f)) { d * it / 7 }) togetherWith (fadeOut(tween(70)) + slideOutHorizontally(spring(1f, 1500f)) { -d * it / 12 })
}
private val SCREENS get() = if (Core.tv) emptySet() else if (magazine()) PAGES else setOf("settings", "customize", "eq") // (a TV: beside the song, as 1.6.5's)

// A long list comes a part of the screen at a time, over the first few pictures of its page's or panel's coming in: all of
// it in one took that picture the time of several.
@Composable
fun bitwise(): Modifier {
    var k by remember { mutableFloatStateOf(0.3f) }
    LaunchedEffect(Unit) { while (k < 1f) { withFrameNanos {}; k = minOf(1f, k + 0.18f) } }
    return Modifier.layout { m, c ->
        val h = (c.maxHeight * k).roundToInt()
        val q = m.measure(c.copy(minHeight = 0, maxHeight = h))
        layout(q.width, if (k < 1f && q.height >= h) c.maxHeight else maxOf(c.minHeight, q.height)) { q.place(0, 0) }
    }
}

// ---------- what's open over a page ----------

// (pulled down: everything of it closed, not a step back)
private fun shut() = Core.press("shut")

// (Glass: how much a plate has gone, where it is, to an open panel lying over all of it — that one's glass alone is seen then)
private var under by mutableStateOf<(Rect) -> Float>({ 0f })

/** What an open panel hides of the screen (Player.kt's Disc). */
var over: () -> Rect = { Rect.Zero }
    private set

/** Pulled down past its own top, by its list or its head: it comes along — `y`, in parts of the screen, `tall` —, and lets go
 *  far enough down. `held`: not now. */
class Pull(private val y: Sprung, private val tall: Float, private val scope: CoroutineScope, private val held: () -> Boolean) : NestedScrollConnection {
    private var mine = true // (false: this touch has moved the list — back at its top it stops there, the panel stays)
    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
        if (available.y >= 0 || y.x <= 0f || held()) return Offset.Zero
        val by = maxOf(available.y, -y.x * tall)
        y.put((y.x + by / tall).coerceAtLeast(0f))
        return Offset(0f, by)
    }
    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
        if (consumed.y != 0f && y.x <= 0f) mine = false
        if (available.y <= 0 || !mine || source != NestedScrollSource.UserInput || held()) return Offset.Zero
        y.put((y.x + available.y / tall).coerceIn(0f, 1f))
        return Offset(0f, available.y)
    }
    override suspend fun onPreFling(available: Velocity): Velocity {
        mine = true
        if (y.x <= 0f || held()) return Velocity.Zero
        if (y.x > 0.16f || available.y > 900) shut() else scope.launch { y.close(0f) }
        return available
    }
}

// A panel is a drop at the finger that opened it, swelling to its place on the computer's spring as what's in it comes;
// closed, it goes back there. Pulled down, it goes on down.
@Composable
private fun Sheets() {
    val pal = LocalPal.current
    val s = Ui.sheet?.takeUnless { it.key == "wheel" || it.key in SCREENS || it.key == "sound" && magazine() } // (Wheel mode: a screen of its own — Wheel.kt; Settings and the Equalizer: pages — Pages; the sound menu: Spread.kt's Quick)
    var last by remember { mutableStateOf<Page?>(null) }
    if (s != null && last !== s) last = s
    val scope = rememberCoroutineScope()
    val open = remember { Sprung(0f) }
    val y = remember { Sprung(0f) } // (pulled down, by this much of the screen)
    var rest by remember { mutableStateOf(Rect.Zero) }
    var at by remember { mutableStateOf(Offset.Unspecified) }
    var base by remember { mutableStateOf<LayoutCoordinates?>(null, neverEqualPolicy()) }
    val keys = androidx.compose.ui.platform.LocalFocusManager.current
    LaunchedEffect(s != null) {
        if (s != null) { keys.clearFocus(); if (open.x <= 0f) at = Ui.finger; y.put(0f); open.open(1f) }
        else { if (y.x > 0.02f) { y.to(1f, 0.22f, 1f); open.put(0f) } else open.close(0f); last = null }
    }
    val p = last ?: return
    FrostWant(Ui.look.frosted && skin.isEmpty()) // (Settings › Frosted panels: Rust blurs what it draws while one shows — Frost.kt)
    val tall = LocalWindowInfo.current.containerSize.height.toFloat()
    val pull = remember(tall) { Pull(y, tall, scope) { Ui.sheet?.must != false } } // (going already, or one that stays till it is answered)
    val den = LocalDensity.current.density
    val still by remember { derivedStateOf { open.x == 1f } }
    // (the queue ends over the song's controls, however many songs it has, and scrolls)
    val bars = with(LocalDensity.current) { edges.getTop(this) + edges.getBottom(this) }
    val free = (tall - bars - Ui.foot) / den - HEAD_H.value - 8f
    val ends = if (p.key == "queue" && Ui.foot > 0 && free > 200f) free else tall / den * if (p.full) 1f else 0.82f
    // (a panel with pages of its own is as tall as the one in it — Leaves.kt —: drawn so, its room laid out once)
    val fit = remember { Fit() }
    val card = { val h = fit.h?.invoke(); if (h == null) rest else rest.copy(bottom = minOf(rest.bottom, rest.top + h)) }
    val seen = { ((open.x - 0.02f) / 0.3f).coerceIn(0f, 1f) * (1f - y.x).coerceIn(0f, 1f) }
    // (the drop now, on the screen: from a fifth of the panel's size, at the finger; round, till it's there)
    val drop = {
        val k = 1f - 0.8f * (1f - open.x); val r = card(); val o = if (at.isSpecified) at else r.center // (no finger yet: from its own middle)
        Rect(o.x + (r.left - o.x) * k, o.y + (r.top - o.y) * k, o.x + (r.right - o.x) * k, o.y + (r.bottom - o.y) * k)
    }
    val round = { r: Rect -> maxOf(19f * den * (r.width / rest.width.coerceAtLeast(1f)), (1f - open.x).coerceIn(0f, 1f).let { it * sqrt(it) } * minOf(r.width, r.height) / 2) }
    // (what the panel hides for good while it stands still: its card, in from the rounded corners — the app's own only,
    // which nothing shows through; Frosted panels and a theme's do)
    SideEffect {
        over = {
            val b = base
            if (open.x != 1f || y.x != 0f || Ui.look.frosted || skin.isNotEmpty() || b == null || !b.isAttached) Rect.Zero
            else card().translate(b.localToRoot(Offset.Zero)).deflate(19f * den)
        }
        // (a bar the open panel covers: gone while it does, back softly over its last few points as the panel's pulled away)
        under = { r ->
            val s = seen(); val b = base
            if (s <= 0f || b == null || !b.isAttached) 0f
            else { val c = card().translate(b.localToRoot(Offset.Zero)); s * (3f - maxOf(c.left - r.left, c.top - r.top, r.right - c.right, r.bottom - c.bottom) / (8f * den)).coerceIn(0f, 1f) }
        }
    }
    Box(Modifier.fillMaxSize().zIndex(2f)) {
        Spacer(Modifier.fillMaxSize().drawBehind { val a = (if (p.must) 0.8f else if (p.full || p.by || p.bar) 0f else 0.45f) * seen(); if (a > 0f) drawRect(Color.Black, alpha = a) }
            .then(if (s != null && !p.bar) Modifier.pointerInput(p.must) { detectTapGestures { if (!p.must) Core.press("back") } } else Modifier))
        Box(Modifier.fillMaxSize().graphicsLayer { translationY = tall * y.x }.onPlaced { base = it }) {
            if (!still || fit.h != null) Spacer(Modifier.graphicsLayer { alpha = if (rest.isEmpty) 0f else seen() }.layout { m, _ ->
                val r = drop(); val q = m.measure(Constraints.fixed(r.width.roundToInt().coerceAtLeast(0), r.height.roundToInt().coerceAtLeast(0)))
                layout(q.width, q.height) { q.place(r.left.roundToInt(), r.top.roundToInt()) }
            }.slab(pal, { round(drop()) }))
            Box(Modifier.fillMaxSize().windowInsetsPadding(edges.union(WindowInsets.ime)).padding(start = 16.dp, end = 16.dp, top = if (p.full && (Core.tv || tall / den > 560)) HEAD_H else 10.dp, bottom = if (p.bar) 134.dp else 12.dp), if (p.full) (if (Core.tv) Alignment.TopEnd else Alignment.TopCenter) else if (p.bar) Alignment.BottomCenter else Alignment.Center) {
                // (the computer's panel: a card near black, a thin line round it, clear of the screen's sides)
                Box((if (p.by) Modifier.beside({ at }) { base } else if (p.bar) Modifier.widthIn(max = 300.dp) else Modifier.widthIn(max = 560.dp).fillMaxWidth()).heightIn(max = ends.dp).onPlaced { rest = base?.localBoundingBoxOf(it, false) ?: Rect.Zero }.then(if (still && fit.h == null) Modifier.slab(pal) else if (still) Modifier.graphicsLayer { if (Ui.look.frosted && Frost.has) compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
                    // (cut as it's drawn, not as it's touched: a finger under a short page slides to the next one too)
                    clipPath(Path().apply { addRoundRect(RoundRect(Rect(0f, 0f, size.width, card().height), CornerRadius(if (skin.isEmpty()) 19.dp.toPx() else 0f))) }) { this@drawWithContent.drawContent() }
                } else Modifier.graphicsLayer {
                    // (drawn once, then only moved and faded: nothing in it is drawn again as it comes)
                    val c = ((open.x - 0.15f) / 0.6f).coerceIn(0f, 1f)
                    alpha = c * seen(); translationY = 12.dp.toPx() * (1f - c); compositingStrategy = CompositingStrategy.Offscreen
                    val r = drop(); val q = round(r); clip = true
                    shape = Part(r.translate(-rest.left, -rest.top - translationY), q)
                }).pointerInput(Unit) { detectTapGestures { if (it.y > card().height) Core.press("back") } }.then(if (Core.tv) Modifier else Modifier.nestedScroll(pull))) {
                    CompositionLocalProvider(LocalRoom provides if (p.by) MENU else PANEL) {
                        AnimatedContent(p, Modifier, { step() }, contentKey = { it.key }, label = "sheet") { CompositionLocalProvider(LocalLayer provides "sheet:${it.key}") { SheetView(it, fit) } }
                    }
                }
            }
        }
    }
}
private val PANEL = Room(20.dp, true)
private val MENU = Room(20.dp, true, true)

// A small menu by the finger that asked for it: over it, its right end a little past it; under it where there's no room.
private fun Modifier.beside(at: () -> Offset, base: () -> LayoutCoordinates?) = layout { m, c ->
    val q = m.measure(c.copy(minWidth = 0, minHeight = 0, maxWidth = minOf(c.maxWidth, 300.dp.roundToPx())))
    layout(c.maxWidth, c.maxHeight) {
        val f = at(); val b = base(); val here = coordinates
        val o = if (b != null && here != null) b.localPositionOf(here, Offset.Zero) else Offset.Zero
        if (f.isSpecified) {
            val x = f.x - o.x + 17.dp.toPx() - q.width; val y = f.y - o.y; val gap = 26.dp.toPx()
            q.place(x.roundToInt().coerceIn(0, maxOf(0, c.maxWidth - q.width)), (if (y - gap >= q.height) y - gap - q.height else if (y + gap + q.height <= c.maxHeight) y + gap else c.maxHeight - q.height.toFloat()).roundToInt().coerceAtLeast(0))
        } else q.place((c.maxWidth - q.width) / 2, c.maxHeight - q.height)
    }
}
// (a part of a layer: what of a panel the drop shows)
private class Part(val r: Rect, val q: Float) : Shape { override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) = Outline.Rounded(RoundRect(r, CornerRadius(q))) }

// What pages and panels are made of, drawn once where no eye sees it — behind the start's film, or while home stands
// still —, a piece at a time: the first of them opened then comes as smoothly as the tenth.
private val WARM = listOf(
    """{"k":"hero","t":"A","s":"b","over":"c","icon":"LIBRARY","btns":[{"t":"A","main":true},{"t":"b"}]}""",
    """{"k":"title","t":"A","x":"b"},{"k":"grid","items":[{"t":"A","s":"b","icon":"SEARCH"},{"t":"A","s":"b"}]}""",
    """{"k":"songs","items":[{"t":"A","s":"b","menu":"-"},{"t":"A","s":"b","liked":true}]},{"k":"rows","items":[{"t":"A","s":"b","icon":"MIC","go":true},{"t":"A","on":true}]}""",
    """{"k":"choice","t":"A","s":"b","cur":"A","opts":["A","b"]},{"k":"btns","items":[{"t":"A","main":true},{"t":"b"}]},{"k":"text","t":"A","style":"body"}""",
    """{"k":"slider","t":"A","s":"b","from":0,"to":2,"v":1},{"k":"step","t":"A","s":"b","v":1},{"k":"switch","t":"A","cur":"On"},{"k":"chips","items":[{"t":"A","on":true}]}""",
    """{"k":"tiles","items":[{"t":"A","icon":"MIC"},{"t":"b"}]},{"k":"cards","items":[{"t":"A","s":"b"}]},{"k":"input","t":"A","hint":"b"}""")
@Composable
fun Warm() {
    var at by remember { mutableIntStateOf(-1) }
    LaunchedEffect(Unit) {
        launch(kotlinx.coroutines.Dispatchers.IO) { THEME_PICS.size }
        while (Ui.pages.isEmpty()) delay(30)
        // (never a step of it under a finger or a gliding page: their pictures keep their time — Images.kt)
        suspend fun rest() { while (Images.touched || android.os.SystemClock.uptimeMillis() - Images.moved < 100) delay(32) }
        while (at <= WARM.size) { delay(if (Ui.intro) 60 else if (at < 0) 700 else 110); rest(); at++ }
        // (then Settings itself, as Rust said it ahead: once the start is over and nothing moves)
        while (Ui.intro || Ui.last("settings") == null) delay(100)
        delay(400); rest(); at++; delay(500); rest(); at++
    }
    if (at < 0 || at > WARM.size + 2) return
    Box(Modifier.fillMaxSize().zIndex(-1f).graphicsLayer { alpha = 0.004f; compositingStrategy = CompositingStrategy.ModulateAlpha }) {
        if (at < WARM.size) key(at) { val p = remember { made("""{"key":"-","blocks":[${WARM[at]}]}""") }; LazyColumn { blocks(p.blocks, 2) } }
        else if (at > WARM.size) Ui.last("settings")?.let { p ->
            // (as it comes: the drop, and what's in it in a layer of its own)
            if (at == WARM.size + 2) {
                Spacer(Modifier.padding(40.dp).fillMaxSize().slab(LocalPal.current, { 60f }, glass = false))
                Box(Modifier.padding(12.dp).fillMaxSize().graphicsLayer { alpha = 0.9f; compositingStrategy = CompositingStrategy.Offscreen; clip = true; shape = Part(Rect(0f, 0f, size.width, size.height * 0.9f), 60f) }) {
                    if (magazine()) Spread(p) else CompositionLocalProvider(LocalRoom provides PANEL) { SheetView(p, remember { Fit() }) }
                }
            }
        } else { val p = remember { made("""{"key":"-","t":"A","find":"b","tabs":true,"blocks":[{"k":"title","t":"A"},${WARM[3]},{"k":"title","t":"b"},${WARM[2]}]}""") }
            Box(Modifier.padding(12.dp).slab(LocalPal.current, glass = false)) { CompositionLocalProvider(LocalRoom provides PANEL) { SheetView(p, remember { Fit() }) } } }
    }
}

// (how many of a list's items a block is: Blocks.kt)
private fun many(b: Block, n: Int) = when (b.k) { "songs" -> if (b.move.isEmpty()) b.items.size else 1; "rows" -> b.items.size; "grid", "tiles", "moods" -> (b.items.size + n - 1) / n; "themes" -> (b.items.size + n) / (n + 1); else -> 1 }
fun found(l: List<Block>, q: String): List<Block> {
    val w = q.lowercase().split(' ').filter { it.isNotEmpty() }
    fun hit(s: String) = s.lowercase().let { t -> w.all { it in t } }
    return l.mapNotNull { b ->
        when {
            b.k == "title" -> null
            b.k == "moods" || b.k == "themes" || b.k == "chips" -> b.copy(items = b.items.filter { hit(it.t) }).takeIf { it.items.isNotEmpty() }
            hit("${b.t} ${b.s} ${b.opts.joinToString(" ")} ${b.items.joinToString(" ") { it.t }}") -> b
            else -> null
        }
    }
}
@Composable
private fun SheetView(p: Page, fit: Fit, screen: Boolean = false) {
    val pal = LocalPal.current
    var q by remember { mutableStateOf("") }
    val n = across()
    p.blocks.firstOrNull()?.let { if (p.bar) return Singing(it); if (it.k == "vol") return Volume() }
    val list = rememberLazyListState()
    // (asked for at one of its sections)
    LaunchedEffect(p.at) { val i = p.blocks.indexOfFirst { it.k == "title" && it.t == p.at }; if (p.at.isNotEmpty() && i >= 0) list.scrollToItem(p.blocks.take(i).sumOf { many(it, n) }) }
    Column(Modifier.fillMaxWidth()) {
        // (a list of its own, so a finger on the head pulls the panel down too)
        LazyColumn(Modifier.fillMaxWidth()) {
            item {
                val menu = p.art.isNotEmpty() || p.s.isNotEmpty()
                Column(Modifier.padding(horizontal = 20.dp)) {
                    if (!menu || p.deep) Row(Modifier.fillMaxWidth().padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Stub("Back", icon = "BACK", size = 11.sp, color = { pal.a }) { Core.press("back") }
                        if (p.find.isNotEmpty()) {
                            Spacer(Modifier.padding(horizontal = 16.dp).size(1.dp, 14.dp).drawBehind { drawRect(pal.ink(0.2f)) })
                            Icon("SEARCH", 13.dp) { pal.ink(0.6f) }
                            Finder(p.find, q, Modifier.weight(1f).padding(start = 11.dp)) { q = it }
                        } else Caps(p.t, Modifier.weight(1f), 11.sp, align = TextAlign.End) { pal.ink(0.5f) }
                    }
                    if (menu) Column(Modifier.fillMaxWidth().padding(top = 15.dp, bottom = 11.dp)) {
                        Txt(p.t.uppercase(), serif(22.sp))
                        if (p.s.isNotEmpty()) Caps(p.s, Modifier.padding(top = 3.dp), 9.sp) { pal.ink(0.55f) }
                    }
                }
                if ((menu || p.find.isNotEmpty()) && p.blocks.firstOrNull()?.k != "choice") Hair(Modifier.padding(horizontal = 12.dp)) // (a choice brings its own)
            }
        }
        // (its pages' room worked out from the whole screen's: a keyboard up changes nothing in them)
        if (p.tabs && q.isBlank()) {
            val win = LocalWindowInfo.current.containerSize; val den = LocalDensity.current; val bars = edges
            val tall = with(den) { (win.height - bars.getTop(den) - bars.getBottom(den)).toDp() }
            val wide = with(den) { (win.width - bars.getLeft(den, LayoutDirection.Ltr) - bars.getRight(den, LayoutDirection.Ltr)).toDp() } - 32.dp
            return@Column Slides(p, minOf(wide, 560.dp), tall - (if (screen) 20.dp else (if (Core.tv || with(den) { win.height.toDp() } > 560.dp) HEAD_H else 10.dp) + 12.dp) - 51.dp, 51.dp, n, fit, Modifier.fillMaxWidth())
        }
        val body = Modifier.fillMaxWidth().weight(1f, false)
        val room = PaddingValues(top = 6.dp, bottom = 14.dp)
        if (q.isNotBlank()) {
            val l = remember(p.blocks, q) { found(p.blocks, q) }
            val at = rememberLazyListState()
            LazyColumn(body.scrolls(at), at, room) { if (l.isEmpty()) item { Txt("Nothing called that here.", mono(11.sp), Modifier.padding(20.dp)) { pal.ink(0.55f) } } else blocks(l, n) }
        } else {
            // (a question that has to be answered, and the one after it: the answers always in sight, under what it says)
            val foot = if (p.must) 2 else if (p.key == "insta" || p.key == "news") 1 else 0
            LazyColumn(body.then(if (p.by) Modifier else bitwise()).scrolls(list).thumb(list) { pal.a }, list, room) { blocks(p.blocks.dropLast(foot), n) }
            if (foot > 0) { Hair(Modifier.padding(horizontal = 12.dp)); LazyColumn(Modifier.fillMaxWidth(), contentPadding = PaddingValues(vertical = 8.dp)) { blocks(p.blocks.takeLast(foot), n, "z") } }
        }
    }
}

// (how far down a long panel is: a thin line at its right, in the mood's colour)
private fun Modifier.thumb(list: LazyListState, a: () -> Color) = drawWithContent {
    drawContent()
    val l = list.layoutInfo; val v = l.visibleItemsInfo
    if (v.isEmpty() || !list.canScrollForward && !list.canScrollBackward) return@drawWithContent
    // (its items unlike each other in height: how many are past, not how many pixels)
    val f = v.first(); val past = f.index + (l.viewportStartOffset - f.offset).coerceAtLeast(0) / f.size.coerceAtLeast(1).toFloat()
    val left = l.totalItemsCount - past; val seen = v.size.toFloat()
    val k = if (!list.canScrollForward) 1f else (past / (past + left - seen).coerceAtLeast(1f)).coerceIn(0f, 1f)
    val h = minOf((size.height * seen / l.totalItemsCount).coerceAtLeast(44.dp.toPx()), size.height * 0.6f) // (a very short panel's: shorter than that)
    drawRoundRect(a(), Offset(size.width - 8.dp.toPx(), 4.dp.toPx() + (size.height - 8.dp.toPx() - h) * k), Size(3.dp.toPx(), h), CornerRadius(1.5.dp.toPx()), alpha = 0.6f)
}

// The volume as a ruler (the computer's, volume.rs): thin ticks that go with the finger under a needle that stays put,
// tallest by the needle and fading to both ends, the booster's in the mood's colour; on the pill over the needle how
// loud, its figures rolling as a counter's do. A tick for each volume, its number (Ui.num: even steps), 0 to 300.
@Composable
private fun Ruler(modifier: Modifier, set: (Float) -> Unit) {
    val pal = LocalPal.current
    val m = androidx.compose.ui.text.rememberTextMeasurer(10)
    val face = mono(12.5.sp, true).copy(letterSpacing = 0.sp)
    val figs = remember(face) { (0..9).map { m.measure("$it", face) } }
    var held by remember { mutableStateOf<Float?>(null) } // (a finger has it: the number under the needle)
    val slid by animateFloatAsState(held ?: Ui.shown(Ui.loud), if (held != null) snap() else spring(1f, 220f), label = "vol") // (held: with the finger, no lag to jump back from; let go, it slides from there to the number)
    val s = held ?: slid
    val now by rememberUpdatedState(s)
    val go by rememberUpdatedState { at: Float -> val n = at.roundToInt().toFloat(); if (n != Ui.shown(Ui.loud)) set(Ui.strength(n)) } // (a whole number at a time)
    Spacer(modifier.ring(10.dp).spot(arrow = { x, _, n -> x != 0 && true.also { set(Ui.strength(Ui.shown(Ui.loud) + x * if (n > 10) 5 else 1)) } }) {}.pointerInput(Unit) {
        val per = 7.dp.toPx() // (a tick a number)
        awaitEachGesture {
            val d = awaitFirstDown()
            val sl = awaitHorizontalTouchSlopOrCancellation(d.id) { c, _ -> c.consume() }
            val s0 = now // (from where the ticks are as it goes: no jump)
            if (sl != null) {
                val at = { x: Float -> (s0 - (x - sl.position.x) / per).coerceIn(0f, 300f).also { held = it; go(it) } }
                at(sl.position.x)
                horizontalDrag(sl.id) { it.consume(); at(it.position.x) }
                held = null
            } else if (currentEvent.changes.all { !it.pressed && !it.isConsumed }) go((s0 + (d.position.x - size.width / 2f) / per).coerceIn(0f, 300f)) // (a tap: that tick to the needle)
        }
    }.drawBehind {
        val cx = size.width / 2; val ph = 24.dp.toPx(); val top = ph + 3.dp.toPx()
        val base = size.height - 5.dp.toPx(); val most = base - top; val half = size.width / 2
        val gap = 7.dp.toPx(); val least = 3.dp.toPx(); val wide = 1.5.dp.toPx()
        for (i in kotlin.math.ceil(s - half / gap).toInt().coerceAtLeast(0)..kotlin.math.floor(s + half / gap).toInt().coerceAtMost(300)) {
            val dx = (i - s) * gap
            val u = 1f - (abs(dx) / half).coerceAtMost(1f)
            val h = least + (most - least) * kotlin.math.exp(-(dx / (half * 0.42f)) * (dx / (half * 0.42f)))
            val al = u * u * (3f - 2f * u)
            drawLine(if (i > 100) pal.a(al * 0.85f) else pal.ink(al * 0.55f), Offset(cx + dx, base - h), Offset(cx + dx, base), wide, androidx.compose.ui.graphics.StrokeCap.Round)
        }
        // (how loud: whole numbers at rest; between them the figures part rolled — the ones always, the tens and
        // hundreds only as the column under them turns over)
        var v = s.coerceIn(0f, 300f)
        if (abs(v - v.roundToInt()) < 0.02f) v = v.roundToInt().toFloat()
        val col = { ten: Float -> val x = v / ten; val base = kotlin.math.floor(x); val low = (x - base) * ten; base.toInt() to if (ten == 1f) low else (low - (ten - 1f)).coerceAtLeast(0f) }
        val cols = listOf(col(100f), col(10f), col(1f))
        val open = if (cols[0].first >= 1) 1f else cols[0].second // (the hundreds: its column there from 100 %)
        val dw = figs[0].size.width + 1.dp.toPx()
        val pw = ph + dw * (2f + open) - 4.dp.toPx()
        drawLine(pal.ink, Offset(cx, ph / 2), Offset(cx, size.height - 1.dp.toPx()), 2.dp.toPx(), androidx.compose.ui.graphics.StrokeCap.Round) // (the needle)
        drawRoundRect(Color.Black.copy(alpha = 0.22f), Offset(cx - pw / 2, 2.dp.toPx()), Size(pw, ph), CornerRadius(ph / 2))
        drawRoundRect(pal.ink, Offset(cx - pw / 2, 0f), Size(pw, ph), CornerRadius(ph / 2))
        clipRect(cx - pw / 2, 1.dp.toPx(), cx + pw / 2, ph - 1.dp.toPx()) {
            var x = cx - dw * (2f + open) / 2
            cols.forEachIndexed { n, (d, off) ->
                val w = if (n == 0) dw * open else dw
                if (w > 0f) for ((fig, y) in listOf(d to -off * ph, d + 1 to (1f - off) * ph)) if (!(n == 0 && fig % 10 == 0)) {
                    val g = figs[fig % 10]
                    drawText(g, pal.bg, Offset(x + w - dw / 2 - g.size.width / 2f, ph / 2 + y - g.size.height / 2f))
                }
                x += w
            }
        }
    })
}

// The volume, over its button: past 100 % louder still
@Composable
private fun Volume() {
    val pal = LocalPal.current
    val set = Ui::louder
    var was by remember { mutableFloatStateOf(1f) }
    Column(Modifier.padding(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 10.dp)) {
        Row(Modifier.height(52.dp), verticalAlignment = Alignment.CenterVertically) {
            val n = Ui.shown(Ui.loud) // (its number: even steps)
            Icon(if (Ui.loud <= 0f) "VOL_MUTE" else if (n < 50f) "VOL_LOW" else "VOL_HIGH", 15.dp) { pal.a }
            if (Ui.look.ruler) Ruler(Modifier.weight(1f).padding(start = 7.dp, end = 22.dp).height(52.dp), set) // (how loud: on its pill)
            else { // (Classic, as it was — Settings › Volume slider: half of it to 100, half the booster's, to 300, as the computer's; a whole number at a time)
                Slide(if (n <= 100f) n / 200f else 0.5f + (n - 100f) / 400f, Modifier.weight(1f).padding(start = 7.dp).height(44.dp), 0.005f) { f, _ ->
                    val to = (if (f <= 0.5f) f * 200f else 100f + (f - 0.5f) * 400f).roundToInt().toFloat()
                    if (to != Ui.shown(Ui.loud)) set(Ui.strength(to))
                }
                Caps("${n.roundToInt()}%", Modifier.width(60.dp), 11.sp, align = TextAlign.End) { pal.a }
            }
        }
        Txt("Past 100% boosts it. Go easy on your ears.", mono(11.5.sp), Modifier.padding(start = 30.dp, top = 8.dp, bottom = 12.dp), 5) { pal.ink(0.6f) }
        Lit { lit -> Row(Modifier.fillMaxWidth().height(42.dp).tap(deep = 0.03f, lit = lit) { if (Ui.loud > 0f) { was = Ui.loud; set(0f) } else set(was) }, verticalAlignment = Alignment.CenterVertically) {
            val on = LocalPal.current
            Icon("VOL_MUTE", 15.dp) { on.a }
            Txt(if (Ui.loud > 0f) "Mute" else "Unmute", mono(12.sp, true), Modifier.padding(start = 15.dp))
        } }
    }
}

// Sing's bar: how much of the voice stays
@Composable
private fun Singing(b: Block) {
    val pal = LocalPal.current
    var v by remember(b.num) { mutableFloatStateOf(b.num) }
    Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.height(44.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon("SING", 17.dp) { pal.a }
            Slide(v / 100f, Modifier.weight(1f).padding(horizontal = 6.dp).height(44.dp)) { f, _ -> val x = (f * 20).roundToInt() * 5f; if (x != v) { v = x; Core.press("singv", "${x.toInt()}") } }
            Txt("${v.toInt()}%", mono(12.sp, true), Modifier.width(44.dp), align = TextAlign.End)
            Stub("Done", Modifier.padding(start = 12.dp)) { Core.press(b.say) }
        }
        if (b.s.isNotEmpty()) Caps(b.s, Modifier.padding(bottom = 7.dp), 9.5.sp, lines = 2) { pal.a }
        if (b.x.isNotEmpty()) Stub(b.x, Modifier.padding(bottom = 4.dp), color = { pal.a }) { Core.press(b.go) }
    }
}

// what a panel is searched by
@Composable
private fun Finder(hint: String, q: String, modifier: Modifier, f: (String) -> Unit) {
    val pal = LocalPal.current
    val keys = androidx.compose.ui.platform.LocalFocusManager.current
    val box = remember { Typing() }
    Row(modifier.height(44.dp).ring(8.dp, 4.dp).typed(box, last = true), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f), Alignment.CenterStart) {
            if (q.isEmpty()) Caps(hint, size = 10.5.sp) { pal.ink(0.5f) }
            androidx.compose.foundation.text.BasicTextField(q, f, Modifier.fillMaxWidth().types(box), textStyle = mono(12.sp).copy(color = pal.ink), singleLine = true, cursorBrush = androidx.compose.ui.graphics.SolidColor(pal.a),
                keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = androidx.compose.ui.text.input.ImeAction.Search), keyboardActions = androidx.compose.foundation.text.KeyboardActions { keys.clearFocus() })
        }
        if (q.isNotEmpty()) Tool("X", 12.dp, 36.dp) { f(""); keys.clearFocus() }
    }
}

@Composable
private fun Toasts(up: Lift, turn: Turn, modifier: Modifier) {
    val pal = LocalPal.current
    val t = Ui.toast
    var on by remember { mutableStateOf(false) }
    LaunchedEffect(t) { if (t != null) { on = true; delay(2600); on = false } }
    val k by animateFloatAsState(if (on) 1f else 0f, if (on) spring(0.8f, 300f) else tween(220), label = "toast")
    if (t == null || k <= 0f) return
    val clear = glassy > 0 && Frost.has
    FrostWant(glassy > 0)
    val foot = if (home(turn.key) || up.goal > 0.5f) (if (Core.tv) 152.dp else spare + if (classic()) 170.dp else 262.dp) else 14.dp // (over the song's controls)
    Box(modifier.windowInsetsPadding(if (Core.tv) edges.only(WindowInsetsSides.Bottom) else WindowInsets.navigationBars).padding(bottom = foot, start = 24.dp, end = 24.dp).graphicsLayer { alpha = k.coerceIn(0f, 1f); translationY = (1 - k) * 22.dp.toPx(); scaleX = 0.94f + 0.06f * k; scaleY = scaleX }.clip(RoundedCornerShape(20.dp)).then(if (clear) Modifier.frost(lens = Lens(pal) { h -> minOf(20.dp.toPx(), h / 2) }) else Modifier.drawBehind { drawRect(pal.ink) }).padding(horizontal = 20.dp, vertical = 11.dp)) {
        Caps(t.t, bold = true, lines = 6, align = TextAlign.Center, ls = 0.1f) { if (clear) pal.ink else pal.bg }
    }
}
