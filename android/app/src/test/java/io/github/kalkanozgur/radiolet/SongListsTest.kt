package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Test

class SongListsTest {
    @Test
    fun newestSongsKeepKnownFactsAndSkipMembers() {
        val old = Heard("10:00", "A", "One  Song", "Rock")
        val other = Heard("10:01", "B", "Other")
        val latest = Heard("10:02", "C", "one song")
        val member = Heard("10:03", "A", "Last")
        val list = SongList("id", "List", listOf(member.copy(song = " LAST ")))
        assertEquals(
            listOf(latest.copy(facts = "Rock"), other),
            SongLists.candidates(list, listOf(latest, member), listOf(old, other)),
        )
    }
}
