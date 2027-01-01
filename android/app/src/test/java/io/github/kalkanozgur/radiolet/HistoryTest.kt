package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class HistoryTest {
    private fun heard(song: String, station: String = "S") = Heard("d", station, song)

    /** The same file tests the Windows and the web app. */
    @Test
    fun sameSongAsTheSharedCasesSay() {
        val cases = File("../../testdata/same-song.txt").readText().lines().filter { '\t' in it }.map { it.split('\t') }
        for ((song, same) in cases) assertEquals(same, History.normalize(song))
        assertEquals(10, cases.size)
    }

    @Test
    fun songsAreKeptOnceInOrderAndNotForever() {
        val one = History.added(emptyList(), heard("One"))!!
        assertNull(History.added(one, heard("One")))
        val told = History.described(History.added(one, heard("Two"))!!, "One", "Pop")
        assertEquals(listOf("Pop", ""), History.parse(History.text(told)).map { it.facts })
        // Another station played in between: only the new copy stays, with what was known.
        val again = History.added(told, heard("ONE ", "T"))!!
        assertEquals(listOf(heard("Two"), heard("ONE ", "T").copy(facts = "Pop")), again)
        assertEquals(3, History.added(listOf("Old", "Mid", "Old").map(::heard), heard("New"))!!.size)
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
    fun theCoverIsOfTheSongAskedFor() {
        val album = Album("album", 0, "2001")
        fun found(artist: String, title: String) = listOf(Recording(artist, "id", title, "2001-07-05", listOf(album)))
        for ((song, artist, title) in listOf(
            Triple("Alessi - London (Radio Edit)", "Alessi Brothers", "London"),
            Triple("ISIN KARACA - Yetinmeyi Bilir Misin", "Işın Karaca", "Yetinmeyi Bilir misin?"),
            Triple("Duman feat. Someone - Halo ft. Other - Live", "Duman", "Halo"),
            Triple("Kuzu Kuzu - Tarkan", "Tarkan", "Kuzu Kuzu"),
        )) assertEquals(song, listOf("album"), match(song, found(artist, title))?.albums)
        for ((song, artist, title) in listOf(
            Triple("Athena - Ben Böyleyim", "Athena Ensemble", "Ben"),
            Triple("Işın Karaca - Yetinmeyi Bilir Misin", "Kâni Karaca", "Yetinmeyi Bilir Misin"),
            Triple("Winston Wright - Any Day Now", "Elvis Presley", "Any Day Now"),
            Triple("Haberler", "Haberler", "Haberler"),
        )) assertNull(song, match(song, found(artist, title)))
    }

    @Test
    fun theArtistsOwnFirstAlbumGivesTheCover() {
        val live = Recording("A", "id", "B", "1999", listOf(Album("live", 3, "1998"), Album("best", 6, "1997")))
        val first = Recording("A", "id", "B", "1984-02", listOf(Album("again", 0, "2009"), Album("undated", 0, ""), Album("first", 0, "1984")))
        val track = match("A - B", listOf(live, first, live))!!
        assertEquals(listOf("first", "again", "undated", "live", "best"), track.albums)
        assertEquals("1984-02", track.year)
        assertEquals("New wave · 1984", songFacts(likeliest(listOf("pop" to 2, "new wave" to 5)), track.year))
        assertEquals("rock", likeliest(listOf("grunge" to 2, "rock" to 2, "ska punk" to 2)))
        assertEquals("", likeliest(emptyList()))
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
    fun suggestionsMixHomeAndAbroad() {
        fun of(country: String, n: Int) = List(n) { Found(Station("S", "http://$country$it"), Info.of(country, "rock")) }
        val countries = Suggest.balanced(of("TR", 6) + of("US", 6), "TR").map { it.info.country }
        assertEquals(List(4) { "TR" } + List(3) { "US" }, countries)
        assertEquals(4, Suggest.balanced(of("TR", 6), "TR").size)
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
        assertTrue(Update.newer("0.2.0", "v0.2.1", "v"))
        assertTrue(Update.newer("0.9.0", "v0.10.0", "v"))
        assertEquals(false, Update.newer("0.2.0", "v0.2.0", "v"))
        assertEquals(false, Update.newer("1.0.0", "v0.9.9", "v"))
        assertEquals(false, Update.newer("0.2.0", "v0.3.0-rc1", "v"))
        // Each platform sees only its own releases.
        assertTrue(Update.newer("0.3.1", "tv-v0.3.2", "tv-v"))
        assertEquals(false, Update.newer("0.3.0", "tv-v0.3.1", "v"))
        assertEquals(false, Update.newer("0.3.1", "v0.4.0", "tv-v"))
        assertTrue(Update.newer("0.3.1", "phone-v0.3.2", "phone-v"))
        assertEquals(false, Update.newer("0.3.1", "tv-v0.3.2", "phone-v"))
        assertEquals(false, Update.newer("0.3.1", "v0.4.0", "phone-v"))
    }

    @Test
    fun onlyArtistsOfSongsCountAndTheirTagsBecomeGenres() {
        assertEquals("Tarkan", Artists.of("Tarkan - Kuzu Kuzu", "Metro FM"))
        for (title in listOf("Metro FM - Sabah", "www.radio.com - x", "Haberler")) assertNull(Artists.of(title, "metro fm"))
        val tags = listOf("Turkish", "turkish pop", "alternative rock", "pianist", "grunge")
        assertEquals(listOf("turkish pop", "rock"), Artists.genres(tags))
        assertEquals(listOf("rock" to 0.6, "pop" to 0.4), Suggest.blend(listOf("rock" to 1.0), listOf("pop" to 1.0)))
    }

    @Test
    fun recentListeningCountsMore() {
        val log = listOf(Listened(100, "old", 60), Listened(190, "new", 30))
        assertEquals(listOf("new", "old"), Suggest.liked(log, 190).map { it.first })
    }
}
