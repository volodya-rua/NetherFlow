// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.os.SystemClock
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import org.json.JSONArray
import org.json.JSONObject

// What Rust says the screens show (pc/src/phone.rs has the words), as the screens read it.
@Immutable data class Item(
    val id: String, val t: String, val s: String, val x: String, val a: String, val icon: String, val art: String, val arts: List<String>, val round: Boolean,
    val on: Boolean, val switch: Boolean, val go: String, val menu: String, val drop: String, val bad: Boolean, val main: Boolean, val off: Boolean, val next: Boolean,
    val c: List<Int>, val v: String, val num: Float, val look: Int, val n: String, val ghost: Boolean, val liked: Boolean, val heard: Float)

@Immutable data class Block(
    val k: String, val t: String, val s: String, val x: String, val over: String, val style: String, val id: String, val v: String, val hint: String, val go: String, val say: String,
    val mic: String, val live: Boolean, val focus: Boolean, val lines: Int, val icon: String, val art: String, val arts: List<String>, val round: Boolean, val cur: String, val opts: List<String>,
    val from: Float, val to: Float, val step: Float, val unit: String, val num: Float, val at: Int, val move: String, val items: List<Item>, val n: Int, val bits: String, val small: Boolean, val note: String)

@Immutable data class Page(
    val key: String, val tab: String, val back: Boolean, val t: String, val s: String, val kind: String, val full: Boolean, val deep: Boolean, val box: Boolean, val art: String, val blocks: List<Block>, val must: Boolean, val by: Boolean, val bar: Boolean, val find: String, val tabs: Boolean, val at: String,
    val ways: List<Item>, val word: String, val line: String) // (on a page's field: what Settings can be; the word on it, and the line under that — Spread.kt)

/** Where what plays comes from — in words, and shorter —, its sound's kind and number, on this device or not, nothing of the recording left out; `on`: this song's, not the last one's, its room kept (plays.rs). */
@Immutable data class Tag(val src: String, val short: String, val kind: String, val num: String, val here: Boolean, val full: Boolean, val on: Boolean)

@Immutable data class Now(
    val id: String, val t: String, val a: String, val al: String, val art: String, val playing: Boolean, val dur: Float, val wait: Boolean, val say: String, val liked: Boolean, val off: Boolean,
    val shuffle: Boolean, val repeat: String, val next: Boolean, val from: String, val view: String, val sing: Boolean, val talk: Boolean, val menu: String, val carry: Boolean, val artist: String, val sync: Float, val jump: Int, val hide: Int, val hold: Boolean, val tag: Tag?) {
    /** What the play button says: Pause too while a song waits to be tried again, and would start by itself. */
    val pause get() = playing || hold
}

/** `c`: Customize's choices these screens draw, by their keys (phone.rs's look, knobs.rs's knob_look): read once, as the look comes. */
@Immutable data class Look(val bg: Int = 0x0b0b10, val a: Int = 0xffffff, val b: Int = 0x8a8aff, val ink: Int = 0xffffff, val name: String = "", val motion: Boolean = true, val mood: String = "", val app: String = "NetherFlow", val skin: String = "", val badge: String = "", val mk: Float = 1f, val faces: List<String> = emptyList(), val mic: Boolean = false, val size: Float = 1f, val side: Boolean = false, val plate: Boolean = false, val ruler: Boolean = true, val frosted: Boolean = false, val bar: Boolean = false, val old: Boolean = false, val isle: String = "", val twice: Boolean = false, val glass: Int = 0, val c: Map<String, String> = emptyMap())
@Immutable data class Toast(val t: String, val n: String)

private fun JSONObject.s(k: String) = if (isNull(k)) "" else optString(k)
private fun JSONObject.f(k: String) = optDouble(k, 0.0).toFloat()
private fun <T> JSONArray?.map(f: (JSONArray, Int) -> T): List<T> = if (this == null) emptyList() else List(length()) { f(this, it) }
private fun JSONArray?.strings() = map { a, i -> a.optString(i) }
private fun JSONArray?.items() = map { a, i -> item(a.getJSONObject(i)) }

private fun item(o: JSONObject) = Item(
    o.s("id"), o.s("t"), o.s("s"), o.s("x"), o.s("a"), o.s("icon"), o.s("art"), o.optJSONArray("arts").strings(), o.optBoolean("round"),
    o.optBoolean("on"), o.has("on"), o.s("do"), o.s("menu"), o.s("drop"), o.optBoolean("bad"), o.optBoolean("main"), o.optBoolean("off"), o.optBoolean("go"),
    o.optJSONArray("c").map { a, i -> a.optInt(i) }, o.s("v"), o.f("v"), o.optInt("look"), o.s("n"), o.optBoolean("ghost"), o.optBoolean("liked"), o.f("p"))

private fun block(o: JSONObject) = Block(
    o.s("k"), o.s("t"), o.s("s"), o.s("x"), o.s("over"), o.s("style"), o.s("id"), o.s("v"), o.s("hint"), o.s("do"), o.s("go"),
    o.s("mic"), o.optBoolean("live"), o.optBoolean("focus"), o.optInt("lines", 1), o.s("icon"), o.s("art"), o.optJSONArray("arts").strings(), o.optBoolean("round"), o.s("cur"), o.optJSONArray("opts").strings(),
    o.f("from"), o.f("to"), o.f("step"), o.s("unit"), o.f("v"), o.optInt("at"), o.s("move"), (o.optJSONArray("items") ?: o.optJSONArray("rows") ?: o.optJSONArray("btns") ?: o.optJSONArray("bands")).items(), o.optInt("n"), o.s("bits"), o.optBoolean("small"), o.s("note"))

fun made(page: String) = page(JSONObject(page))
private fun page(o: JSONObject) = Page(
    o.s("key"), o.s("tab"), o.optBoolean("back"), o.s("t"), o.s("s"), o.s("kind"), o.optBoolean("full"), o.optBoolean("deep"), o.optBoolean("box"), o.s("art"),
    o.optJSONArray("blocks").map { a, i -> block(a.getJSONObject(i)) }, o.optBoolean("must"), o.optBoolean("by"), o.optBoolean("bar"), o.s("find"), o.optBoolean("tabs"), o.s("at"),
    o.optJSONArray("ways").items(), o.s("word"), o.s("line"))

object Ui {
    var look by mutableStateOf(Look())
    var now by mutableStateOf<Now?>(null)
    val pages = mutableStateMapOf<String, Page>()
    var page by mutableStateOf("") // (the one open: its key)
    var tab by mutableStateOf("home")
    private val lastOf = HashMap<String, String>() // (each tab's page last open, shown at once when it's gone back to)
    private val order = ArrayDeque<String>()
    var sheet by mutableStateOf<Page?>(null)
    private val sheets = java.util.concurrent.ConcurrentHashMap<String, Page>() // (each panel as it last was)
    var toast by mutableStateOf<Toast?>(null)
    val marks = mutableStateMapOf<String, String>() // (whether songs have lyrics, by their ids: synced, plain, none)
    var asked by mutableIntStateOf(0) // (the player asked up)
    var low by mutableIntStateOf(0) // (… and down: a page a link opened with the app, or shared to it, shows)
    var foot by mutableIntStateOf(0) // (how tall the song's controls are, along the foot of a phone held upright; 0: none there)
    var covers by mutableIntStateOf(0) // (the covers that didn't come asked for once more: Images.again)
    var drawn by mutableStateOf(false) // (the first picture behind the screens is there)
    var intro by mutableStateOf(true)
    /** How much larger the head and the song's controls come: Interface size, as far as all of their buttons still fit. */
    fun front(w: Int, h: Int) = minOf(look.size, maxOf(1f, (if (w > h) w / 2.6f else w.toFloat()) / ppp / 360f))
    var ppp = 1f // (the phone's own pixels a point: what Rust counts in, whatever Settings › Interface size makes of the screens')
    var loud by mutableFloatStateOf(1f) // (the volume: 1 is 100 %, up to 3)
    var shuffle by mutableStateOf(false)
    var repeat by mutableStateOf("off")
    var snd by mutableStateOf("") // (what's on of the sound button's: "Orbit | Focus")
    var cast = false // (the song plays on a TV or a speaker)
    private var sent = 0f to 0L // (the last volume pressed, and when: Rust's late word of one before it isn't taken — it jumped back)
    fun louder(v: Float) { loud = v; sent = v to SystemClock.elapsedRealtime(); Core.press("vol:%.5f".format(java.util.Locale.ROOT, v)) }
    /** The volume's number, 0 … 300, for its strength (volume.rs num), and back: every step the same change in loudness —
     *  0.6 dB a step to 100 (0 silent), past it the booster's 9.5 dB in 200 even steps. */
    fun num(v: Float) = if (v <= 0f) 0f else if (v <= 1f) (100f + kotlin.math.log10(v) / 0.03f).coerceAtLeast(0f) else 100f + 200f * kotlin.math.ln(v) / kotlin.math.ln(3f)
    fun strength(n: Float) = n.coerceIn(0f, 300f).let { if (it <= 0f) 0f else if (it <= 100f) Math.pow(10.0, (it - 100.0) * 0.03).toFloat() else Math.pow(3.0, (it - 100.0) / 200.0).toFloat() }
    /** The whole number shown for a strength (0 only for silence). */
    fun shown(v: Float) = if (v <= 0f) 0f else Math.round(num(v)).coerceAtLeast(1).toFloat()
    var full by mutableStateOf(false) // (the whole screen: the phone's own bars away)
    var bars by mutableStateOf<Pair<Any, Boolean>?>(null) // (the phone's clock and battery over a page's own colour: dark, or light; whose — Spread.kt)
    var whole by mutableStateOf<Boolean?>(null) // (that colour over the whole screen, the phone's buttons on it too: dark, or light)
    var small by mutableStateOf(false) // (a window with no room for a magazine's page, beside another app: the cards)
    var finger = Offset.Unspecified // (where the last finger came down: a panel opens from there)
    private var at = 0f to 0L // (the song's place, and when it was there)

    /** Where the song is, in seconds. */
    fun place(): Float {
        val n = now ?: return 0f
        val t = at.first + if (n.playing && !n.wait) (SystemClock.elapsedRealtime() - at.second) / 1000f else 0f
        return if (n.dur > 0) t.coerceIn(0f, n.dur) else t.coerceAtLeast(0f)
    }

    /** A tab pressed: its page as it was, at once — Rust's word of it comes a moment later. */
    fun open(t: String) {
        lastOf[t]?.takeIf { t != tab && it in pages }?.let { page = it; tab = t }
        Core.press("tab:$t")
    }

    fun last(k: String) = sheets[k]
    @Volatile private var said = 0 // (Rust's words of a panel, counted)

    /** A panel asked for: as it was, in the very next picture — Rust's word of it comes a moment later. */
    fun panel(w: String) {
        if (sheet == null) sheets[w]?.let { sheet = if (it.at.isEmpty()) it else it.copy(at = ""); val n = said; Core.main.postDelayed({ if (said == n) sheet = null }, 1500) } // (no word of it: nothing was opened)
        Core.press(w)
    }

    fun take(kind: String, data: String) {
        val o = if (data == "null") null else try { JSONObject(data) } catch (e: Exception) { android.util.Log.w("NetherFlow", "$kind: $e"); return }
        when (kind) {
            "theme" -> o?.let { val l = Look(it.optInt("bg"), it.optInt("a"), it.optInt("b"), it.optInt("ink"), it.s("name"), it.optBoolean("motion", true), it.s("mood"), it.s("app"), it.s("skin"), it.s("badge"), it.f("mk"), it.optJSONArray("faces")?.let { l -> List(l.length()) { i -> l.optString(i) } } ?: emptyList(), it.optBoolean("mic"), it.optDouble("size", 1.0).toFloat(), it.optBoolean("side"), it.optBoolean("plate"), it.optBoolean("ruler", true), it.optBoolean("frosted"), it.optBoolean("bar"), it.optBoolean("old"), it.s("isle"), it.optBoolean("twice"), it.optInt("glass"), it.optJSONObject("c")?.let { m -> m.keys().asSequence().associateWith { k -> m.optString(k) } } ?: emptyMap()); Core.main.post { look = l } }
            "now" -> {
                val when_ = SystemClock.elapsedRealtime()
                val n = o?.takeIf { it.has("id") }?.let {
                    Now(it.s("id"), it.s("t"), it.s("a"), it.s("al"), it.s("art"), it.optBoolean("playing"), it.f("dur"), it.optBoolean("wait"), it.s("say"), it.optBoolean("liked"), it.optBoolean("off"),
                        it.optBoolean("shuffle"), it.s("repeat"), it.optBoolean("next"), it.s("from"), it.s("view"), it.optBoolean("sing"), it.optBoolean("talk"), it.s("menu"), it.optBoolean("carry"), it.s("artist"), it.f("sync"), it.optInt("jump", 10), it.optInt("hide"), it.optBoolean("hold"),
                        it.optJSONArray("tag")?.let { a -> Tag(a.optString(0), a.optString(1), a.optString(2), a.optString(3), a.optBoolean(4), a.optBoolean(5), a.optBoolean(6)) })
                }
                val p = o?.f("at") ?: 0f
                val v = o?.takeIf { it.has("vol") }?.f("vol")
                Core.main.post {
                    at = p to when_; now = n; if (v != null && (kotlin.math.abs(v - sent.first) < 1e-4f || SystemClock.elapsedRealtime() - sent.second > 1000)) loud = v
                    if (o != null) { shuffle = o.optBoolean("shuffle"); repeat = o.s("repeat"); cast = o.optBoolean("cast"); snd = o.s("snd") }
                }
            }
            "page" -> o?.let { val p = page(it); Core.main.post { put(p) } }
            // (the same again: the same one, nothing made anew)
            "sheet" -> { said++; val p = o?.let(::page)?.let { p -> sheets[p.key]?.takeIf { it == p } ?: p.also { if (it.full && !it.deep) sheets[it.key] = it } }; Core.main.post { sheet = p } }
            // (the lines' own order; while it is edited here, here has it first)
            "lay" -> { val k = o?.let { j -> j.keys().asSequence().associateWith { j.optJSONArray(it).strings() } } ?: emptyMap(); Core.main.post { if (!Lay.edit) Lay.kept = k } }
            "ahead" -> o?.let { val p = page(it); sheets.putIfAbsent(p.key, p) }
            "toast" -> o?.let { val t = Toast(it.s("t"), it.s("n")); Core.main.post { toast = t } }
            "marks" -> o?.let { val l = it.keys().asSequence().associateWith(it::getString); Core.main.post { for ((k, v) in l) if (marks[k] != v) marks[k] = v } }
        }
    }

    private fun put(p: Page) {
        pages[p.key] = p
        order.remove(p.key); order.addLast(p.key)
        while (order.size > 16) order.removeFirst().let { if (it != page) pages.remove(it) }
        page = p.key
        if (p.tab.isNotEmpty()) { tab = p.tab; lastOf[p.tab] = p.key }
    }
}
