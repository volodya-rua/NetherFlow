// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.border
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.zIndex
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.sqrt
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged

/** The app's one screen, as 1.6.5's: its head, home's words or the song's own page between, the song's controls at the
 *  foot. Home and the song share the head and the foot: only the middle changes. Over another page they come up with the
 *  song. Rust draws the lyrics, the cover or the visualiser in the stage's place and the timeline's look in its own;
 *  everything pressed is here. */
@Composable
fun Front(up: Lift, turn: Turn, modifier: Modifier) {
    val n = Ui.now
    val pal = LocalPal.current
    val den = Ui.ppp
    val size = LocalWindowInfo.current.containerSize
    val wide = size.width > size.height
    val old = classic()
    val flat = wide && (Ui.look.side || Core.tv) && !Lay.edit || old // (a TV: across the whole screen, as 1.6.5's)
    var stage by remember { mutableStateOf(Rect.Zero) }
    var whole by remember { mutableStateOf(Rect.Zero) } // (the screen, less its own bars)
    var line by remember { mutableStateOf(Rect.Zero) }
    var under by remember { mutableIntStateOf(0) } // (how tall the controls at the foot are)
    // (Settings › Hide controls: they fade while a song plays; a touch brings them back, and does nothing else)
    val seen = remember { Animatable(1f) }
    var touched by remember { mutableIntStateOf(0) }
    SideEffect { Tv.asleep = { seen.value < 0.5f } }
    LaunchedEffect(wide) {
        snapshotFlow {
            val s = Ui.now
            (s != null && s.playing && !s.wait && !Lay.edit && Ui.sheet == null && up.goal == 1f && (s.hide == 2 || s.hide == 1 && (wide || Ui.full || s.view == "Visualiser"))) to touched + Tv.woke
        }.collectLatest { (hides, _) -> seen.animateTo(1f, tween(200)); if (hides) { delay(3500); seen.animateTo(0f, tween(700)) } }
    }
    // (home's words go first, then the song comes)
    LaunchedEffect(den, old) {
        snapshotFlow {
            // (the lyrics' room with the controls, and once they've gone — theirs too, but for a little at the top and the bottom —,
            // and whether they go: Rust gets from one to the other on its own clock, no line broken anew on the way — lyrics.rs)
            val r = stage
            val top = whole.top + 22 * den
            val more = whole.bottom - 22 * den - top
            val far = if (more > r.height) "${top / den} ${more / den}" else "${r.top / den} ${r.height / den}"
            // (Classic: the sung line alone over the controls, as 1.6.5's — the lines beside it once they've gone, or with the whole screen its)
            val near = if (old && whole.height <= 400 * den) 0 else 1
            "${r.left / den} ${r.top / den} ${r.width / den} ${r.height / den} ${((up.k - 0.3f) / 0.7f).coerceAtLeast(0f)} $near $far ${if (seen.targetValue < 1f) 1 else 0}"
        }.distinctUntilChanged().collect { Core.nativeSend("stage", it) }
    }
    // How much of its part `i` is there: home's come in one after another; they go as a page does.
    fun come(i: Int): Float {
        val here = home(turn.key)
        return if (!turn.moving || home(turn.was) == here) (if (here) 1f else 0f) else if (here) settle(turn.t - 0.045f * i, SETTLE) else settle(turn.t, ROW).let { 1f - it * it }
    }
    LaunchedEffect(den) {
        snapshotFlow {
            // (a look picked is home's too: as much of it as of the controls it's in — none under Wheel mode's own ground)
            val k = up.k; val a = come(6)
            val s = if (!Ui.look.bar) looks(up) * ((k - 0.3f) / 0.7f).coerceAtLeast(0f) else if (Ui.sheet?.key == "wheel") 0f else a + (1f - a) * ((k - 0.1f) / 0.6f).coerceIn(0f, 1f)
            "${line.left / den} ${line.top / den} ${line.width / den} ${line.height / den} ${seen.value * s}"
        }.distinctUntilChanged().collect { Core.nativeSend("line", it) }
    }
    val there by remember { derivedStateOf { home(turn.key) || turn.moving && home(turn.was) || up.k > 0.001f } }
    SideEffect { Ui.foot = if (there && !wide) under else 0 }
    // (the frosted background over what Rust draws, while the head or the controls are seen: not once Hide controls has
    // faded them, nor under the start film — Frost.kt)
    val shown by remember { derivedStateOf { there && seen.value > 0f && !Ui.intro } }
    FrostWant(Ui.look.plate && shown)
    // Its part `i`: home's come in one after another, each rising to its place; it goes as a page does. Over another page:
    // up with the song, from `from` under its place.
    fun GraphicsLayerScope.part(i: Int, from: Dp?) {
        val a = come(i)
        val y = if (home(turn.key)) (1f - a) * 28.dp.toPx() else -18.dp.toPx() * sqrt(1f - a)
        val k = up.k
        alpha = if (from == null) a * (1f - k * 2.6f).coerceIn(0f, 1f) else (a + (1f - a) * ((k - 0.1f) / 0.6f).coerceIn(0f, 1f)) * seen.value
        translationY = if (from == null) y - k * 34.dp.toPx() else (1f - a) * (1f - k) * from.toPx() + a * y
        compositingStrategy = CompositingStrategy.ModulateAlpha
    }
    val drag = if (n == null || Lay.edit) Modifier else Modifier.draggable(rememberDraggableState { up.by(it) }, Orientation.Vertical, onDragStopped = { up.let(it) })
    // (thrown sideways: the next song, or the one before)
    var gone by remember { mutableFloatStateOf(0f) }
    val sides = Modifier.draggable(rememberDraggableState { gone += it }, Orientation.Horizontal, onDragStarted = { gone = 0f }, onDragStopped = { v ->
        if (abs(gone) > 60 * den && v * gone >= 0) Core.press(if (gone < 0) "next" else "prev")
    })
    // (Interface size: the head and the song's controls only as much larger as all of their buttons still fit)
    val dens = LocalDensity.current
    val room = LocalWindowInfo.current.containerSize
    val fits = androidx.compose.ui.unit.Density(dens.density / Ui.look.size * Ui.front(room.width, room.height), dens.fontScale)
    // (the mic only with Settings › Mic button on, as the computer's; a cover only with a song)
    val mic = Ui.look.mic
    val has = { id: String -> if (id == "MIC") mic else if (id == "FULL") !Core.tv else id != "COVER" || n != null || Lay.edit }
    val bit: @Composable (String) -> Unit = { id -> Part(id, n, up, there) }
    val head: @Composable () -> Unit = { CompositionLocalProvider(LocalDensity provides fits) { Box(Modifier.graphicsLayer { part(0, (-26).dp) }.then(drag)) { Top({ up.k }, flat, old, has, bit) { up.to(0f) } } } }
    val foot: @Composable () -> Unit = {
        Box(Modifier.onSizeChanged { under = it.height }.graphicsLayer { part(6, RISE_BY) }.drawBehind {
            // (its words and buttons over a bright backdrop: toned down, the camera's side of a phone held across too)
            if (!wide || flat) drawRect(Brush.verticalGradient(0f to pal.bg(0f), 0.3f to pal.bg(0.42f), 1f to pal.bg(0.72f)), Offset(-120.dp.toPx(), 0f), Size(this.size.width + 240.dp.toPx(), this.size.height + 90.dp.toPx()))
        }) { CompositionLocalProvider(LocalDensity provides fits) { Foot(n, up, drag, flat, old, has, bit) { line = it } } }
    }
    val middle: @Composable (Modifier) -> Unit = { m ->
        val words by remember { derivedStateOf { up.k < 0.4f && (home(turn.key) || turn.moving && home(turn.was)) } }
        val song by remember { derivedStateOf { up.k > 0.001f } }
        Box(m) {
            // (at rest, home's words are kept as one picture: the turning ring's frames draw none of them again)
            if (words && !Lay.edit) Box(Modifier.graphicsLayer { if (up.k == 0f && !turn.moving) compositingStrategy = CompositingStrategy.Offscreen }) { Words(up, if (flat) under else 0, if (flat && !Core.tv) stage.height else 0f) { i -> part(i, null) } }
            Box(Modifier.fillMaxSize().padding(horizontal = 16.dp).onGloballyPositioned { stage = it.boundsInRoot() }.then(if (song && n != null) drag.then(sides).stage() else Modifier), Alignment.BottomCenter) {
                if (song && n != null) Said(n, Modifier.graphicsLayer { alpha = up.k })
            }
            if (Lay.edit) Tray()
        }
    }
    // (a TV, its controls gone: how far the song is, a thin line at the very foot — 1.6.5's)
    val heard = if (Core.tv) produceState(0f) { while (true) { value = Ui.now?.let { if (it.dur > 0f) (Ui.place() / it.dur).coerceIn(0f, 1f) else 0f } ?: 0f; delay(250) } } else null
    CompositionLocalProvider(LocalLayer provides "front") { Box(modifier.fillMaxSize().drawWithContent {
        if (there) drawContent()
        if (heard != null && seen.value < 1f) drawRect(Brush.horizontalGradient(listOf(pal.b, pal.a), 0f, this.size.width * heard.value + 1f), Offset(0f, this.size.height - 2.dp.toPx()), Size(this.size.width * heard.value, 2.dp.toPx()), 0.85f * (1f - seen.value) * up.k)
    }.pointerInput(Unit) {
        awaitPointerEventScope {
            var shield = false
            while (true) {
                val e = awaitPointerEvent(PointerEventPass.Initial)
                if (e.type == PointerEventType.Press && e.changes.size == 1) { shield = seen.value < 0.5f; touched++ }
                if (shield) e.changes.forEach { it.consume() }
            }
        }
    }.windowInsetsPadding(edges).onGloballyPositioned { whole = it.boundsInRoot() }.padding(horizontal = if (old) with(dens) { (size.width.toDp() * 0.04f - 16.dp).coerceAtLeast(0.dp) } else 0.dp)) { // (Classic: 4 % of the width in at the sides, as 1.6.5's)
        if (wide && !flat) Row(Modifier.fillMaxSize()) {
            middle(Modifier.weight(1.2f).fillMaxHeight())
            Column(Modifier.weight(1f).fillMaxHeight()) { head(); Spacer(Modifier.weight(1f)); foot() }
        } else Column(Modifier.fillMaxSize()) { Box(Modifier.zIndex(if (Lay.edit) 1f else 0f)) { head() }; middle(Modifier.weight(1f).fillMaxWidth()); foot() } // (edited: an icon goes over the middle)
    } }
}
private val RISE_BY = 120.dp // (the foot over another page: from where the small player's row is — Shell.kt)
// (how much of the timeline is Rust's, in its look: one picked, all of it, home too; the app's first over home's dashes)
private fun looks(up: Lift) = if (Ui.look.bar) 1f else ((up.k - 0.6f) / 0.4f).coerceIn(0f, 1f)

// Home's words, as 1.6.5's: two big lines, the way to Search, the song that's on, and at the foot what was last played.
@Composable
private fun Words(up: Lift, under: Int, over: Float, part: GraphicsLayerScope.(Int) -> Unit) {
    val pal = LocalPal.current
    val n = Ui.now
    val win = LocalWindowInfo.current.containerSize
    val den = LocalDensity.current
    val tall = with(den) { win.height.toDp() }
    val b = Ui.pages.values.firstOrNull { it.kind == "home" }?.blocks ?: emptyList()
    val scroll = rememberScrollState()
    // (a phone sideways, the controls across its foot — `over` them, this much room: the two lines smaller, so that the search
    // is whole, and no more than that: the song's in those controls)
    val room = with(den) { over.toDp() }
    val low = over > 0f && room < 220.dp
    val ime = WindowInsets.ime // (there, the keyboard up: no room but for the search — the two lines fade as it rises)
    // (on its side the phone's keyboard takes the lower half: the words scroll in what's left — `under`: the controls it covers first)
    Column(Modifier.fillMaxSize().then(if (win.width > win.height) Modifier.consumeWindowInsets(PaddingValues(bottom = with(den) { under.toDp() })).imePadding() else Modifier)) {
        val folders = b.firstOrNull { it.style == "folders" }
        if (!low) folders?.let { Strip(it, "", Modifier.graphicsLayer { part(1) }) }
        Column(Modifier.weight(1f).fillMaxWidth().scrolls(scroll).verticalScroll(scroll).padding(horizontal = 16.dp), Arrangement.Center) {
            if (low) folders?.let { Strip(it, "", Modifier.graphicsLayer { part(1) }.padding(bottom = 10.dp), 0.dp) } // (nearly as tall as the room there is: they scroll with the words)
            val big = b.firstOrNull { it.style == "big" }
            if (big != null) BoxWithConstraints(Modifier.fillMaxWidth().graphicsLayer { part(2); if (low) alpha *= (1f - ime.getBottom(this) / (win.height * 0.3f)).coerceIn(0f, 1f) }) {
                val w = if (win.width > win.height) minOf(maxWidth, 400.dp) else maxWidth
                val high = if (low) (room - 56.dp - tall * 0.04f).coerceAtLeast(0.dp) else Dp.Infinity
                if (faces != null) Big(big.t, big.s, big.num, w, high) else Column {
                    val most = minOf(w.value * 0.163f, (high.value / 1.85f / den.fontScale).coerceAtLeast(16f)) // (1.6.5's: 15 % of the screen's width, smaller till it fits)
                    Fit(big.t.uppercase(), ::poster, w, minOf(34f, most), most, lh = 0.92f) { pal.ink }
                    if (big.s.isNotEmpty()) Fit(big.s, ::line, w, minOf(30f, most), most * 1.08f, lh = 0.84f) { pal.a }
                }
            }
            if (b.none { it.style == "nosearch" }) HomeSearch(Modifier.padding(top = tall * 0.04f).graphicsLayer { part(3) }) { up.k < 0.5f }
            if (n != null && !low) Row(Modifier.padding(top = tall * 0.026f).graphicsLayer { part(4) }.ring(10.dp).tap(deep = 0.03f) { up.to(1f) }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Cover(n.art, 46.dp, Modifier.size(46.dp).clip(RoundedCornerShape(10.dp)).border(1.dp, pal.a(0.45f), RoundedCornerShape(10.dp)))
                Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Caps(if (n.carry) "Play to carry on" else "Now playing", size = 9.5.sp) { pal.a }
                        n.tag?.let { Tagged(it, true, Modifier.whole().padding(start = 9.dp)) }
                    }
                    Txt(named(n.t + if (n.a.isEmpty()) "" else " — ${n.a}"), name(20.sp), Modifier.padding(top = 2.dp))
                }
                Icon("ARROW", 17.dp, Modifier.graphicsLayer { rotationZ = 180f }) { pal.a }
            }
            if (!low) Column(Modifier.padding(top = tall * 0.02f).graphicsLayer { part(5) }) {
                Caps("© 2026 Volodya.rua", Modifier.padding(top = tall * 0.01f), 9.sp) { pal.ink(0.5f) }
            }
        }
        if (tall > 640.dp) b.firstOrNull { it.style == "recent" }?.let { Strip(it, "Recently played", Modifier.graphicsLayer { part(6) }) }
    }
}

// What home's Search offers to look for, one after another, 3.5 s each (pages.rs's TRY).
private val TRY = listOf("Search any song", "An artist you love", "That song stuck in your head", "Something for a rainy night", "An album, a word, a feeling", "The song from last summer")

private val typed = mutableStateOf("") // (kept: the phone turned, the song's page up and down again)

/** Home's Search, the computer's own (pages.rs, home_search): the magnifier, a line, what to look for changing on it while
 *  it's empty — the next rising in as the last rises away —; typed in where it is; Search on the keyboard goes there. */
@Composable
private fun HomeSearch(modifier: Modifier, seen: () -> Boolean) {
    val pal = LocalPal.current
    val keys = LocalFocusManager.current
    val box = remember { Typing() }
    val board = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    var q by typed
    val typing = box.on
    val lit by animateFloatAsState(if (typing) 1f else 0f, tween(300), label = "lit")
    var i by remember { mutableIntStateOf(0) }
    val turn = remember { Animatable(0f) }
    val empty = q.isEmpty()
    LaunchedEffect(empty) { turn.snapTo(0f); while (empty) { delay(2900); if (seen()) { turn.animateTo(1f, tween(600, easing = EASED)); i++; turn.snapTo(0f) } } }
    val go = { val w = q.trim(); q = ""; keys.clearFocus(); Ui.open("search"); if (w.isNotEmpty()) { Core.press("find:", w); Tv.found() } }
    Row(modifier.widthIn(max = 460.dp).fillMaxWidth().height(48.dp).ring(10.dp).typed(box, true).pointerInput(Unit) { detectTapGestures { box.start(); board?.show() } }
        .drawBehind { drawRect(lerp(pal.a(0.4f), pal.a, lit), Offset(0f, size.height - 2.dp.toPx()), Size(size.width, 1.dp.toPx())) }, verticalAlignment = Alignment.CenterVertically) {
        Icon("SEARCH", 18.dp) { lerp(pal.a, pal.ink, 0.4f) }
        Box(Modifier.weight(1f).fillMaxHeight().padding(start = 12.dp).clipToBounds(), Alignment.CenterStart) {
            if (empty) for (n in 0..1) Txt(TRY[(i + n) % TRY.size], serif(24.sp), Modifier.graphicsLayer {
                alpha = if (n == 0) 1f - turn.value else turn.value
                translationY = (n - turn.value) * 0.45f * 48.dp.toPx()
            }) { pal.ink(0.62f) }
            BasicTextField(q, { q = it }, Modifier.fillMaxWidth().types(box), textStyle = serif(24.sp).copy(color = pal.ink), cursorBrush = SolidColor(pal.a),
                singleLine = true, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions { go() })
        }
        if (!empty) Tool("X", 13.dp) { q = "" }
    }
}
private val EASED = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)

@Composable
private fun Strip(b: Block, t: String, modifier: Modifier, side: Dp = 16.dp) {
    val pal = LocalPal.current
    Column(modifier.fillMaxWidth()) {
        if (t.isNotEmpty()) Caps(t, Modifier.padding(start = 16.dp, top = 6.dp, bottom = 8.dp), 10.sp) { pal.ink(0.6f) }
        LazyRow(contentPadding = PaddingValues(horizontal = side), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            itemsIndexed(b.items, { j, it -> "$j:${it.t}" }, { _, _ -> "card" }) { _, it -> Card(it, Modifier.width(84.dp), true) }
        }
    }
}

// (a touch on the stage: Rust's own buttons there. Two quick ones are one of those — or, with Settings › Double tap on, at a
// side the skip buttons' seconds back or on, between them pause or play: a user's song jumped about as they tapped, 30 Dec)
private fun Modifier.stage() = pointerInput(Unit) {
    fun touch(at: Offset) { Core.nativeSend("touch", "${at.x / Ui.ppp} ${at.y / Ui.ppp}") }
    detectTapGestures(
        onDoubleTap = { at ->
            val by = Ui.now?.jump ?: 10
            if (!Ui.look.twice) touch(at) else Core.press(if (at.x < size.width * 0.35f) "skip:-$by" else if (at.x > size.width * 0.65f) "skip:$by" else "toggle")
        },
        onTap = ::touch,
    )
}

// what's happening, at the stage's foot: a song on its way, or why it won't play
@Composable
private fun Said(n: Now, rise: Modifier) {
    val pal = LocalPal.current
    if (!n.wait && n.say.isEmpty()) return
    Column(rise.padding(horizontal = 24.dp, vertical = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        if (n.wait) Busy(n.say.trimStart('●', ' ').ifEmpty { "Loading" })
        else Caps(n.say, lines = 4, align = TextAlign.Center) { pal.ink(0.75f) }
    }
}

/** Play and pause, as on the computer: the song's cover round, its middle dark; `ring`: the words going round it while it
 *  plays, that far across. `on`: it's in sight. */
@Composable
fun Disc(n: Now?, size: Dp, modifier: Modifier = Modifier, ring: Dp = 0.dp, on: Boolean = true) {
    val pal = LocalPal.current
    val face = monoFace()
    // (its words once round in 16 seconds, its cover in 7: the computer's — each drawn once, then only turned)
    // (covered whole by a panel nothing shows through: not turned, so the screen isn't drawn again for what nobody sees;
    // the clock's time is all added at the first step it shows again)
    var box by remember { mutableStateOf(Rect.Zero) }
    val turn = turning(on && n != null && n.playing, 16f) { over().let { !it.isEmpty && !box.isEmpty && it.left <= box.left && it.top <= box.top && it.right >= box.right && it.bottom >= box.bottom } }
    Box(modifier.size(if (ring > 0.dp) ring else size).ring(if (skin == "Blocks") 0.dp else if (skin == "Ops") 8.dp else 99.dp).onGloballyPositioned { box = it.boundsInRoot() }, Alignment.Center) {
        val words = if (Ui.look.c["playwords"] == "Off") "" else if (skin.isEmpty()) "PLAY IT LOUD ✦ NETHERFLOW ✦ PLAY IT LOUD ✦ NETHERFLOW ✦" else Ui.look.badge
        if (ring > 0.dp && words.isNotEmpty()) Spacer(Modifier.fillMaxSize().graphicsLayer { rotationZ = turn.floatValue * 360f; compositingStrategy = CompositingStrategy.Offscreen }.drawBehind { ring(words, center, this.size.width / 93f, 8f, face, pal.ink) })
        Box(Modifier.requiredSize(size * coreK).drawBehind { coreUnder(pal) }.clip(coreShape).drawBehind { drawRect(if (skin.isEmpty()) Brush.linearGradient(listOf(pal.a, pal.b)) else SolidColor(pal.a)) }.tap(deep = 0.13f, first = true) { Core.press("toggle") }, Alignment.Center) {
            if (n != null && n.art.isNotBlank()) {
                Cover(n.art, size, Modifier.fillMaxSize().graphicsLayer { rotationZ = turn.floatValue * 360f * 16 / 7; compositingStrategy = CompositingStrategy.Offscreen }.clip(coverShape), "")
                Spacer(Modifier.fillMaxSize().drawBehind { drawCircle(Color.Black.copy(alpha = 0.5f), size.toPx() * 0.27f) })
            }
            if (glassy > 0) Spacer(Modifier.fillMaxSize().drawBehind { dome(center, this.size.minDimension / 2, pal.a) })
            if (n?.wait == true) Spin(size * 0.3f) else Icon(if (n?.pause == true) "PAUSE" else "PLAY", size * 0.29f) { if (n != null && n.art.isNotBlank()) Color.White else pal.bg }
        }
    }
}

/** How far the song is: small dashes, those heard in the mood's colour, its place marked. `held`: where a finger has it. */
@Composable
fun Dashes(n: Now?, held: () -> Float, modifier: Modifier, seen: () -> Float) {
    val pal = LocalPal.current
    var at by remember { mutableFloatStateOf(0f) }
    val own = LocalLifecycleOwner.current // (only while the app is in sight: a screen gone dark woke four times a second for it)
    LaunchedEffect(n?.id, n?.playing) { own.repeatOnLifecycle(Lifecycle.State.STARTED) { while (true) { at = if (n != null && n.dur > 0f) (Ui.place() / n.dur * 2000).toInt() / 2000f else 0f; delay(250) } } }
    Spacer(modifier.graphicsLayer { alpha = seen(); compositingStrategy = CompositingStrategy.ModulateAlpha }.drawBehind {
        val f = held(); val x = size.width * (if (f >= 0) f else at).coerceIn(0f, 1f)
        val step = 3.2.dp.toPx(); val w = 1.dp.toPx(); val mid = size.height / 2; val h = 3.dp.toPx()
        // (all the heard ones in one drawing, all the others in another: a hundred and more were drawn one by one)
        val n = generateSequence(0) { it + 1 }.takeWhile { it * step < size.width }.count()
        val all = FloatArray(n * 4) { j -> when (j % 4) { 1 -> mid - h; 3 -> mid + h; else -> (j / 4) * step } }
        var heard = 0
        while (heard < n && heard * step <= x) heard++
        val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { strokeWidth = w }
        drawIntoCanvas {
            paint.color = pal.a.toArgb(); it.nativeCanvas.drawLines(all, 0, heard * 4, paint)
            paint.color = pal.ink(0.32f).toArgb(); it.nativeCanvas.drawLines(all, heard * 4, (n - heard) * 4, paint)
        }
        val y = size.height * 0.48f
        drawLine(pal.ink, Offset(x.coerceAtLeast(w), mid - y), Offset(x.coerceAtLeast(w), mid + y), 1.6.dp.toPx())
    })
}

private val held = mutableFloatStateOf(-1f) // (where a finger has the timeline)
private val disc = mutableStateOf(Offset.Zero) // (the play button's middle)

// Shuffle and Repeat: while on, in the mood's colour with a dot under it; Repeat one, a small 1 by it (as the computer's)
@Composable
private fun Kept(id: String, on: Boolean, one: Boolean = false) {
    val pal = LocalPal.current
    Box(Modifier.drawBehind { if (on) drawCircle(pal.a, 1.9.dp.toPx(), center + Offset(0f, 17.dp.toPx())) }) {
        Tool(id, 20.dp, BOX, { if (on) pal.a else pal.ink(0.85f) }) { Core.press(id.lowercase()) }
        if (one) Txt("1", mono(10.sp, true), Modifier.align(Alignment.Center).offset(14.dp, (-11).dp)) { pal.a }
    }
}

/** Each of the parts Settings › Layout moves (Lay.kt), by its name: the head's icons, the song and what's done with it,
 *  back, play, on, its time and the lyrics' sync. With no song they're there too, quiet. */
@Composable
private fun Part(id: String, n: Now?, up: Lift, on: Boolean) {
    val pal = LocalPal.current
    val soft = { pal.ink(0.85f) }
    val off = { pal.ink(if (n != null) 0.85f else 0.3f) }
    val by = n?.jump ?: 10
    // (the song pressed: its page; there already: its lyrics, its cover and the Visualiser in turn, as the computer's)
    val go = { if (up.goal < 0.5f) up.to(1f) else Core.press("view") }
    when (id) {
        "COVER" -> if (n != null) Cover(n.art, 46.dp, Modifier.padding(end = 12.dp).size(46.dp).ring(4.dp).clip(RoundedCornerShape(4.dp)).tap(deep = 0.05f, f = go)) else if (Lay.edit) Box(Modifier.padding(end = 12.dp).size(46.dp).border(1.dp, pal.ink(0.2f), RoundedCornerShape(4.dp)), Alignment.Center) { Icon("NOTE", 16.dp) { pal.ink(0.4f) } }
        "NAME" -> Column(Modifier.wrapContentHeight(unbounded = true).padding(end = 4.dp)) { // (large letters, a theme's tall ones: the artist under them whole)
            Txt(named(n?.t ?: "Silence, for now"), name(24.sp), Modifier.ring(6.dp).tap(on = n != null, f = go))
            Row(Modifier.padding(top = 1.dp).ring(6.dp).tap(on = n?.artist?.isNotEmpty() == true) { Core.press(n?.artist ?: "") }, verticalAlignment = Alignment.CenterVertically) { if (n?.off == true) { Icon("DOWN", 10.dp) { pal.a }; Spacer(Modifier.width(6.dp)) }; Caps(n?.a ?: "Nobody yet", size = 10.sp) { pal.ink(0.55f) } }
        }
        "HEART" -> Tool(if (n?.liked == true) "HEART_ON" else "HEART", 18.dp, 38.dp, { if (n?.liked == true) pal.a else off() }) { if (n != null) Core.press("like") }
        "SING" -> Tool(if (n?.sing == true) "SING_ON" else "SING", 17.dp, 38.dp, { if (n?.sing == true) pal.a else soft() }) { Core.press("singbar") }
        "QUEUE" -> Tool("QUEUE", 18.dp, 38.dp, soft) { Core.press("queue") }
        "MORE" -> Tool("MORE", 18.dp, 38.dp, off) { Core.press(n?.menu ?: "") }
        "VOLUME" -> Tool(if (Ui.loud <= 0f) "VOL_MUTE" else if (Ui.shown(Ui.loud) < 50f) "VOL_LOW" else "VOL_HIGH", 18.dp, 38.dp, { if (Ui.loud > 1f) pal.a else soft() }) { Core.press("volume") }
        "BACK10" -> Tool("BACK10", 23.dp, BOX, off) { if (n != null) Core.press("skip:-$by") }
        "PREV" -> Tool("PREV", 21.dp, BOX, { pal.ink(if (n != null) 1f else 0.3f) }) { if (n != null) Core.press("prev") }
        "PLAY" -> Disc(n, if (Core.tv) 54.dp else 44.dp, Modifier.onGloballyPositioned { disc.value = it.boundsInRoot().center }, if (Core.tv) 93.dp else 70.dp, on)
        "NEXT" -> Tool("NEXT", 21.dp, BOX, { pal.ink(if (n?.next == true) 1f else 0.35f) }) { if (n != null) Core.press("next") }
        "FWD10" -> Tool("FWD10", 23.dp, BOX, off) { if (n != null) Core.press("skip:$by") }
        "SHUFFLE" -> Kept("SHUFFLE", Ui.shuffle)
        "REPEAT" -> Kept("REPEAT", Ui.repeat != "off", Ui.repeat == "one")
        // (its tag under it, in no more width than the time has: what's beside it stays where it is, whatever song comes)
        "TIME" -> {
            val from = if (Core.tv) 0.5f else if (classic()) 1f else 0f
            Layout({ Time(n) { held.floatValue }; n?.tag?.let { Tagged(it, Core.tv, Modifier.padding(top = 2.dp)) } }) { l, c ->
                val t = l[0].measure(c)
                val q = l.getOrNull(1)?.measure(Constraints())
                layout(t.width, t.height + (q?.height ?: 0)) { t.place(0, 0); q?.place(((t.width - q.width) * from).roundToInt(), t.height) }
            }
        }
        "SOUND" -> Sound()
        // (the lyrics a little sooner or later; its word goes where the line is narrow: the sound's button beside it stays)
        "SYNC" -> Row(verticalAlignment = Alignment.CenterVertically) { for (d in listOf(-1, 1)) {
            if (d > 0) {
                val by = "%.2f".format(java.util.Locale.ROOT, n?.sync ?: 0f)
                Layout({ for (t in listOf("Sync $by", by)) Caps(t, size = 11.sp) { pal.ink(0.75f) } }) { l, c ->
                    val rest = (if ("SOUND" in Lay.off) 40 else 64).dp.roundToPx() // (the +, and the sound's icon: 23, and one for the rounding)
                    val q = l[0].measure(Constraints()).takeIf { it.width + rest <= c.maxWidth } ?: l[1].measure(Constraints())
                    layout(q.width, q.height) { q.place(0, 0) }
                }
            }
            Box(Modifier.size(40.dp).ring(y = 8.dp, x = 8.dp).clip(ends).tap(deep = 0.12f) { Core.press("syncby:$d") }.drawBehind { val r = 10.dp.toPx(); if (glassy == 0) drawRoundRect(pal.ink(0.17f), center - Offset(r, r), Size(2 * r, 2 * r), CornerRadius(ends(2 * r)), Stroke(1.dp.toPx())) }, Alignment.Center) { if (glassy > 0) Spacer(Modifier.size(20.dp).bead()); Icon(if (d < 0) "MINUS" else "PLUS", 11.dp) { pal.ink(0.75f) } }
        } }
        // the head's: a page, or what opens over everything
        else -> Tool(if (id == "FULL" && Ui.full) "FULL_EXIT" else id, if (id == "EQ" || id == "FULL") 17.dp else 22.dp, 42.dp, { if (id == "SEARCH") pal.a else pal.ink }) {
            when (id) {
                "SEARCH", "LIBRARY" -> { Ui.open(id.lowercase()); up.to(0f) }
                "MIC" -> Core.press("voice")
                "FULL" -> Core.act?.full()
                else -> Ui.panel(id.lowercase()) // (together, cast, settings, eq)
            }
        }
    }
}

private val BOX get() = if (Core.tv) 38.dp else 44.dp // (a TV: all of the controls in one row)

/** (the song's controls on their plate: so much more room at its top, and half of it at its left, the cover clear of its round corner) */
val spare get() = if (Ui.look.plate && !Core.tv) 8.dp else 0.dp

// (taller by `by`, upwards, over what's above: what's beside it sits as it did)
private fun Modifier.higher(by: Dp) = layout { m, c ->
    val n = by.roundToPx()
    val q = m.measure(c.copy(minHeight = c.minHeight + n, maxHeight = if (c.hasBoundedHeight) c.maxHeight + n else c.maxHeight))
    layout(q.width, q.height - n) { q.place(0, -n) }
}

// The song's controls, as 1.6.5's: the timeline, and under it the parts in their three lines, or wherever the user has
// each. `flat` (Side by side: its cover and lyrics need the height): in two, the time and the sync beside the timeline;
// `old` (classic()): in two as well, play under the song's, its time over the sync at the right.
@Composable
private fun Foot(n: Now?, up: Lift, drag: Modifier, flat: Boolean, old: Boolean, has: (String) -> Boolean, part: @Composable (String) -> Unit, line: (Rect) -> Unit) {
    // (Redline's rev counter goes round the play button: Rust draws it)
    val den = Ui.ppp
    LaunchedEffect(den, skin) { if (skin == "Redline") snapshotFlow { disc.value }.collect { Core.nativeSend("disc", "${it.x / den} ${it.y / den}") } }
    val timeline: @Composable (Modifier) -> Unit = { m -> Box(m) {
        Dashes(n, { held.floatValue }, Modifier.fillMaxSize()) { 1f - looks(up) }
        Timeline(n != null, line) { held.floatValue = it }
    } }
    Column(Modifier.fillMaxWidth().padding(bottom = 4.dp)) {
        // (a TV: the timeline all across, and one row under it, as 1.6.5's: play, the song, its time over the sync, the sound and the volume)
        if (Core.tv) {
            timeline(Modifier.fillMaxWidth().height(38.dp).padding(horizontal = 16.dp))
            Row(Modifier.fillMaxWidth().height(100.dp).plate(6.dp).padding(horizontal = 12.dp), Arrangement.spacedBy(9.dp), Alignment.CenterVertically) {
                val off = Lay.off
                Arranged("play", Modifier.width(322.dp), has = has, part = part)
                Arranged("song", Modifier.weight(1f).padding(start = 9.dp), "NAME", { it != "COVER" && it != "VOLUME" && has(it) }, part)
                Column(horizontalAlignment = Alignment.CenterHorizontally) { for (id in listOf("TIME", "SYNC")) if (id !in off) part(id) }
                Row { for (id in listOf("SOUND", "VOLUME")) if (id !in off) part(id) }
            }
        } else if (old) {
            timeline(Modifier.fillMaxWidth().height(38.dp).padding(horizontal = 16.dp))
            Column(Modifier.fillMaxWidth().padding(top = 4.dp).plate(6.dp).then(drag).padding(start = 16.dp + spare / 2, end = 6.dp, top = spare)) {
                val off = Lay.off
                Row(Modifier.fillMaxWidth().height(46.dp), verticalAlignment = Alignment.CenterVertically) {
                    Arranged("song", Modifier.weight(1f), "NAME", { it != "VOLUME" && has(it) }, part)
                    Row(Modifier.width(150.dp), verticalAlignment = Alignment.CenterVertically) { for (id in listOf("VOLUME", "SOUND")) if (id !in off) part(id) }
                }
                Row(Modifier.fillMaxWidth().height(70.dp), verticalAlignment = Alignment.CenterVertically) {
                    Arranged("play", Modifier.offset((-10).dp), has = has, part = part)
                    Spacer(Modifier.weight(1f))
                    Column(horizontalAlignment = Alignment.End) {
                        if ("TIME" !in off) Box(Modifier.padding(end = 10.dp)) { part("TIME") }
                        if ("SYNC" !in off) part("SYNC")
                    }
                }
            }
        } else if (flat) {
            Row(Modifier.fillMaxWidth().height(38.dp).padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                val off = Lay.off
                if ("TIME" !in off) part("TIME")
                timeline(Modifier.weight(1f).fillMaxHeight().padding(horizontal = 14.dp))
                for (id in listOf("SOUND", "SYNC")) if (id !in off) part(id)
            }
            Row(Modifier.fillMaxWidth().height(74.dp).plate(6.dp).then(drag).padding(start = 16.dp + spare / 2, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Arranged("song", Modifier.weight(1.1f), "NAME", has, part)
                Spacer(Modifier.width(18.dp))
                Arranged("play", Modifier.weight(1f), has = has, part = part)
            }
        } else {
            timeline(Modifier.fillMaxWidth().height(38.dp).padding(horizontal = 16.dp))
            Spacer(Modifier.height(9.dp))
            // (each at a place of its own, or on its way there: always the same room. The lines as the app has them: one with
            // nothing left in it takes none, the song's as much as its letters need)
            val own by remember { derivedStateOf { Lay.edit || Lay.at.isNotEmpty() } }
            val there = { l: String -> own || Lay.of(l).any(has) }
            if (there("song") || there("play") || there("time")) Parts(false, Modifier.fillMaxWidth().then(if (own) Modifier.height(168.dp + spare) else Modifier).higher(3.dp), 6.dp, 3.dp + spare, drag, has, part) { Column {
                if (there("song")) Arranged("song", Modifier.fillMaxWidth().then(if (own || low()) Modifier.height(50.dp) else Modifier.heightIn(min = 50.dp)).padding(start = 16.dp + spare / 2, end = 8.dp), "NAME", has, part)
                if (there("play")) Arranged("play", Modifier.fillMaxWidth().padding(horizontal = 10.dp).height(80.dp), has = has, part = part)
                if (there("time")) Arranged("time", Modifier.fillMaxWidth().height(38.dp).padding(start = 16.dp + spare / 2, end = 4.dp + spare / 2), if ("SOUND" in Lay.off) "" else "SOUND", has, part)
            } }
        }
    }
}

// 360 sound, the Audio profile and Dream mode, a press from the song (pc/src/sounds.rs): what's on by its name, in the
// mood's colour. A TV's bar has no room for the word, nor has the middle between two others in a layout of one's own.
@Composable
private fun Sound() {
    val pal = LocalPal.current
    val on = Ui.snd.substringBefore(" | ")
    val col = { if (on.isNotEmpty()) pal.a else pal.ink(if (Core.tv) 0.85f else 0.75f) }
    if (Core.tv || Lay.at.isNotEmpty()) return Tool("HEADPHONES", 18.dp, 38.dp, col) { Core.press("sound") }
    Row(Modifier.height(38.dp).ring(y = 8.dp).tap { Core.press("sound") }.padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon("HEADPHONES", 15.dp, Modifier.whole(), col)
        Caps(on.ifEmpty { "Sound" }, Modifier.whole().padding(start = 7.dp), 11.sp, color = col)
    }
}
// (all of it or none: a narrow phone or large letters leave the icon, never a word cut short)
private fun Modifier.whole() = layout { m, c ->
    val q = m.measure(c.copy(maxWidth = Constraints.Infinity))
    val fits = q.width <= c.maxWidth
    layout(if (fits) q.width else 0, q.height) { if (fits) q.place(0, 0) }
}

// Where the song plays from | what its sound is (the computer's tag after its name; Settings › Quality tag): on this device in
// the mood's colour, nothing of the recording left out: that cell filled. `all`: where from in whole words, and its number
// however long (else only where the two are about as wide as the song's time). Its room opens as the first one comes, and
// stays while the next song's sound is looked for: it fades out and in there.
@Composable
private fun Tagged(t: Tag, all: Boolean, modifier: Modifier) {
    val pal = LocalPal.current
    val room = remember { Animatable(if (Ui.look.motion) 0f else 1f) }
    val show = remember { Animatable(0f) }
    LaunchedEffect(Unit) { room.animateTo(1f, tween(400)) }
    LaunchedEffect(t) {
        if (t.on || !Ui.look.motion) show.snapTo(if (t.on && !Ui.look.motion) 1f else 0f)
        show.animateTo(if (t.on) 1f else 0f, tween(if (t.on) 400 else 200))
    }
    val ink = { if (t.here) pal.a else pal.ink(0.62f) }
    val kind = if (t.num.isNotEmpty() && (all || t.short.length + t.kind.length + t.num.length < 11)) "${t.kind} ${t.num}" else t.kind
    val cell = Modifier.padding(horizontal = 6.dp)
    Row(Modifier.layout { m, c -> val q = m.measure(c); layout(q.width, (q.height * room.value).roundToInt()) { q.place(0, 0) } }.then(modifier).graphicsLayer { alpha = show.value }.drawBehind {
        val d = 1.dp.toPx()
        drawRoundRect(ink().let { it.copy(alpha = it.alpha * 0.58f) }, Offset(d / 2, d / 2), Size(size.width - d, size.height - d), CornerRadius(4 * d), Stroke(d))
    }.padding(vertical = 1.dp)) {
        Caps(if (all) t.src else t.short, cell, 8.sp, ls = 0.1f, color = ink)
        if (kind.isNotEmpty()) Caps(kind, Modifier.drawBehind {
            val d = 1.dp.toPx()
            val r = CornerRadius(4 * d)
            if (t.full) drawPath(Path().apply { addRoundRect(RoundRect(Rect(0f, -d, size.width, size.height + d), topRight = r, bottomRight = r)) }, ink())
            else drawLine(ink().let { it.copy(alpha = it.alpha * 0.58f) }, Offset(0f, 0f), Offset(0f, size.height), d)
        }.then(cell), 8.sp, ls = 0.1f) { if (t.full) lerp(pal.bg, Color.Black, 0.4f) else ink() }
    }
}

// (the song's time, by itself: a second gone by says two words anew, not all of the controls)
@Composable
private fun Time(n: Now?, held: () -> Float) = Row {
    val pal = LocalPal.current
    val own = LocalLifecycleOwner.current
    val now by produceState(0, n?.id, n?.playing) { own.repeatOnLifecycle(Lifecycle.State.STARTED) { while (true) { value = Ui.place().toInt(); delay(200) } } }
    val f = held()
    Txt(clock(if (f >= 0 && n != null) (f * n.dur).toInt() else now), mono(12.sp)) { if (held() >= 0) pal.a else pal.ink }
    Txt(" / ${clock(n?.dur?.toInt() ?: 0)}", mono(12.sp)) { pal.ink(0.45f) }
}

// (where the line of the song is drawn, by Rust in the look picked; held along, the song goes there)
@Composable
private fun Timeline(on: Boolean, place: (Rect) -> Unit, at: (Float) -> Unit) = Spacer(Modifier.fillMaxSize().onGloballyPositioned { place(it.boundsInRoot()) }.ring(8.dp).seeks(at).pointerInput(on) {
    if (on) awaitEachGesture {
        val d = awaitFirstDown(); d.consume()
        var f = (d.position.x / size.width).coerceIn(0f, 1f)
        at(f); Core.nativeSend("scrub", "$f")
        while (true) {
            val e = awaitPointerEvent().changes.firstOrNull { it.id == d.id } ?: break
            e.consume()
            if (!e.pressed) break
            val g = (e.position.x / size.width).coerceIn(0f, 1f)
            if (g != f) { f = g; at(f); Core.nativeSend("scrub", "$f") }
        }
        Core.press("seek:$f")
        at(-1f)
    }
})

// (a TV's left and right: ten seconds each — or as Skip has it —, further the longer they're held; there once they're let be)
@Composable
private fun Modifier.seeks(at: (Float) -> Unit): Modifier {
    if (!Core.tv) return this
    val scope = rememberCoroutineScope()
    val job = remember { arrayOfNulls<kotlinx.coroutines.Job>(1) }
    return spot(arrow = { x, _, held_ ->
        val n = Ui.now
        x != 0 && true.also {
            if (n != null && n.dur > 0f) {
                val f = ((if (held.floatValue >= 0f) held.floatValue else Ui.place() / n.dur) + x * n.jump * (1 + held_ / 10) / n.dur).coerceIn(0f, 1f)
                at(f); Core.nativeSend("scrub", "$f"); job[0]?.cancel()
                job[0] = scope.launch { delay(400); Core.press("seek:$f"); at(-1f) }
            }
        }
    }) {}
}

fun clock(s: Int) = if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%02d:%02d".format(s / 60, s % 60)
