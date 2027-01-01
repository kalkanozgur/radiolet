package io.github.kalkanozgur.radiolet

import kotlin.math.PI
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.tan

/** What a level in dB does to the amplitude. */
fun factor(db: Double) = 10.0.pow(db / 20)

/** How loud a station is; not measured yet while [seconds] is 0. [trim] is the person's own adjustment in dB. */
data class Level(val lufs: Double = 0.0, val seconds: Int = 0, val trim: Int = 0) {
    val isFinal get() = seconds >= ENOUGH

    /** How much to turn the station down, in dB; never above 0. */
    val gain get() = minOf(0.0, (if (seconds > 0) TARGET - lufs else 0.0) + trim)

    companion object {
        const val TARGET = -18.0

        /** Seconds of sound after which a first value is used, and after which it is final. */
        const val FIRST = 10
        const val ENOUGH = 45

        /** The fine adjustments offered, in dB. */
        val TRIMS = listOf(6, 3, 0, -3, -6)
    }
}

/** One line a station, as the Windows app writes them: LUFS, seconds, adjustment, address. */
fun levelText(all: List<Map.Entry<String, Level>>) =
    all.joinToString("") { (url, l) -> "${Math.round(l.lufs * 10) / 10.0}\t${l.seconds}\t${l.trim}\t$url\n" }

fun parseLevels(text: String): Map<String, Level> = text.lines().mapNotNull { line ->
    val fields = line.split('\t', limit = 4)
    if (fields.size < 4) return@mapNotNull null
    val lufs = fields[0].toDoubleOrNull()?.takeIf { it in -70.0..10.0 } ?: return@mapNotNull null
    val seconds = fields[1].toIntOrNull()?.takeIf { it >= 0 } ?: return@mapNotNull null
    val trim = fields[2].toIntOrNull()?.coerceIn(-6, 6) ?: return@mapNotNull null
    fields[3] to Level(lufs, seconds, trim)
}.toMap()

/** Loudness by ITU-R BS.1770, as `loudness.rs` measures it. */
class Meter(val rate: Int, val channels: Int) {
    private class Filter(private val b: DoubleArray, private val a: DoubleArray, channels: Int) {
        private val z1 = DoubleArray(channels)
        private val z2 = DoubleArray(channels)

        fun run(channel: Int, x: Double): Double {
            val y = b[0] * x + z1[channel]
            z1[channel] = b[1] * x - a[0] * y + z2[channel]
            z2[channel] = b[2] * x - a[1] * y
            return y
        }
    }

    private val shelf: Filter
    private val pass: Filter

    /** One channel comes out of both speakers. */
    private val weight = if (channels == 1) 2.0 else 1.0
    private val step = rate / 10
    private var count = 0
    private var sum = 0.0

    /** The power of every tenth of a second. */
    private val tenths = ArrayList<Double>()

    init {
        // The two filters of BS.1770, worked out for any sample rate.
        var k = tan(PI * 1681.974450955533 / rate)
        var q = 0.7071752369554196
        val high = 10.0.pow(3.999843853973347 / 20)
        val band = high.pow(0.4996667741545416)
        var a0 = 1 + k / q + k * k
        shelf = Filter(
            doubleArrayOf((high + band * k / q + k * k) / a0, 2 * (k * k - high) / a0, (high - band * k / q + k * k) / a0),
            doubleArrayOf(2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0),
            channels,
        )
        k = tan(PI * 38.13547087602444 / rate)
        q = 0.5003270373238773
        a0 = 1 + k / q + k * k
        pass = Filter(doubleArrayOf(1.0, -2.0, 1.0), doubleArrayOf(2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0), channels)
    }

    val seconds get() = tenths.size / 10

    /** The channels of one moment come one after another. */
    fun add(channel: Int, sample: Double) {
        val y = pass.run(channel, shelf.run(channel, sample))
        sum += y * y * weight
        if (channel < channels - 1 || ++count < step) return
        tenths += sum / step
        count = 0
        sum = 0.0
    }

    /** Null for silence. */
    fun lufs(): Double? {
        fun level(power: Double) = -0.691 + 10 * log10(power)
        val loud = tenths.windowed(4) { it.average() }.filter { level(it) > -70 }
        if (loud.isEmpty()) return null
        // Pauses and quiet talk between songs do not count.
        val gate = level(loud.average()) - 10
        return level(loud.filter { level(it) > gate }.average())
    }
}
