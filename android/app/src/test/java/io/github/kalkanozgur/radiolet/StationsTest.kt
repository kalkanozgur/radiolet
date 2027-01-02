package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test
import java.io.File
import java.io.IOException

class StationsTest {
    @Test
    fun groupMovePreservesFileBoundaries() {
        val text = "\uFEFF# @group: A\r\n# @group: B"
        assertEquals("\uFEFF# @group: B\r\n# @group: A\r\n", Stations.movedGroup(text, "B", true))
        assertEquals(text, Stations.movedGroup(text, "", false))
    }

    @Test
    fun movesTogetherInOrder() {
        val text = "A | http://a\nB | http://b\n# @group: Jazz\nC | http://c\nD | http://d\n"
        val stations = Stations.parse(text)
        val moved = Stations.movedAll(text, stations.take(3), "jazz")
        assertEquals(stations.drop(2) + stations.take(2), Stations.grouped(moved).last().stations)
        val created = Stations.movedAll(text, stations.take(2), "Rock")
        assertEquals(Group("Rock", stations.take(2)), Stations.grouped(created).last())
    }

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
    fun importDropsDuplicatesAndKeepsComments() {
        val file = "\uFEFF# mine\r\nA | http://a\r\nAgain | http://a\r\n# @group: Night\r\nB | http://b c\r\nB | http://b\r\n"
        assertEquals("\uFEFF# mine\r\nA | http://a\r\n# @group: Night\r\nB | http://b\r\n", Stations.cleaned(file))
    }

    @Test
    fun editsKeepLineEndsAndBom() {
        val text = "\uFEFF# x\r\nA | http://a\r\nB | http://b"
        val c = Station("C", "http://c")
        assertEquals("\uFEFF# x\r\nA | http://a\r\nB | http://b\r\nC | http://c\r\n", Stations.added(text, c))
        assertEquals("\uFEFF# x\r\nC | http://c\r\nB | http://b\r\n", Stations.replaced(text, Station("A", "http://a"), c))
        assertEquals("C | http://c\n", Stations.added("", c))
    }

    /** The same files test the Windows and the web app. */
    private fun cases(name: String) =
        File("../../testdata/$name").readText().replace("\r\n", "\n").split("= ").drop(1).map { case ->
            fun part(mark: String) = case.lines().drop(1).filter { it.startsWith(mark) }.joinToString("") { it.drop(2) + "\n" }
            Triple(case, part("< ") to part("> "), part("! ").removeSuffix("\n"))
        }

    @Test
    fun editsStationsAsTheSharedCasesSay() {
        val cases = cases("stations-edit.txt")
        for ((case, texts, change) in cases) {
            val (text, after) = texts
            val order = change.trimEnd().split(' ', limit = 3)
            fun station() = Stations.parse(text).first { it.url == order[1] }
            val result = when (order[0]) {
                "add" -> Stations.added(text, Station(order[2], order[1])) ?: text
                "put" -> Stations.added(text, Station("Yeni", order[1]), order[2]) ?: text
                "remove" -> Stations.removed(text, station())
                "rename" -> Stations.replaced(text, station(), Station(order[2], order[1]))
                "up" -> Stations.swapped(text, station(), true)
                "down" -> Stations.swapped(text, station(), false)
                "move" -> Stations.moved(text, station(), order.getOrElse(2) { "" })
                "move-group" -> Stations.movedGroup(text, order[2], order[1] == "up")
                "rename-group" -> Stations.renamedGroup(text, order[1], order[2])
                "delete-group" -> Stations.withoutGroup(text, order[1])
                "groups" -> Stations.grouped(text).joinToString("") { group -> "${group.name}: ${group.stations.joinToString { it.name }}\n" }
                else -> error(order[0])
            }
            assertEquals(case, after, result)
        }
        assertEquals(24, cases.size)
    }

    @Test
    fun editsSongListsAsTheSharedCasesSay() {
        val cases = cases("song-lists.txt")
        for ((case, texts, change) in cases) {
            val all = SongLists.read(texts.first)
            val order = change.split('\t')
            val result = when (order[0]) {
                "new" -> SongLists.added(all, order[1], order[2])
                "rename" -> SongLists.renamed(all, order[1], order[2])
                "delete" -> SongLists.deleted(all, order[1])
                "put" -> SongLists.put(all, order[1], Heard(order[2], order[3], order[4], order.getOrElse(5) { "" }))
                "take" -> SongLists.taken(all, order[1], order[2])
                "read" -> all
                else -> error(order[0])
            }
            assertEquals(case, texts.second, SongLists.text(result))
        }
        assertEquals(14, cases.size)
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
