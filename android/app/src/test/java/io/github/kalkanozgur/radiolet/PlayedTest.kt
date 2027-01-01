package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** testdata/station-songs.txt; the two JSON kinds need a device, so only their hour is tested here. */
class PlayedTest {
    @Test
    fun whatAStationPlayedAsTheSharedCasesSay() {
        val lines = File("../../testdata/station-songs.txt").readLines().map { it.split('\t') }
        val sources = lines.filter { it[0] == "source" }
        for ((_, url, kind, ask) in sources) {
            assertEquals(url, if (kind == "-") null else SongSource(kind, ask), songSource(url))
        }
        assertEquals(10, sources.size)
        val at = lines.indexOfFirst { it[0] == "answer" && it[1] == "triton" }
        val songs = lines.drop(at + 1).takeWhile { it[0] == "song" }.map { Played(it[1].toLong(), it[2]) }
        assertEquals(songs, playedSongs("triton", lines[at][3], lines[at][2].toLong()))
        assertEquals(2, songs.size)
        assertEquals(listOf(1798751220L, 1798750680L, null), listOf("00:07", "23:58", "?").map { turkishHour(it, 1798751400) })
    }
}
