package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class StationsTest {
    @Test
    fun parsesOnlyValidLines() {
        val text = "\uFEFF# not | http://x\r\nA | http://a/;\r\nboş\nB | file:///c:/x\n | http://c\n"
        assertEquals(listOf(Station("A", "http://a/;")), Stations.parse(text))
        assertEquals(5, Stations.parse(Stations.DEFAULTS).size)
    }

    @Test
    fun hostileNameStaysOneLine() {
        val line = Stations.toLine(Station("#a|b\nc", "http://x"))
        assertEquals(listOf(Station("a b c", "http://x")), Stations.parse(line))
    }

    @Test
    fun refusesInputThatWouldNotLoadAgain() {
        assertEquals(Station("A", "http://a"), Stations.fromInput(" A ", " http://a "))
        assertNull(Stations.fromInput("A", "file:///c:/x"))
        assertNull(Stations.fromInput("A", "http://a b"))
        assertNull(Stations.fromInput(" # ", "http://a"))
    }

    @Test
    fun songTitles() {
        fun title(text: String) = songTitle(text.toByteArray())
        assertEquals("Guns N' Roses - Don't Cry", title("StreamTitle='Guns N' Roses - Don't Cry';StreamUrl='';\u0000\u0000"))
        assertEquals("Yarım", title("StreamTitle='Yarım\u0000\u0000"))
        assertEquals("", title("StreamTitle=' - ';"))
        assertEquals("A - B", title("StreamTitle='A\tB';"))
        assertEquals("", title("StreamUrl='x';"))
        assertEquals("Şarkı", songTitle("StreamTitle='Şarkı';".toByteArray(charset("windows-1254"))))
    }
}
