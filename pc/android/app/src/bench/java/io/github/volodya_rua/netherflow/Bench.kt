// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.app.Activity
import android.app.Application
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import android.util.Log
import android.view.Choreographer
import android.view.FrameMetrics
import android.view.InputDevice
import android.view.MotionEvent
import android.view.Window
import android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
import java.io.File
import java.util.concurrent.CountDownLatch
import kotlin.concurrent.thread

// The app timing itself (the "bench" build alone): it scrolls, turns pages, opens panels and the player by itself, inside
// its own window, and says how long each of its pictures took. `args`: the program's words; `pin`: the cores it may use.
class Bench : Application(), Application.ActivityLifecycleCallbacks, Window.OnFrameMetricsAvailableListener {
    private val ui = Handler(Looper.getMainLooper())
    private val rows = ArrayList<LongArray>()
    private var began = false
    private var only = emptyList<String>()
    override fun onCreate() { super.onCreate(); registerActivityLifecycleCallbacks(this) }
    override fun onActivityPreCreated(a: Activity, b: Bundle?) {
        File(filesDir, "args.txt").writeText((a.intent.getStringExtra("args") ?: "--demo --mute --net 127.0.0.1:9").replace(' ', '\n').replace('%', ' '))
        a.intent.getStringExtra("pin")?.let { Runtime.getRuntime().exec(arrayOf("taskset", "-ap", it, "${Process.myPid()}")).waitFor().let { r -> say("pinned $it: $r") } }
    }
    override fun onActivityResumed(a: Activity) {
        if (began) return
        began = true
        a.window.addFlags(FLAG_KEEP_SCREEN_ON)
        a.window.addOnFrameMetricsAvailableListener(this, Handler(HandlerThread("mets").apply { start() }.looper))
        // (the main thread's own long jobs, besides its pictures: which, and how long)
        var at = 0L; var what = ""
        Looper.getMainLooper().setMessageLogging { s ->
            if (s.startsWith(">")) { at = System.nanoTime(); what = s }
            else { val ms = (System.nanoTime() - at) / 1e6; if (ms > 9 && "Choreographer" !in what) say("  main thread ${"%.0f".format(ms)} ms: ${what.drop(24).take(150)}") }
        }
        thread(name = "bench") { try { run(a) } catch (e: Throwable) { Log.e("NFBench", "failed", e) } }
    }
    override fun onFrameMetricsAvailable(w: Window, m: FrameMetrics, dropped: Int) {
        val ms = { k: Int -> m.getMetric(k) }
        val s = Build.VERSION.SDK_INT >= 31
        synchronized(rows) {
            rows += longArrayOf(ms(FrameMetrics.TOTAL_DURATION), ms(FrameMetrics.UNKNOWN_DELAY_DURATION), ms(FrameMetrics.INPUT_HANDLING_DURATION) + ms(FrameMetrics.ANIMATION_DURATION) + ms(FrameMetrics.LAYOUT_MEASURE_DURATION) + ms(FrameMetrics.DRAW_DURATION),
                ms(FrameMetrics.SYNC_DURATION) + ms(FrameMetrics.COMMAND_ISSUE_DURATION) + ms(FrameMetrics.SWAP_BUFFERS_DURATION), if (s) ms(FrameMetrics.GPU_DURATION) else 0, if (s) ms(FrameMetrics.DEADLINE) else 16_666_667, ms(FrameMetrics.INTENDED_VSYNC_TIMESTAMP))
        }
    }
    private fun say(s: String) { Log.i("NFBench", s) }

    private fun timed(name: String, f: () -> Unit) {
        if (only.isNotEmpty() && only.none { it == name }) return
        SystemClock.sleep(250)
        synchronized(rows) { rows.clear() }
        val t = SystemClock.elapsedRealtime()
        // (the screen's own speed as it goes: a phone lowers it by itself)
        val rates = java.util.TreeMap<Int, Int>(); var on = true
        val eye = thread { while (on) { val r = Core.act?.window?.decorView?.display?.refreshRate?.toInt() ?: 0; rates[r] = (rates[r] ?: 0) + 1; SystemClock.sleep(40) } }
        f()
        on = false; eye.join()
        val took = SystemClock.elapsedRealtime() - t
        val l = synchronized(rows) { rows.toList() }
        if (l.isEmpty()) return say("$name | no pictures in $took ms")
        val at = { k: Int, q: Double -> "%.1f".format(l.map { it[k] }.sorted()[((l.size - 1) * q).toInt()] / 1e6) }
        val late = l.count { it[0] > it[5] }
        // (the pictures missed: the times between two in a row, in the screen's own refreshes)
        val hz = Core.act?.window?.decorView?.display?.refreshRate ?: 60f
        val gaps = l.map { it[6] }.sorted().zipWithNext { a, b -> Math.round((b - a) / 1e9 * hz).toInt() }.filter { it in 2..30 }
        say("$name | ${l.size} in $took ms at ${"%.0f".format(hz)} Hz | late $late (${late * 100 / l.size} %) | missed ${gaps.sumOf { it - 1 }} worst ${gaps.maxOrNull() ?: 0} | all p50 ${at(0, .5)} p90 ${at(0, .9)} p99 ${at(0, .99)} max ${at(0, 1.0)} | screens ${at(2, .5)} ${at(2, .9)} ${at(2, .99)} | drawing ${at(3, .5)} ${at(3, .9)} ${at(3, .99)} | graphics ${at(4, .5)} ${at(4, .9)} ${at(4, .99)}")
        val steps = java.util.TreeMap<Long, Int>(); l.map { it[6] }.sorted().zipWithNext { a, b -> (b - a) / 1_000_000 }.forEach { val k = if (it > 60) 99 else (it + 2) / 4 * 4; steps[k] = (steps[k] ?: 0) + 1 }
        say("  $name, the screen at $rates Hz | due in ${at(5, .1)} ${at(5, .5)} ${at(5, .9)} ms | between two, ms: $steps")
        // (its slowest: all of it, waiting to begin, the screens, drawing, the graphics)
        say("  $name, slowest: " + l.sortedByDescending { it[0] }.take(6).joinToString(" | ") { r -> listOf(0, 1, 2, 3, 4).joinToString(" ") { "%.0f".format(r[it] / 1e6) } })
    }
    // (its own two pictures, the screens and the one behind them, looked at as it goes: is one of them ever empty?)
    private var dark = 0; private var looked = 0
    private fun back(v: android.view.View): android.view.SurfaceView? = v as? android.view.SurfaceView ?: (v as? android.view.ViewGroup)?.let { g -> (0 until g.childCount).firstNotNullOfOrNull { back(g.getChildAt(it)) } }
    private fun look(a: Activity) = ui.post {
        fun seen(what: String): (android.graphics.Bitmap) -> Unit = { b -> looked++; val p = IntArray(54 * 120); b.getPixels(p, 0, 54, 0, 0, 54, 120); if (p.none { it ushr 24 > 60 && it and 0xffffff != 0 }) { dark++; say("$what dark at ${SystemClock.elapsedRealtime()}") } }
        val b = android.graphics.Bitmap.createBitmap(54, 120, android.graphics.Bitmap.Config.ARGB_8888)
        val c = android.graphics.Bitmap.createBitmap(54, 120, android.graphics.Bitmap.Config.ARGB_8888)
        android.view.PixelCopy.request(a.window, b, { r -> if (r == 0) seen("screens")(b) }, ui)
        back(a.window.decorView)?.let { android.view.PixelCopy.request(it, c, { r -> if (r == 0) seen("backdrop")(c) else say("backdrop: no copy, $r") }, ui) }
    }
    private fun drag(a: Activity, x0: Float, y0: Float, x1: Float, y1: Float, ms: Long) {
        val done = CountDownLatch(1)
        ui.post {
            val t0 = SystemClock.uptimeMillis()
            fun ev(k: Int, x: Float, y: Float) { val e = MotionEvent.obtain(t0, SystemClock.uptimeMillis(), k, x, y, 0); e.source = InputDevice.SOURCE_TOUCHSCREEN; a.dispatchTouchEvent(e); e.recycle() }
            ev(MotionEvent.ACTION_DOWN, x0, y0)
            val c = Choreographer.getInstance()
            c.postFrameCallback(object : Choreographer.FrameCallback {
                override fun doFrame(n: Long) {
                    val k = ((SystemClock.uptimeMillis() - t0) / ms.toFloat()).coerceAtMost(1f)
                    ev(MotionEvent.ACTION_MOVE, x0 + (x1 - x0) * k, y0 + (y1 - y0) * k)
                    if (k < 1f) c.postFrameCallback(this) else { ev(MotionEvent.ACTION_UP, x1, y1); done.countDown() }
                }
            })
        }
        done.await()
    }
    private fun press(word: String, wait: Long) { ui.post { if (word.startsWith("tab:")) Ui.open(word.drop(4)) else Core.press(word) }; SystemClock.sleep(wait) }

    private fun run(a: Activity) {
        only = a.intent.getStringExtra("only")?.split(',') ?: emptyList()
        while (Ui.intro || Ui.pages.isEmpty()) SystemClock.sleep(100)
        SystemClock.sleep(1500)
        a.intent.getStringExtra("press")?.split(',')?.forEach { press(it.replace('%', ' '), 700) }
        val w = a.window.decorView.width.toFloat(); val h = a.window.decorView.height.toFloat()
        fun flings(n: Int) = repeat(n) { i -> drag(a, w * .5f, if (i / 2 % 2 == 0) h * .72f else h * .4f, w * .5f, if (i / 2 % 2 == 0) h * .34f else h * .74f, 130); SystemClock.sleep(650) }
        for (round in 1..(a.intent.getStringExtra("rounds")?.toInt() ?: 1)) {
            say("--- round $round")
            if (only.isEmpty() || "eyes" in only) {
                dark = 0; looked = 0
                var on = true
                val t = thread { while (on) { look(a); SystemClock.sleep(50) } }
                for (x in listOf("tab:library", "tab:home", "settings", "shut", "moods", "shut")) press(x, 700)
                ui.post { Ui.asked++ }; SystemClock.sleep(900); drag(a, w * .5f, h * .3f, w * .5f, h * .8f, 200); SystemClock.sleep(700)
                on = false; t.join(); SystemClock.sleep(200)
                say("eyes | empty pictures $dark of $looked")
            }
            timed("still") { SystemClock.sleep(3000) }
            timed("pages") { for (t in listOf("library", "home", "explore", "home", "search", "library", "home")) press("tab:$t", 700) }
            press("tab:library", 900)
            timed("scroll library") { flings(8) }
            press("tab:home", 900)
            timed("panel") { repeat(3) { press("settings", 900); press("shut", 700) } }
            press("settings", 1000)
            timed("slide panel") { repeat(8) { drag(a, w * .8f, h * .4f, w * .25f, h * .4f, 130); SystemClock.sleep(650) } }
            timed("slide back") { repeat(8) { drag(a, w * .25f, h * .4f, w * .8f, h * .4f, 130); SystemClock.sleep(650) } }
            press("shut", 900)
            // (pressed up and pulled down; then from a page's foot, by a finger)
            timed("player") { repeat(2) { ui.post { Ui.asked++ }; SystemClock.sleep(900); drag(a, w * .5f, h * .3f, w * .5f, h * .8f, 200); SystemClock.sleep(700) } }
            press("tab:library", 900)
            timed("lift") { repeat(3) { drag(a, w * .4f, h * .935f, w * .4f, h * .6f, 260); SystemClock.sleep(700); drag(a, w * .5f, h * .3f, w * .5f, h * .8f, 260); SystemClock.sleep(700) } }
            press("tab:home", 900)
            ui.post { Ui.asked++ }
            timed("song page") { SystemClock.sleep(3000) }
            drag(a, w * .5f, h * .3f, w * .5f, h * .8f, 200)
            SystemClock.sleep(900)
        }
        say("DONE")
    }
    override fun onActivityCreated(a: Activity, b: Bundle?) {}
    override fun onActivityStarted(a: Activity) {}
    override fun onActivityPaused(a: Activity) {}
    override fun onActivityStopped(a: Activity) {}
    override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
    override fun onActivityDestroyed(a: Activity) {}
}
