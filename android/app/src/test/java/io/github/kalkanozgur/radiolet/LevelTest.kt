package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File
import kotlin.math.PI
import kotlin.math.roundToInt
import kotlin.math.sin

/** testdata/loudness.txt tests the other platforms too. */
class LevelTest {
    private fun cases(kind: String) =
        File("../../testdata/loudness.txt").readLines().map { it.split('\t') }.filter { it[0] == kind }.map { it.drop(1) }

    @Test
    fun theMeterAgreesWithFfmpeg() {
        val cases = cases("tone")
        assertEquals(8, cases.size)
        for ((rate, channels, hertz, parts, wanted) in cases) {
            val meter = Meter(rate.toInt(), channels.toInt())
            var at = 0
            for (part in parts.split(',')) {
                val (loud, seconds) = part.split(' ').map { it.toDouble() }
                repeat((rate.toInt() * seconds).toInt()) {
                    val sample = (sin(at++ * 2 * PI * hertz.toDouble() / rate.toInt()) * loud * 32767).roundToInt() / 32768.0
                    for (channel in 0 until channels.toInt()) meter.add(channel, sample)
                }
            }
            if (wanted == "-") assertNull(meter.lufs()) else assertEquals("$hertz $parts", wanted.toDouble(), meter.lufs()!!, 0.1)
        }
    }

    @Test
    fun onlyLoudStationsAreTurnedDown() {
        for ((lufs, trim, wanted) in cases("gain")) {
            val level = Level(lufs.toDoubleOrNull() ?: 0.0, if (lufs == "-") 0 else 45, trim.toInt())
            assertEquals("$lufs $trim", wanted.toDouble(), level.gain, 0.0)
        }
        assertEquals(0.501, factor(-6.0), 0.001)
    }

    @Test
    fun levelsSurviveARoundTripAndBadLines() {
        val text = "-9.5\t45\t-3\thttp://a\n0.0\t0\t6\thttp://b\n"
        val levels = parseLevels("x\n${text}NaN\t45\t0\thttp://c\n-9\t45\thttp://d\n")
        assertEquals(text, levelText(levels.entries.toList()))
        assertEquals(-11.5, levels.getValue("http://a").gain, 0.0)
    }
}
