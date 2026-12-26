package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HistoryTest {
    private fun heard(song: String, station: String = "S") = Heard("d", station, song)

    @Test
    fun songsAreKeptOnceInOrderAndNotForever() {
        val one = History.added(emptyList(), heard("One"))!!
        assertNull(History.added(one, heard("One")))
        val told = History.described(History.added(one, heard("Two"))!!, "One", "Pop")
        assertEquals(listOf("Pop", ""), History.parse(History.text(told)).map { it.facts })
        var full = emptyList<Heard>()
        for (i in 0..204) full = History.added(full, heard("$i"))!!
        assertEquals(200 to "5", full.size to full.first().song)
    }

    @Test
    fun aFavoriteIsInOnceAndTheSecondTimeTakesItOut() {
        val both = History.toggled(History.toggled(emptyList(), heard("One")), heard("Two"))
        assertEquals(listOf(heard("Two")), History.toggled(both, heard("One", "other")))
    }

    @Test
    fun searchWordsAndFacts() {
        assertEquals("A B", Settings.searchWords("A - B (Radio Edit) [x]"))
        assertEquals("(Intro)", Settings.searchWords("(Intro)"))
        assertEquals("Pop · 2001", songFacts("Pop", "2001-07-05"))
        assertEquals("", songFacts("", "0000-00-00"))
    }

    @Test
    fun suggestionsLeaveOutTalkAndPoorSound() {
        val info = mapOf("a" to Info("TR", listOf("pop", "rock")), "b" to Info("TR", listOf("pop")))
        val profile = Suggest.profile(listOf("a" to 1.0, "b" to 1.0), info)
        assertEquals("pop" to 0.75, profile.first())
        fun found(name: String, tags: String, rate: Int = 128, country: String = "TR") =
            Found(Station(name, "http://x"), Info.of(country, tags), "", tags, rate)
        assertTrue(Suggest.allowed(found("Good", "pop"), profile, "TR"))
        assertEquals(false, Suggest.allowed(found("News FM", "pop"), profile, "TR"))
        assertEquals(false, Suggest.allowed(found("Thin", "pop", 32), profile, "TR"))
        assertEquals(false, Suggest.allowed(found("Far", "pop", country = "FR"), profile, "TR"))
        assertEquals(Suggest.sameAs("Metro FM (64 kbps)"), Suggest.sameAs("Radyo Metro"))
    }

    @Test
    fun copiesOfABroadcastShowOnce() {
        fun at(name: String, url: String, rate: Int) =
            Found(Station(name, url), Info.of("IT", "oldies"), "", rate = rate)
        val all = listOf(at("Radio B", "http://a", 256), at("radio b", "http://b", 256), at("Radio B", "http://c", 64))
        assertEquals(listOf("http://a", "http://c"), withoutCopies(all).map { it.station.url })
    }

    @Test
    fun aStationNamingItselfIsNotASong() {
        assertTrue(isStationName("CGTN TURK", "CGTN Türk Radyo"))
        assertEquals(false, isStationName("Sanatçı - CGTN Türk", "CGTN Türk Radyo"))
        assertEquals(false, isStationName("Nostalgia", "CGTN Türk Radyo"))
        assertEquals(false, isStationName("", "CGTN Türk Radyo"))
    }

    @Test
    fun onlyALaterReleaseIsOffered() {
        assertTrue(Update.newer("0.2.0", "v0.2.1"))
        assertTrue(Update.newer("0.9.0", "v0.10.0"))
        assertEquals(false, Update.newer("0.2.0", "v0.2.0"))
        assertEquals(false, Update.newer("1.0.0", "v0.9.9"))
        assertEquals(false, Update.newer("0.2.0", "v0.3.0-rc1"))
    }

    @Test
    fun recentListeningCountsMore() {
        val log = listOf(Listened(100, "old", 60), Listened(190, "new", 30))
        assertEquals(listOf("new", "old"), Suggest.liked(log, 190).map { it.first })
    }
}
