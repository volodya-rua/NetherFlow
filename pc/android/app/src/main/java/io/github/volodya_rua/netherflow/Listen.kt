// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

// Voice search (the header's mic, Settings › Mic button): the phone's own speech recognition, as the Windows app uses
// Windows' own (voice.rs). Asked once for the microphone; what it hears goes back to the app ("voice"): ready, the
// voice's level, heard, then the words said — or why not, in the app's own words (no microphone, nothing heard, language).
object Listen {
    const val ASK = 41
    private var rec: SpeechRecognizer? = null
    private var waiting = false // (asked to listen while Android asks for the microphone)

    private fun say(s: String) = Core.nativeSend("voice", s)

    fun start(a: Activity) {
        if (a.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            waiting = true
            a.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), ASK)
            return
        }
        if (!SpeechRecognizer.isRecognitionAvailable(a)) return say("failed language")
        stop()
        val r = SpeechRecognizer.createSpeechRecognizer(a)
        rec = r
        r.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(p: Bundle?) = say("ready")
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(db: Float) = say("level ${((db + 2f) / 12f).coerceIn(0f, 1f)}") // (its -2…10 dB as 0–1)
            override fun onBufferReceived(b: ByteArray?) {}
            override fun onEndOfSpeech() = say("heard")
            override fun onError(e: Int) {
                say("failed " + when (e) {
                    SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> "nothing heard"
                    SpeechRecognizer.ERROR_AUDIO, SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "no microphone"
                    else -> "language"
                })
                stop()
            }
            override fun onResults(b: Bundle?) {
                val words = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
                say(if (words.isEmpty()) "failed nothing heard" else "said $words")
                stop()
            }
            override fun onPartialResults(b: Bundle?) {}
            override fun onEvent(t: Int, b: Bundle?) {}
        })
        r.startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1))
    }

    fun stop() {
        rec?.destroy()
        rec = null
    }

    // (Android's answer about the microphone: listening now if it was given, else why not)
    fun answered(a: Activity, granted: Boolean) {
        if (!waiting) return
        waiting = false
        if (granted) start(a) else say("failed no microphone")
    }
}
