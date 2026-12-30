// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.widget.RemoteViews
import org.json.JSONObject

// The song in the phone's own island, the pill round its camera or beside its clock. Most makers' take it from the player
// PlaybackService shows, by themselves (ALONE). Elsewhere it's a second, silent notification while a song plays; where the
// maker's own comes, never that too: the song would stand there twice.
// vivo's and iQOO's Origin Island: phones for China (Android 17) let their owner add an app — Settings › Player asks for that.
// Phones for the rest of the world take the song itself ("Big"): closed, the cover and bars that move; opened, the song with
// its buttons, the way vivo's page for apps describes it (dev.vivo.com.cn, documents 895 and 896). The phone says whether it
// takes it. Where it doesn't, and on every other phone, it's Android 16's Live Update ("Small"): a pill with the song's name.
object Isle {
    private const val ID = 3
    private const val CHANNEL = "island"
    private const val BIG = "island.big"
    private const val LOUD = "island.big2" // (as silent; vivo's newer system is said to leave out what's in a lesser channel)
    private const val TAG = "VIVO_SUPERX_TAG" // (vivo's own name for a card in its island)
    private const val PAUSED = 60_000L // (a paused song stays in it so long)
    private const val WAIT = 1900L // (vivo's own comes in that time, where it does)
    private const val GAP = 10_500L // (vivo's page: one change every ten seconds, what comes sooner may be dropped)
    private const val FULL = 300_100L // (and about ten in five minutes, by another app's notes: what's beyond is dropped, or refused)
    // (what vivo's island is asked with, the next where the phone says no: the name of what it's for — vivo's list has none for
    // music: the honest word all the same, then none —, and whether the opened card is NetherFlow's drawing, not vivo's)
    private val TRIES = listOf("MUSIC" to false, "" to false, "MUSIC" to true, "" to true)
    private val ALONE = setOf("xiaomi", "oppo", "oneplus", "realme", "honor", "samsung", "motorola", "huawei", "meizu", "infinix", "tecno", "itel")
    val vivo = Build.MANUFACTURER.equals("vivo", true) // (iQOO's too)
    private val abroad = "_EX_" in Build.DISPLAY // (its phones for the rest of the world say so)
    private val road = when {
        vivo && !abroad -> if (Build.VERSION.SDK_INT >= 37) "ask" else ""
        Build.VERSION.SDK_INT < 36 || Build.MANUFACTURER.lowercase(java.util.Locale.ROOT) in ALONE -> ""
        vivo -> "big"
        else -> "live"
    }
    @Volatile var test = "" // (a test build's `--es nfIsle live` or `big`: as on such a phone; `"big false"`: one that says no; `"big true off gone"`: takes the first, refuses the next without that word, drops all after; `none`: says nothing to that one)
    private fun says() = test.split(' ').let { if (it.size > 1) it[minOf(posts, it.size - 1)].takeIf { w -> w != "none" } else null }
    /** How the song gets there: "big", vivo's island itself; "live", the Live Update; "ask", its owner lets NetherFlow in; "", by itself or not at all. */
    fun way(c: Context) = if (Core.tv) "" else (if (test.isEmpty()) road else test.substringBefore(' ')).let { if (it == "big" && asked(c) >= TRIES.size) "live" else it }
    private fun ours(c: Context) = way(c).let { it == "big" || it == "live" }
    // (which one is wanted; "": none)
    private fun kind(c: Context) = when (Ui.look.isle) { "", "Off" -> ""; "Small" -> "Small"; else -> if (way(c) == "big") "Big" else "Small" }

    // (which of TRIES this phone has refused, a bit each, the one it's asked with now, and whether it has taken that: kept for its system version, another may answer otherwise)
    private var no = 0
    private var listed = false // (one of them stood only in its list)
    @Volatile private var nth = -1
    @Volatile private var taken = false
    private val KEY = "${Build.DISPLAY} ${TRIES.hashCode()}"
    private fun kept(c: Context) = c.getSharedPreferences("isle", 0)
    @Synchronized private fun asked(c: Context): Int {
        if (nth < 0) kept(c).run {
            taken = getBoolean("$KEY yes", false); no = getInt(KEY, 0)
            // (the phone counts those of the app that was ended too: their times, since the phone was started)
            sent += getString("sent", "")!!.split(' ').mapNotNull { it.toLongOrNull() }.filter { it <= SystemClock.elapsedRealtime() }
            node = getInt("node", 0) // (nor may a new card count less than one the phone remembers)
            nth = next(0)
        }
        return nth
    }
    private fun next(from: Int) = (from..TRIES.size).first { no shr it and 1 == 0 }

    @Volatile private var sight = false // (NetherFlow's on the screen)
    @Volatile private var away = false // (swiped away: not again till NetherFlow's been opened)
    private var left = 0L // (when it went out of sight)
    @Volatile private var up = true // (as the app starts: one an ended app left there goes with the first look)
    @Volatile private var said: List<Any?>? = null
    @Volatile private var ends = 0L // (when Android takes it away by itself)
    private var over = 0L // (and when the last paused one's minute is over)
    private val sent = ArrayDeque<Long>() // (when the phone was told, these five minutes)
    private fun age() = SystemClock.elapsedRealtime() - (sent.lastOrNull() ?: 0L) // (the last card's)
    private var once = false // (said again though nothing's new: the phone may have dropped the last)
    private var posts = 0
    private var words = "" // (the last one's second line)
    private var at = 0L // (and its time)
    private var was: Pair<String?, Int> = null to 0 // (the phone's word on its island before ours went out: it may be an old one, and name NetherFlow; and what was in it)
    private var node = 0 // (rises with a new song, with Play after a pause and after NetherFlow was opened: one swiped out of the island comes back with it)
    @Volatile private var fresh = false // (NetherFlow's been opened since the last word)
    private var till = 0L // (so long a pause isn't told)
    @Volatile private var shut = false // (NetherFlow's been opened: the phone tells no change meanwhile, that its card's open is an old word)
    private val again = Runnable { once = true; PlaybackService.running?.show() }
    private val look = Runnable { PlaybackService.running?.show() }

    fun seen(c: Context, on: Boolean) {
        if (!ours(c)) return
        sight = on; left = SystemClock.elapsedRealtime()
        if (on) { away = false; fresh = true; shut = true }
        // (the big one stays: the phone hides it itself while its app is open, and has it there again at once — but not one an ended app left, nor one no longer wanted)
        PlaybackService.work.post { if (said?.get(0) != "Big" || kind(c) != "Big") hide(c) }
        if (!on) PlaybackService.work.postDelayed({ if (!sight) PlaybackService.allowed(c) }, WAIT + 100)
    }

    /** It's gone, not by us: swiped away, or its time was over. `still`, a paused song's: its minute over, that word may come late (the phone held the app still), Play has put another there by now. (The big one before `heard` has had its looks: that sees to it.) */
    fun swiped(still: Boolean) {
        if (still && said?.get(3) == 2 && SystemClock.elapsedRealtime() >= over) return
        if (said?.get(0) != "Big" || taken || age() > 9500) { if (SystemClock.elapsedRealtime() < ends) away = true else up = false }
    }

    /** One of its buttons: its card's open, then (not under NetherFlow itself). */
    fun pressed(c: Context, act: String) { shut = sight; PlaybackService.running?.pressed(act) ?: hide(c) } // (none running: an ended app left it there)

    fun hide(c: Context) {
        if (!up) return
        up = false; said = null
        PlaybackService.work.removeCallbacks(again)
        c.getSystemService(NotificationManager::class.java).run { cancel(ID); cancel(TAG, ID) }
    }

    // (the phone's own has a song up: never both. Looked at again while this one plays: it may have been another player's, paused, and go)
    private fun room(c: Context): Boolean {
        if (!theirs(c)) return false
        hide(c)
        PlaybackService.work.run { removeCallbacks(look); if (PlaybackService.status == 2) postDelayed(look, 10_000) }
        return true
    }

    /** The song as it is now, `press` its buttons (PlaybackService.show, on its thread). */
    fun show(s: PlaybackService, press: List<Notification.Action>) {
        if (!ours(s)) return
        val p = PlaybackService
        val nm = s.getSystemService(NotificationManager::class.java)
        val k = kind(s)
        if (said != null && said?.get(0) != k) hide(s) // (the other one now)
        val big = k == "Big"
        val clock = SystemClock.elapsedRealtime()
        val stays = big && up && said != null
        if (k.isNotEmpty() && room(s)) return
        if (p.status == 0 || k.isEmpty() || away || p.status == 1 && (!up || said == null || said?.get(3) == 1 && clock >= ends) || !stays && (sight || clock - left < WAIT) || !nm.areNotificationsEnabled() ||
            if (big) off(nm) else Build.VERSION.SDK_INT >= 36 && !nm.canPostPromotedNotifications()) return hide(s)
        val now = if (big) listOf(k, p.title, p.artist, p.status, p.cover) else listOf(k, p.title, p.by, p.status, p.cover, p.told)
        val back = big && fresh && !sight && clock - left >= WAIT && there(s, s.packageName) == 0 // (swiped out of the island before NetherFlow was opened)
        if (back) node++
        if (!sight && clock - left >= WAIT) fresh = false
        if (p.status != 1) till = 0L
        if (up && now == said && !once && !back) return
        // (a song that starts over is paused in passing, one played out while the next is looked for, or till a friend's plays it: only a pause that stays is told)
        if (p.status == 1 && big && (p.waiting || !once)) {
            if (till == 0L) { val calm = if (p.rest < 1500) 2000L else 400L; till = clock + calm; p.work.postDelayed(look, calm + 50) }
            if (p.waiting || clock < till) return
        }
        var soon = false
        if (big) {
            p.work.removeCallbacks(again)
            while (sent.isNotEmpty() && clock - sent.first() >= FULL) sent.removeFirst()
            val last = GAP - clock + (sent.lastOrNull() ?: -GAP)
            // (songs passed by quickly in the app itself leave some for when it's out of sight)
            val most = if (sight) 5 else 10
            // (till the phone has taken one nothing comes too soon: one dropped for that would look like a no)
            val wait = if (sent.size >= most) FULL - clock + sent[sent.size - most] else if (!taken || sent.size >= 5) last else 0
            if (wait > GAP || wait > 0 && p.status == 1) hide(s) // (better none than the last song's, or one that plays on: the phone may hold a paused app still before it could be told)
            if (wait > 0) { p.work.postDelayed(again, wait); return }
            soon = last > 0
            if (soon) p.work.postDelayed(again, GAP + 50) // (what came too soon is said again when the phone's sure to listen)
            sent += clock
        }
        if (!up || said?.get(1) != now[1] || p.status == 2 && said?.get(3) != 2) node++
        if (big) kept(s).edit().putString("sent", sent.joinToString(" ")).putInt("node", node).apply()
        if (big && (!up || said == null)) was = state(s) to inside(s, 0)
        once = false; said = now
        // (Android's own clock takes it away, a sleeping phone's too: a paused song's after a minute; should the app be ended
        // meanwhile, a playing one's soon after the song would be over)
        // (the big one's at least twenty minutes: gone back in a song it would end before it, and blink)
        val stay = if (p.status == 1) PAUSED else (if (big) maxOf(p.rest, 1_200_000L) else p.rest) + PAUSED
        ends = clock + stay
        if (p.status == 1) over = ends
        val (scene, drawn) = TRIES[if (big) asked(s) else 0]
        // (seen on OriginOS 6 phones sold outside China: an ordinary channel, nothing forced; on OriginOS 7: only a high one, and forced)
        val force = drawn || Build.VERSION.SDK_INT >= 37
        val channel = if (!big) CHANNEL else if (force) LOUD else BIG
        nm.createNotificationChannel(if (!big) NotificationChannel(CHANNEL, "Song in the island", NotificationManager.IMPORTANCE_LOW)
            else NotificationChannel(channel, "Song in the big island", if (force) NotificationManager.IMPORTANCE_HIGH else NotificationManager.IMPORTANCE_DEFAULT).apply { setSound(null, null); enableVibration(false); setShowBadge(false) })
        posts++ // (that island draws itself anew only where its words changed, not for another picture: something unseen changes in them — a count, as some posts may never have got there)
        val name = p.title.ifBlank { "NetherFlow" }
        val by = if (big) p.artist.ifBlank { "NetherFlow" } + "\u200B".repeat(posts % 8) else p.by
        val b = Notification.Builder(s, channel)
            .setSmallIcon(R.drawable.ic_stat).setContentTitle(name).setContentText(by).setLargeIcon(p.cover)
            .setContentIntent(s.open).setDeleteIntent(tap(s, if (p.status == 1) "still" else null))
            .setOngoing(true).setOnlyAlertOnce(true).setShowWhen(false)
            .setGroup(channel) // (by itself: Android would put it and the player's under one heading)
            .setVisibility(if (vivo) Notification.VISIBILITY_PUBLIC else Notification.VISIBILITY_SECRET) // (a locked screen has the player itself)
            .setTimeoutAfter(stay)
            // (never both: asked for as Android's pill, it's that one, and vivo's words in it count for nothing)
            .addExtras(if (big) island(s, name, by, scene, drawn, force) else Bundle().apply { putBoolean("android.requestPromotedOngoing", true) })
        if (!big) {
            press.forEach { b.addAction(it) }
            if (Build.VERSION.SDK_INT >= 36) b.setShortCriticalText(short(p.title))
        }
        nm.cancel(if (big) null else TAG, ID) // (the other kind an ended app left there: never both)
        val nr = posts
        words = by; at = System.currentTimeMillis()
        if (!big || says() != "gone") nm.notify(if (big && says() != "off") TAG else null, ID, b.build())
        up = true
        if (big && !soon) { for (after in longArrayOf(1500, 4000, 9000)) p.work.postDelayed({ heard(s, nr, after) }, after) }
        // (a pause told too soon, and dropped or refused: none, for the same reason; played on by now, the next pause is news)
        else if (big && p.status == 1) p.work.postDelayed({
            if (nr == posts && up && mine(s).let { (new, old) -> new.none { it.tag == TAG } && (new.isNotEmpty() || old.isNotEmpty() || !shown(s)) }) { if (p.status == 1) hide(s) else once = true }
        }, 600) // (a phone may hold a paused app still three seconds on)
    }

    // (its owner switched it off in Android's settings: any of the three counts, till 1.6.11 the small one's was the only one)
    private fun off(nm: NotificationManager) = listOf(CHANNEL, BIG, LOUD).any { nm.getNotificationChannel(it)?.importance == NotificationManager.IMPORTANCE_NONE }

    // (ours in the phone's list: the last one sent, by its time or its words, and any before it)
    private fun mine(c: Context) = c.getSystemService(NotificationManager::class.java).activeNotifications.filter { it.id == ID }
        .partition { it.postTime >= at || "${it.notification.extras.getCharSequence(Notification.EXTRA_TEXT)}" == words }
    // (NetherFlow's in its island, and that's no old word)
    private fun shown(c: Context) = (there(c, c.packageName) ?: 0) > 0 && (state(c) != was.first || was.second == 0 && inside(c, 0) != 0)

    // What the phone made of the big one, the `nr`th (that one alone: the song's before it may still stand there): it's in its
    // island or its list; or it refused — it says so in the notification itself, its tag gone —, or dropped it. Then the next of
    // TRIES, as soon as it listens again, and at last the small one.
    private fun heard(c: Context, nr: Int, after: Long) {
        // (a look that comes late says nothing: the phone held the paused app still, and the card's time may be over)
        if (nr != posts || !up || away || said?.get(0) != "Big" || age() > after + 1000 || room(c)) return
        val nm = c.getSystemService(NotificationManager::class.java)
        val (new, old) = mine(c)
        val n = new.firstOrNull()
        if (n == null && after < 4000) return // (a busy phone isn't hurried)
        @Suppress("DEPRECATION") val word = "${n?.notification?.extras?.get("SUPERX_VALUE")}" // (not every phone hands it back)
        val shown = shown(c) // (with this one, unless that's refused, or gone and another there)
        var flat = false // (only in its list: the island's empty)
        if (if (n == null) shown && old.isEmpty() else n.tag == TAG && word != "false") {
            if (word == "true" || shown) {
                taken = true
                if (!kept(c).contains("$KEY yes")) kept(c).edit().putBoolean("$KEY yes", true).putInt(KEY, (1 shl nth) - 1).apply()
            } else if (after > 4000 && !taken && !sight && open(c)) { // (no word till the last look: where the island says nothing either, that's a yes)
                flat = inside(c, there(c, null) ?: 1) == 0
                taken = !flat && there(c, null) == null
            }
            if (!flat) return
        }
        if (!nm.areNotificationsEnabled() || off(nm)) return // (its owner's no, not the phone's)
        hide(c) // (the last song's with it)
        if (taken) { // (it has taken others)
            if (n != null) away = true // (its owner turned it off in the phone's settings, or this one was too many: not again till NetherFlow's been opened)
            else { sent.clear(); repeat(10) { sent += SystemClock.elapsedRealtime() }; again.run() } // (too many: again in five minutes)
            return
        }
        // (one that's only gone may have been swiped, an empty island hidden by what's in front: asked again at the app's next start — not where every one was dropped)
        if (flat) listed = true else if (n != null) no = no or (1 shl nth)
        nth = next(nth + 1)
        if (nth == TRIES.size && !listed && no == 0) no = (1 shl nth) - 1
        kept(c).edit().putInt(KEY, no).apply()
        android.util.Log.i("NetherFlow", "island: ${if (flat) "only in the list" else "refused"}, $nth of ${TRIES.size}")
        if (way(c) != "big") Phone.tell()
        again.run()
    }

    // (the phone's lit and unlocked: its island can be seen)
    private fun open(c: Context) = c.getSystemService(PowerManager::class.java).isInteractive && !c.getSystemService(KeyguardManager::class.java).isKeyguardLocked

    // (a tap on the island's own: told to IsleGone below — a locked screen sends such a word at once, and would hold back an opened app till it's unlocked)
    private fun tap(c: Context, act: String?): PendingIntent = PendingIntent.getBroadcast(c, 0, Intent(c, IsleGone::class.java).setAction(act), PendingIntent.FLAG_IMMUTABLE)

    // The song in the words vivo's and iQOO's island reads. `drawn`: the opened card is NetherFlow's own drawing, not vivo's plain one.
    private fun island(s: PlaybackService, name: String, by: String, scene: String, drawn: Boolean, force: Boolean): Bundle {
        val n = "notification.superx."; val i = "island.superx."
        val on = PlaybackService.status == 2
        val art = PlaybackService.cover ?: BitmapFactory.decodeResource(s.resources, R.drawable.logo)
        val cover = Icon.createWithBitmap(NowPlayingWidget.round(art))
        val base = Bundle().apply {
            putParcelable("${n}baseInfos.icon", cover)
            putCharSequence("${n}baseInfos.title", name)
            putCharSequence("${n}baseInfos.content", by)
            if (!drawn) { // (three pictures, each with a tap of its own: the most it takes)
                putInt("${n}baseInfos.subInfo", 4)
                putParcelableArrayList("${n}baseInfos.subImageList", ArrayList(listOf(R.drawable.ic_nf_prev, if (on) R.drawable.ic_nf_pause else R.drawable.ic_nf_play, R.drawable.ic_nf_next).map { glyph(s, it) }))
                putParcelableArrayList("${n}baseInfos.subInfoClickRespList", ArrayList(listOf("prev", "play", "next").map { tap(s, it) }))
            }
        }
        val land = JSONObject().put("mType", "app").put("isDeepLink", false).put("mPkgName", s.packageName).toString()
        return Bundle().apply {
            putInt("${n}operation", 0)
            putInt("${n}template", if (drawn) 7 else 4)
            putInt("${n}newNode", node)
            if (scene.isNotEmpty()) putString("${n}scene", scene)
            putInt("${n}displays", 0x111) // (the list, the locked screen, the island)
            putBoolean("${n}showNotify", false) // (refused, it isn't an ordinary notification instead: the player's is there already)
            putBoolean("${n}islandNotify", false)
            putBoolean("${n}sound", false)
            putBoolean("${n}dismissWhenKill", true)
            putBoolean("${n}disableInvertColor", true)
            putParcelable("${n}clickResp", s.open)
            putBundle("${n}baseInfos", base)
            putBundle("${n}shortInfos", Bundle().apply {
                putParcelable("${n}shortInfos.image", cover)
                putParcelable("${n}shortInfos.imageClickResp", s.open)
                putString("${n}shortInfos.describeShort", by)
                putString("${n}shortInfos.coreInfoShort", name)
            })
            putBundle("${n}capsule", Bundle().apply {
                putInt("${n}capsule.state", 1)
                putInt("${n}capsule.showTime", -1)
                putParcelable("${n}capsule.icon", cover)
                putParcelable("${n}capsule.clickResp", s.open)
                putString("${n}capsule.content", name)
            })
            putBundle("${n}island", Bundle().apply {
                putInt("${i}leftTemplate", 1)
                putBundle("${i}leftInfo", Bundle().apply { putParcelable("${i}leftInfo.icon", cover) })
                putInt("${i}rightTemplate", 1) // (bars that move with the sound)
                putBundle("${i}rightInfo", Bundle().apply {
                    putInt("${i}rightInfo.waveState", if (on) 1 else 0)
                    // (ALWAYS two colours: with one alone the phone's island falls over, and may stay away for hours)
                    putIntegerArrayList("${i}rightInfo.waveColor", arrayListOf(bright(Ui.look.a), bright(Ui.look.b)))
                })
                putInt("${i}showTime", -1)
                if (force) putBoolean("${i}forceShow", true)
                val opened = there(s, s.packageName) == 4
                if (!opened) shut = false
                if (opened && !shut) { // (one of its buttons was pressed. A new word would fold it; so it stays till a tap beside it)
                    putBoolean("${i}forceShowCard", true)
                    putInt("${i}forceShowCardInt", 1)
                    putBoolean("${i}collapseByOutsideClick", true)
                }
                putString("${i}landingInfo", land)
                putParcelable("${i}clickResp", s.open)
                if (drawn) putParcelable("${i}customTemplate", drawing(s, name, by, cover, on, false))
                else { putInt("${i}template", 4); putInt("${i}islandClick", 0); putBundle("${i}baseInfos", base) } // (a tap opens the card)
            })
            if (drawn) putParcelable("${n}customTemplate", drawing(s, name, by, cover, on, true))
            says()?.let { putString("SUPERX_VALUE", it) } // (a test's: said as such a phone says it)
        }
    }

    // (the opened card NetherFlow draws: the home screen widget's own cover, words and buttons)
    private fun drawing(s: PlaybackService, name: String, by: String, cover: Icon, on: Boolean, back: Boolean) = RemoteViews(s.packageName, R.layout.isle_card).apply {
        if (back) setInt(R.id.w_root, "setBackgroundResource", R.drawable.isle_bg) // (black: on a locked screen, which may be a light one; unseen in the island)
        setImageViewIcon(R.id.w_art, cover)
        setTextViewText(R.id.w_title, name)
        setTextViewText(R.id.w_sub, by)
        setImageViewResource(R.id.w_toggle, if (on) R.drawable.ic_nf_pause else R.drawable.ic_nf_play)
        setOnClickPendingIntent(R.id.w_root, s.open)
        for ((id, act) in listOf(R.id.w_prev to "prev", R.id.w_toggle to "play", R.id.w_next to "next")) setOnClickPendingIntent(id, tap(s, act))
    }

    // (a button's picture: white on a dark round, seen on a light card too)
    private fun glyph(c: Context, id: Int): Icon {
        val px = 144
        val b = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888); val v = Canvas(b)
        v.drawCircle(px / 2f, px / 2f, px / 2f, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF2E2E33.toInt() })
        c.getDrawable(id)!!.mutate().run { setBounds(30, 30, px - 30, px - 30); draw(v) }
        return Icon.createWithBitmap(b)
    }

    // (a colour of the mood's, light enough to be seen on the island's black)
    private fun bright(c: Int): Int {
        val v = intArrayOf(c shr 16 and 255, c shr 8 and 255, c and 255)
        val l = v[0] * .3f + v[1] * .59f + v[2] * .11f
        val up = ((120 - l) / (255 - l)).coerceAtLeast(0f)
        fun k(i: Int) = (v[i] + (255 - v[i]) * up).toInt()
        return android.graphics.Color.rgb(k(0), k(1), k(2))
    }

    // (what the phone said last of its island)
    private fun state(c: Context): String? = runCatching { Settings.Secure.getString(c.contentResolver, "island_state_json") }.getOrNull()
    // (how `who`, null: anybody, stands in it: 2 closed, 4 opened; 0 not there; null, it doesn't say)
    private fun there(c: Context, who: String?): Int? = runCatching {
        JSONObject(state(c)!!).run { if (who == null || optString("sourcePackageName") == who) optInt("islandBaseState") else 0 }
    }.getOrNull()
    // (whatever's in it now, in the same numbers; `or`, where the phone doesn't say)
    private fun inside(c: Context, or: Int) = runCatching { Settings.Secure.getInt(c.contentResolver, "current_island_state", or) }.getOrDefault(or)
    // (vivo's own island has a song up already: `there` is the last change it told, which may be long over; on a locked phone it may only be hidden)
    private fun theirs(c: Context) = (vivo || test.isNotEmpty()) && there(c, "com.vivo.musicwidgetmix").let { it == 2 || it == 4 } && !(open(c) && inside(c, 1) == 0)

    /** As much of a name as the pill holds: its first words, else the beginning of a long one. */
    private fun short(name: String): String {
        val t = name.trim()
        if (t.length <= 7) return t
        val cut = t.lastIndexOf(' ', 7)
        return if (cut >= 3) t.substring(0, cut) else t.substring(0, if (t[5].isHighSurrogate()) 5 else 6).trimEnd() + "…"
    }
}

/** The island's word: one of its buttons pressed (not the service: any app may start that one), or it's gone — its time over
 *  with the song still on (a station; one that's waited for): there again at once. */
class IsleGone : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        val act = i.action
        if (act != null && act != "still") Isle.pressed(c, act)
        else { PlaybackService.work.post { Isle.swiped(act != null) }; PlaybackService.allowed(c) }
    }
}
