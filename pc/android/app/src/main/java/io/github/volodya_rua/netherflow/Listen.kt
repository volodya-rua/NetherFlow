// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.util.Log

// Voice search (the header's mic, Settings › Mic button): the phone's own speech recognition, as the Windows app uses
// Windows' own (voice.rs). Asked once for the microphone; what it hears goes back to the app ("voice"): ready, the
// voice's level, heard, then the words said — or why not, in the app's own words (voice.rs, unheard).
object Listen {
    const val ASK = 41
    private var rec: SpeechRecognizer? = null
    val on get() = rec != null
    private var waiting = false // (asked to listen while Android asks for the microphone)
    private var lang = "" // (what it listens for: "" the phone's own language)
    private var tries = 0 // (goes more than the first)
    private val main = Handler(Looper.getMainLooper())
    private val silent = Runnable { fail("nothing heard") } // (a recogniser that has stopped saying anything at all)

    private fun say(s: String) = Core.nativeSend("voice", s)
    private fun fail(why: String) { stop(); say("failed $why") }

    fun start(a: Activity) {
        stop()
        if (a.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            waiting = true
            a.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), ASK)
            return
        }
        lang = ""
        tries = 0
        open(a)
    }

    // (Android 8–11 throw where no speech app is picked: it was never bound)
    private fun letGo() { try { rec?.destroy() } catch (e: IllegalArgumentException) { Log.i("NetherFlow", "speech: $e") }; rec = null }

    private fun open(a: Activity) {
        letGo()
        val r = if (SpeechRecognizer.isRecognitionAvailable(a)) SpeechRecognizer.createSpeechRecognizer(a)
            else if (Build.VERSION.SDK_INT >= 31 && SpeechRecognizer.isOnDeviceRecognitionAvailable(a)) SpeechRecognizer.createOnDeviceSpeechRecognizer(a)
            else return fail("none")
        rec = r
        // (what one already let go still says is nobody's)
        fun on(f: () -> Unit) { if (rec === r) { main.removeCallbacks(silent); main.postDelayed(silent, 12_000); f() } }
        on {}
        r.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(p: Bundle?) = on { say("ready") }
            override fun onBeginningOfSpeech() = on {}
            override fun onRmsChanged(db: Float) = on { say("level ${((db + 2f) / 12f).coerceIn(0f, 1f)}") } // (its -2…10 dB as 0–1)
            override fun onBufferReceived(b: ByteArray?) {}
            override fun onEndOfSpeech() = on { say("heard") }
            override fun onError(e: Int) = on {
                Log.i("NetherFlow", "speech error $e")
                val why = when (e) {
                    SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> "nothing heard"
                    SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT, SpeechRecognizer.ERROR_SERVER -> "network"
                    SpeechRecognizer.ERROR_AUDIO -> "in use"
                    SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "service" // (NetherFlow has it: the speech app hasn't)
                    12, 13 -> "language" // (ERROR_LANGUAGE_NOT_SUPPORTED, _UNAVAILABLE: from Android 12)
                    SpeechRecognizer.ERROR_CLIENT -> if (Build.VERSION.SDK_INT < 31 && Settings.Secure.getString(a.contentResolver, "voice_recognition_service").isNullOrEmpty()) "none" else "busy"
                    else -> "busy" // (busy, its service gone; 10: too many asked, a no that's kept to)
                }
                // (busy, or without the phone's language: one more go by itself, a moment later — in English, as the words it does. Its
                // service gone, 11, as it is for a moment after the last sentence: found anew, twice at most)
                if (tries < (if (e == 11) 2 else 1) && e != 10 && (why == "busy" || why == "language")) {
                    if (why == "language") lang = "en-US"
                    main.postDelayed({ if (rec === r) { if (e == 11 || e == SpeechRecognizer.ERROR_CLIENT) open(a) else listen(r) } }, 400L * ++tries)
                } else fail(why)
            }
            override fun onResults(b: Bundle?) = on {
                val words = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
                if (words.isEmpty()) fail("nothing heard") else { stop(); say("said $words") }
            }
            override fun onPartialResults(b: Bundle?) {}
            override fun onEvent(t: Int, b: Bundle?) {}
        })
        listen(r)
    }

    private fun listen(r: SpeechRecognizer) {
        val i = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
        if (lang.isNotEmpty()) i.putExtra(RecognizerIntent.EXTRA_LANGUAGE, lang)
        r.startListening(i)
    }

    /// The app left while it listens: the microphone let go, the song carries on.
    fun left() { if (rec != null) fail("stopped") }

    fun stop() {
        waiting = false
        main.removeCallbacks(silent)
        letGo()
    }

    // (Android's answer about the microphone: listening now if it was given, else why not)
    fun answered(a: Activity, granted: Boolean) {
        if (!waiting) return
        waiting = false
        if (granted) start(a) else say("failed no microphone")
    }
}
