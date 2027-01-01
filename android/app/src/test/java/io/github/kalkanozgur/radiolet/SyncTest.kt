package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

/** The files in testdata/ test the other platforms too. */
class SyncTest {
    private val device = "a".repeat(16)
    private val utc = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.ROOT).apply { timeZone = TimeZone.getTimeZone("UTC") }

    private fun cases(name: String) =
        "\n${File("../../testdata/$name").readText().replace("\r\n", "\n")}".split("\n= ").drop(1)

    private fun part(case: String, mark: String) = case.split('\n').drop(1).filter { it.startsWith(mark) }.map { it.drop(2) }

    @Test
    fun devicesJoinAsTheSharedCasesSay() {
        val all = cases("sync-merge.txt")
        for (case in all) {
            val files = part(case, "< ").joinToString("\n").split(Regex("(?m)^(?=radiolet-sync)")).filter { it.isNotEmpty() }
            val now = part(case, "! ")[0].toLong()
            val wanted = part(case, "> ")
            assertEquals(case, wanted, Sync.merge(files, now))
            assertEquals(case, wanted, Sync.merge(files.reversed() + Sync.fileOf(device, Sync.merge(files, now)), now))
        }
        assertEquals(14, all.size)
    }

    @Test
    fun theLast200SongsStay() {
        fun line(i: Int) = "$i\t$device\t+\theard\ts$i\tEksen\tS$i\t"
        val gone = "1\t$device\t-\theard\tx"
        val all = Sync.merge(listOf(Sync.fileOf(device, (150..299).map(::line) + gone), Sync.fileOf(device, (0..199).map(::line))), 1000)
        assertEquals(201, all.size)
        assertTrue(gone in all && line(100) in all && line(99) !in all)
    }

    /** The lists from the lines of a case. */
    private fun view(rows: List<String>) = rows.map { it.split('\t') }.fold(Local(history = emptyList())) { all, row ->
        val f = row.drop(1)
        fun song() = Heard(f[0], f[1], f[2], f[3])
        when (row[0]) {
            "fav" -> all.copy(favorites = all.favorites + song())
            "list" -> all.copy(lists = all.lists + SongList(f[0], f[1]))
            "in" -> all.copy(lists = all.lists.dropLast(1) + all.lists.last().let { it.copy(songs = it.songs + song()) })
            "heard" -> all.copy(history = all.history!! + song())
            "nohistory" -> all.copy(history = null)
            "loud" -> all.copy(loudness = all.loudness + (f[0] to Level(f[1].toDouble(), f[2].toInt(), 3)))
            else -> all
        }
    }

    @Test
    fun oneDeviceChangesAndShowsWhatTheSharedCasesSay() {
        val all = cases("sync-device.txt")
        for (case in all) {
            val now = part(case, "! ")[0].toLong()
            val mine = part(case, "m ")
            val by = Sync.Writer(device, now) { utc.parse(it)?.time }
            val known = part(case, "l ").let { if ("clear" in mine) Sync.cleared(it, device, now) else it }
            val lines = Sync.changes(known, view(mine), view(part(case, "s ")), by)
            assertEquals(case, part(case, "> "), lines)
            val after = Sync.apply(lines, view(mine)) { utc.format(Date(it)) }
            assertEquals(case, view(part(case, "a ")), after)
            // Seen as shown, it has nothing more to say.
            assertEquals(case, lines, Sync.changes(lines, after, after, by))
        }
        assertEquals(15, all.size)
    }

    @Test
    fun whatIsKeptOfTheAccountComesBack() {
        val song = Heard("2026-12-31 20:00", "Eksen", "A - B", "rock, 1994")
        val state = SyncState(
            device, "7", "someone@example.com", "iv key", signedIn = true, history = true, offset = -5, pending = true,
            files = mapOf("a" to "b"), own = "c", sent = -7, lines = listOf("5\tx\t", "6\ty"),
            seen = Local(listOf(song), listOf(SongList("3f9a0c51d2e87b46", "Gece", listOf(song))), listOf(song.copy(facts = ""))),
            heads = mapOf("a" to "radiolet-sync\t1\tx"),
        )
        assertEquals(state, SyncState.of(state.text()))
        assertEquals(SyncState(device), SyncState.of(SyncState(device).text()))
        assertEquals(null, SyncState.of(""))
    }
}
