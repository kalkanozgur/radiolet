package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test
import java.io.File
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

    private val a = Station("A", "http://a")
    private val b = Station("B", "http://b")
    private val c = Station("C", "http://c")
    private val list = "# mine\nA | http://a\n# @group: Night\nB|http://b\nnot a station\n"

    private fun merged(text: String, vararg stations: Station) = Stations.merged(text, stations.toList())

    @Test
    fun anUnchangedListKeepsItsText() {
        assertEquals(list, merged(list, a, b))
        val odd = "\uFEFF# x\r\n  A|http://a  \rB | http://b"
        assertEquals(odd, merged(odd, a, b))
    }

    @Test
    fun commentsSurviveEveryChange() {
        assertEquals("${list}C | http://c\n", merged(list, a, b, c))
        assertEquals("# mine\n# @group: Night\nB|http://b\nnot a station\n", merged(list, b))
        assertEquals("# mine\nA | http://a\n# @group: Night\nnot a station\n", merged(list, a))
        assertEquals(list.replace("A | http://a", "C | http://a"), merged(list, Station("C", "http://a"), b))
        val swapped = "# mine\nB | http://b\n# @group: Night\nA | http://a\nnot a station\n"
        assertEquals(swapped, merged(list, b, a))
        assertEquals("# mine\nA | http://a\n# @group: Night\nB | http://b\nnot a station\n", merged(swapped, a, b))
        assertEquals("# mine\n# @group: Night\nnot a station\n", merged(list))
    }

    @Test
    fun newStationsInTheMiddleStayByTheirNeighbours() {
        // Nothing to pair with: it goes directly before the common end.
        assertEquals(list.replace("A | http://a\n", "C | http://c\nA | http://a\n"), merged(list, c, a, b))
        val d = Station("D", "http://d")
        assertEquals("# mine\nC | http://c\nD | http://d\n# @group: Night\nB|http://b\nnot a station\n", merged(list, c, d, b))
        // Without a common end the surplus goes last, as Windows appends.
        assertEquals("# mine\nB | http://b\n# @group: Night\nC | http://c\nnot a station\nA | http://a\n", merged(list, b, c, a))
    }

    @Test
    fun importDropsDuplicatesAndKeepsComments() {
        val file = "\uFEFF# mine\r\nA | http://a\r\nAgain | http://a\r\n# @group: Night\r\nB | http://b c\r\nB | http://b\r\n"
        val found = Stations.fromFile(file.toByteArray())
        assertEquals("\uFEFF# mine\r\nA | http://a\r\n# @group: Night\r\nB | http://b\r\n", Stations.merged(file, found))
    }

    @Test
    fun aDuplicateDoesNotMoveOthersToAnotherGroup() {
        val file = "A | http://a\nAgain | http://a\n# @group: Night\nB | http://b\nAgain | http://a\nC | http://c\n"
        val kept = "A | http://a\n# @group: Night\nB | http://b\nC | http://c\n"
        assertEquals(kept, Stations.merged(file, Stations.fromFile(file.toByteArray())))
    }

    /** The same file tests the Windows app. */
    @Test
    fun editsAsTheSharedCasesSay() {
        val cases = File("../../testdata/stations-edit.txt").readText().replace("\r\n", "\n").split("= ").drop(1)
        for (case in cases) {
            fun part(mark: String) = case.lines().drop(1).filter { it.startsWith(mark) }.joinToString("") { it.drop(2) + "\n" }
            val text = part("< ")
            val order = part("! ").trimEnd().split(' ', limit = 3)
            val all = Stations.parse(text).toMutableList()
            val at = all.indexOfFirst { it.url == order[1] }
            when (order[0]) {
                "add" -> all += Station(order[2], order[1])
                "remove" -> all.removeAt(at)
                "rename" -> all[at] = Station(order[2], order[1])
                "up" -> all.add(at - 1, all.removeAt(at))
                "down" -> all.add(at + 1, all.removeAt(at))
                else -> error(order[0])
            }
            assertEquals(case, part("> "), Stations.merged(text, all))
        }
        assertEquals(7, cases.size)
    }

    @Test
    fun lineEndsAndBomStay() {
        val crlf = "\uFEFF# x\r\nA | http://a\r\nB | http://b"
        assertEquals("\uFEFF# x\r\nC | http://c\r\nB | http://b", merged(crlf, c, b))
        assertEquals("\uFEFF# x\r\nA | http://a\r\nC | http://c", merged(crlf, a, c))
        assertEquals("$crlf\nC | http://c\n", merged(crlf, a, b, c))
        assertEquals("\uFEFF# x\r\nB | http://b", merged(crlf, b))
        assertEquals("# only\nA | http://a\n", merged("# only", a))
        assertEquals("A | http://a\n", merged("", a))
    }

    @Test
    fun whatIsMergedLoadsAsTheList() {
        val texts = listOf("", list, Stations.DEFAULTS, "\uFEFFA | http://a\r\nA | http://a\r\n# end", "B | http://b\rC | http://c")
        val lists = listOf(emptyList(), listOf(a), listOf(c, b, a), listOf(b, c), listOf(a, a, b), Stations.parse(Stations.DEFAULTS).reversed())
        for (text in texts) for (stations in lists) assertEquals(stations, Stations.parse(Stations.merged(text, stations)))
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
