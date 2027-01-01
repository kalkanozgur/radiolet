package io.github.kalkanozgur.radiolet

import android.content.Context
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor.AudioFormat
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.UnstableApi
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer

/**
 * Evens out how loud the stations are, by the rules of `loudness.rs` and testdata/loudness.txt: each is
 * measured once while it plays and turned down by a fixed amount from then on, never up.
 */
object Levels {
    private const val MOST = 500

    /** What the player is to do with the station [url]: turn it down to [factor], and [measure] it. */
    class Order(val url: String, val factor: Double, val measure: Boolean)

    /** Read by the playback thread. */
    @Volatile
    var order: Order? = null
        private set

    private fun file(context: Context) = File(context.filesDir, "loudness.txt")

    fun all(context: Context): Map<String, Level> = try {
        parseLevels(file(context).readText())
    } catch (_: IOException) {
        emptyMap()
    }

    @Synchronized
    fun of(context: Context, url: String) = all(context)[url] ?: Level()

    /** Changes what is known about a station; the latest stand last, and the first are forgotten. */
    @Synchronized
    fun change(context: Context, url: String, new: (Level) -> Level) {
        val all = all(context)
        put(context, all - url + (url to new(all[url] ?: Level())))
    }

    @Synchronized
    fun put(context: Context, all: Map<String, Level>) {
        try {
            file(context).writeText(levelText(all.entries.toList().takeLast(MOST)))
        } catch (_: IOException) {
            // Listening measures it again.
        }
        order?.let { play(context, it.url) }
    }

    /** The station on air, or the same one after a change of the settings. */
    fun play(context: Context, url: String) {
        val even = Settings.on(context, Settings.EVEN)
        val level = if (even) of(context, url) else Level()
        order = Order(url, factor(level.gain), even && !level.isFinal)
    }

    fun refresh(context: Context) {
        order?.let { play(context, it.url) }
    }
}

/** Listens along with the player and turns the sound down as [Levels.order] says. */
@OptIn(UnstableApi::class)
class Leveler(private val measured: (url: String, lufs: Double, seconds: Int) -> Unit) : BaseAudioProcessor() {
    private var url: String? = null
    private var meter: Meter? = null
    private var due = Level.FIRST
    private var factor = 1.0

    override fun onConfigure(format: AudioFormat): AudioFormat =
        if (format.encoding == C.ENCODING_PCM_16BIT) format else AudioFormat.NOT_SET

    override fun queueInput(input: ByteBuffer) {
        val order = Levels.order
        val wanted = order?.factor ?: 1.0
        val format = inputAudioFormat
        if (order?.url != url) {
            url = order?.url
            meter = null
            due = Level.FIRST
            factor = wanted
        }
        val listening = if (order?.measure == true && due <= Level.ENOUGH) {
            // A reconnect goes on with the same one.
            meter?.takeIf { it.rate == format.sampleRate && it.channels == format.channelCount }
                ?: Meter(format.sampleRate, format.channelCount).also {
                    meter = it
                    due = Level.FIRST
                }
        } else {
            null
        }
        // Five dB a second, slow enough not to be heard as a jump.
        val step = factor(5.0 / format.sampleRate)
        val output = replaceOutputBuffer(input.remaining())
        while (input.remaining() >= format.bytesPerFrame) {
            factor = if (factor < wanted) minOf(wanted, factor * step) else maxOf(wanted, factor / step)
            for (channel in 0 until format.channelCount) {
                val sample = input.getShort()
                listening?.add(channel, sample / 32768.0)
                output.putShort(if (factor == 1.0) sample else Math.round(sample * factor).toInt().toShort())
            }
        }
        input.position(input.limit())
        output.flip()
        if (listening == null || listening.seconds < due) return
        val seconds = due
        val lufs = listening.lufs()
        due = if (seconds == Level.FIRST) Level.ENOUGH else Int.MAX_VALUE
        if (lufs != null) return measured(order!!.url, lufs, seconds)
        // Nothing but silence so far: begin again.
        meter = null
        due = Level.FIRST
    }
}
