// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaMetadataRetriever
import android.media.MediaMuxer
import java.nio.ByteBuffer

// A story's video, by the phone's own encoders (as Windows' are by Media Foundation: story/mf.rs): its pictures (I420,
// BT.709) as H.264, its sound (16-bit stereo) as AAC, into an MP4. Driven from story/droid.rs, one video at a time, all
// from one thread; anything wrong is thrown, and comes back there as why.
object StoryVideo {
    private var mux: MediaMuxer? = null
    private var running = false
    private var w = 0
    private var h = 0
    private var rate = 48000

    private class Track(val c: MediaCodec) {
        var at = -1 // (its track in the file, once its format's known)
        var ended = false
        val info = MediaCodec.BufferInfo()
        val held = ArrayList<Pair<ByteArray, MediaCodec.BufferInfo>>() // (made before the file could start: both formats first)
    }
    private var pic: Track? = null
    private var snd: Track? = null

    fun open(path: String, w: Int, h: Int, fps: Int, bits: Int, rate: Int) {
        close()
        this.w = w
        this.h = h
        this.rate = rate
        mux = MediaMuxer(path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
        pic = start(MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, w, h).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
            setInteger(MediaFormat.KEY_BIT_RATE, bits)
            setInteger(MediaFormat.KEY_FRAME_RATE, fps)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
            setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
            setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
            setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
        })
        snd = start(MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, rate, 2).apply {
            setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
            setInteger(MediaFormat.KEY_BIT_RATE, 192000)
        })
    }

    private fun start(f: MediaFormat): Track {
        val c = MediaCodec.createEncoderByType(f.getString(MediaFormat.KEY_MIME)!!)
        try {
            c.configure(f, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            c.start()
        } catch (e: Exception) {
            c.release()
            throw e
        }
        return Track(c)
    }

    // (an input buffer of its own, what's made taken out meanwhile)
    private fun room(t: Track): Int {
        val end = System.nanoTime() + 20_000_000_000
        while (System.nanoTime() < end) {
            val i = t.c.dequeueInputBuffer(5000)
            drain()
            if (i >= 0) return i
        }
        throw IllegalStateException("the encoder stopped")
    }

    fun frame(p: ByteArray, us: Long) {
        val t = pic!!
        val i = room(t)
        val im = t.c.getInputImage(i)!!
        var from = 0
        for ((k, pl) in im.planes.withIndex()) {
            val (pw, ph) = if (k == 0) w to h else w / 2 to h / 2
            val b = pl.buffer
            for (y in 0 until ph) {
                if (pl.pixelStride == 1) {
                    b.position(y * pl.rowStride)
                    b.put(p, from, pw)
                } else {
                    var at = y * pl.rowStride
                    for (x in 0 until pw) {
                        b.put(at, p[from + x])
                        at += pl.pixelStride
                    }
                }
                from += pw
            }
        }
        t.c.queueInputBuffer(i, 0, w * h * 3 / 2, us, 0)
        drain()
    }

    fun sound(p: ByteArray, us: Long) {
        val t = snd!!
        var at = 0
        while (at < p.size) {
            val i = room(t)
            val b = t.c.getInputBuffer(i)!!
            val n = minOf(b.capacity() / 4 * 4, p.size - at)
            b.clear()
            b.put(p, at, n)
            t.c.queueInputBuffer(i, 0, n, us + at / 4 * 1_000_000L / rate, 0)
            at += n
        }
        drain()
    }

    private fun drain() {
        for (t in listOfNotNull(pic, snd)) {
            while (!t.ended) {
                val i = t.c.dequeueOutputBuffer(t.info, 0)
                if (i == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    t.at = mux!!.addTrack(t.c.outputFormat)
                    if ((pic?.at ?: -1) >= 0 && (snd?.at ?: -1) >= 0) {
                        mux!!.start()
                        running = true
                        for (o in listOfNotNull(pic, snd)) {
                            o.held.forEach { (b, f) -> mux!!.writeSampleData(o.at, ByteBuffer.wrap(b), f) }
                            o.held.clear()
                        }
                    }
                } else if (i >= 0) {
                    val f = t.info
                    if (f.size > 0 && f.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
                        val b = t.c.getOutputBuffer(i)!!
                        b.position(f.offset).limit(f.offset + f.size)
                        if (running) mux!!.writeSampleData(t.at, b, f) else {
                            val a = ByteArray(f.size).also { b.get(it) }
                            t.held.add(a to MediaCodec.BufferInfo().apply { set(0, f.size, f.presentationTimeUs, f.flags) })
                        }
                    }
                    if (f.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) t.ended = true
                    t.c.releaseOutputBuffer(i, false)
                } else if (i == MediaCodec.INFO_TRY_AGAIN_LATER) break
            }
        }
    }

    fun finish() {
        val both = listOf(pic!!, snd!!)
        both.forEach { it.c.queueInputBuffer(room(it), 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM) }
        val end = System.nanoTime() + 20_000_000_000
        while (both.any { !it.ended }) {
            drain()
            check(System.nanoTime() < end) { "the encoder stopped" }
            Thread.sleep(2)
        }
        mux!!.stop()
        close()
    }

    // (everything let go: at its end, or stopped or failed part-way)
    fun close() {
        listOfNotNull(pic, snd).forEach { runCatching { it.c.stop() }; it.c.release() }
        runCatching { mux?.release() }
        pic = null
        snd = null
        mux = null
        running = false
    }

    // (a made video read back, for the tests: width, height, its length in ms, how many pictures — 4 bytes each — and
    // the picture shown at `us`, RGBA)
    fun read(path: String, us: Long): ByteArray? {
        val r = MediaMetadataRetriever()
        try {
            r.setDataSource(path)
            val b = r.getFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST) ?: return null
            val n = if (android.os.Build.VERSION.SDK_INT >= 28) r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_FRAME_COUNT)?.toInt() ?: 0 else 0
            val bm = if (b.config == android.graphics.Bitmap.Config.ARGB_8888) b else b.copy(android.graphics.Bitmap.Config.ARGB_8888, false)
            val out = ByteBuffer.allocate(16 + bm.width * bm.height * 4)
            out.putInt(bm.width).putInt(bm.height).putInt(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toInt() ?: 0).putInt(n)
            bm.copyPixelsToBuffer(out)
            return out.array()
        } finally {
            r.release()
        }
    }
}
