// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.content.Intent
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.RecognitionService
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.util.Log

// A phone's speech recognition, pretended (the debug build's alone): what it does is what the test says by
// `adb shell setprop debug.nf.voice "<how>"` — "said <words>", "error <number>", "error <number> once" (the next time:
// "next song"), "listens" (for ever, the voice's level coming), "dead" (not a word after it began). It takes the sound
// while it listens, as Google's does, and never opens the microphone. Picked by `adb shell settings put secure voice_recognition_service <app>/<this>`.
class Pretend : RecognitionService() {
    private val main = Handler(Looper.getMainLooper())
    private var failed = false
    private val sound by lazy { getSystemService(AudioManager::class.java) }
    private val taken = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_EXCLUSIVE).build()
    private fun over() { main.removeCallbacksAndMessages(null); sound.abandonAudioFocusRequest(taken) }

    override fun onStartListening(i: Intent, cb: Callback) {
        val how = Runtime.getRuntime().exec(arrayOf("getprop", "debug.nf.voice")).inputStream.bufferedReader().readText().trim()
        Log.i("NetherFlow", "pretend speech: listening | $how | language ${i.getStringExtra(RecognizerIntent.EXTRA_LANGUAGE)}")
        over()
        if (how.startsWith("error")) {
            if (!(how.endsWith("once") && failed)) { failed = true; return cb.error(how.split(" ")[1].toInt()) }
            failed = false
        }
        sound.requestAudioFocus(taken)
        cb.readyForSpeech(Bundle())
        if (how == "dead") return
        fun level(n: Int) {
            cb.rmsChanged((n % 5) * 2f)
            if (how == "listens" || n < 8) return Unit.also { main.postDelayed({ level(n + 1) }, 150) }
            cb.endOfSpeech()
            main.postDelayed(::over, 400) // (the sound given back a moment after the words)
            cb.results(Bundle().apply { putStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION, arrayListOf(if (how.startsWith("said")) how.drop(5) else "next song")) })
        }
        cb.beginningOfSpeech()
        level(0)
    }

    override fun onStopListening(cb: Callback) {}
    override fun onCancel(cb: Callback) {
        over()
        Log.i("NetherFlow", "pretend speech: let go")
    }
}
