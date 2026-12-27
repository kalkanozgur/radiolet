package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test
import java.io.IOException

class StationsTest {
    @Test
    fun parsesOnlyValidLines() {
        val text = "\uFEFF# not | http://x\r\nA | http://a/;\r\nboş\nB | file:///c:/x\n | http://c\n"
        assertEquals(listOf(Station("A", "http://a/;")), Stations.parse(text))
        assertEquals(9, Stations.parse(Stations.DEFAULTS).size)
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
    fun aListFileComesBackAsItWas() {
        val all = Stations.parse(Stations.DEFAULTS)
        assertEquals(all, Stations.fromFile(Stations.toText(all).toByteArray()))
        val twice = "\uFEFF# mine\r\nA | http://a\r\nAgain | http://a\r\nB | http://b c\r\nno list\r\n"
        assertEquals(listOf(Station("A", "http://a")), Stations.fromFile(twice.toByteArray()))
        assertThrows(IOException::class.java) { Stations.fromFile(byteArrayOf(0x41, 0x7C, -1, -2)) }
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
