package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The cases of web/app/suggest.test.mjs. */
class TasteTest {
    private val base = listOf("rock" to 1.0)
    private val day = 20_813L // 2026-12-26
    private fun track(song: String, facts: String = "Jazz · 1980") = Heard("2026-12-26 12:00", "S", song, facts)
    private fun found(url: String, tags: String = "rock", clicks: Int = 1) =
        Found(Station(url, url), Info.of("TR", tags), tags = tags, rate = 128, clicks = clicks)

    private fun same(expected: Shares, got: Shares) {
        assertEquals(expected.map { it.first }, got.map { it.first })
        for ((a, b) in expected zip got) assertEquals(a.second, b.second, 1e-9)
    }

    @Test
    fun aSlowAnswerDoesNotHoldTheOthersUp() {
        val start = System.nanoTime()
        val answers = together(listOf({ 1 }, { Thread.sleep(5000); 2 }), 300)
        assertEquals(listOf(1, null), answers.map { it.getOrNull() })
        assertTrue(System.nanoTime() - start < 3_000_000_000)
    }

    @Test
    fun anArtistCountsFromTwoSongsOrAFavoriteOn() {
        val a = track("İz - One")
        same(base, Taste.personal(base, listOf(a, track("iz - ONE")), emptyList(), day))
        same(base, Taste.personal(base, listOf(a, track("Other - Two")), emptyList(), day))
        val expected = listOf("rock" to 0.65, "jazz" to 0.35)
        same(expected, Taste.personal(base, listOf(a, track("iz - Two")), emptyList(), day))
        same(expected, Taste.personal(base, listOf(a), listOf(a), day))
    }

    @Test
    fun oldSongsFadeAndOddGenresNeverBecomeQuestions() {
        val songs = listOf(track("Band - One"), track("Band - Two"))
        assertEquals(0.175, Taste.personal(base, songs, emptyList(), day + 30)[1].second, 1e-9)
        same(base, Taste.personal(base, songs, emptyList(), day + 90))
        val bad = listOf(track("Radio"), track("X - Y", "1990"), track("X - Z", "rock&url=bad"), track("X - N", "News"))
        same(base, Taste.personal(base, emptyList(), bad, day))
        assertEquals("hip hop", Taste.genre("Rap/Hip Hop"))
    }

    @Test
    fun oneArtistDoesNotDrownTheOthers() {
        val favorites = listOf(track("A - One"), track("A - Two"), track("B - Three", "Folk"))
        same(listOf("folk" to 0.5, "jazz" to 0.5), Taste.personal(emptyList(), emptyList(), favorites, day))
    }

    @Test
    fun thePriorityChoosesTheGenres() {
        val song = track("Artist - New")
        fun by(priority: Int, boost: Boolean = true) = Taste(priority, listOf("dream pop", "not a style"), boost)
            .shares(base, listOf(song), listOf(track("B - Song", "Folk")), day, song.song, listOf("radio", "metal"))
        assertEquals("rock", by(Taste.SMART)[0].first)
        assertEquals("jazz", by(Taste.ARTIST)[0].first)
        same(listOf("metal" to 1.0), by(Taste.STYLE))
        same(listOf("dream pop" to 0.8, "folk" to 0.2), by(Taste.PREFERENCES))
        same(listOf("dream pop" to 1.0), by(Taste.PREFERENCES, false))
        for (priority in 0..3) {
            same(base, Taste(priority, emptyList(), true).shares(base, emptyList(), emptyList(), day, "", emptyList()))
        }
        val six = Taste.STYLES.takeLast(Taste.MOST_STYLES)
        val all = Taste(Taste.PREFERENCES, six, true)
        val shares = all.shares(base, emptyList(), listOf(track("A - B")), day, "", emptyList())
        assertEquals("jazz", shares[0].first)
        assertEquals(Plan(six), Variety.plan(shares, all, "TR", day))
    }

    /** The settings keep one bit for each style, and the names are matched by their place. */
    @Test
    fun everyStyleHasItsNameInBothLanguages() {
        assertTrue(Taste.STYLES.size < 32 && Taste.STYLES.all(Suggest::isMusic))
        assertEquals("indie rock", Taste.STYLES[0])
        assertEquals("dream pop", Taste.STYLES[5])
        for ((folder, jazz) in listOf("values" to "Jazz", "values-tr" to "Caz")) {
            val text = File("src/main/res/$folder/strings.xml").readText()
            val names = text.substringAfter("\"style_names\"").substringBefore("</string-array>")
            val items = Regex("<item>(.*)</item>").findAll(names).map { it.groupValues[1] }.toList()
            assertEquals(Taste.STYLES.size, items.size)
            assertEquals(jazz, items[Taste.STYLES.indexOf("jazz")])
        }
    }

    @Test
    fun nextGoesAroundAndRelaxesOnShortLists() {
        val picks = listOf("a", "b", "c", "d").map(::found)
        fun next(from: List<Found>, url: String?, recent: List<Recent> = emptyList()) = Taste.next(from, url, recent, false)?.station?.url
        assertEquals("a", next(picks, "listed"))
        assertEquals("b", next(picks, "a"))
        assertEquals("a", next(picks, "d"))
        assertNull(next(picks.take(1), "a"))
        val recent = listOf(Recent("a", emptyList()), Recent("b", emptyList(), true), Recent("c", emptyList()))
        assertEquals("d", next(picks, "a", recent))
        assertEquals("c", next(picks.take(3), "a", recent))
        assertEquals("b", next(picks.take(2), "a", recent))
    }

    @Test
    fun detoursAndSkipsStarveNoStation() {
        for (size in 2..7) {
            val pool = (0 until size).map { found("$it", if (it == size - 1) "jazz" else "rock") }
            val recent = ArrayDeque<Recent>()
            val chosen = HashSet<String>()
            var now: String? = null
            for (i in 1..50) {
                val pick = Taste.next(pool, now, recent, i % 5 == 0)!!
                assertNotEquals(now, pick.station.url)
                now = pick.station.url
                chosen += now
                recent.addFirst(Recent(now, pick.info.tags, now == "0"))
                if (recent.size > 8) recent.removeLast()
            }
            assertEquals(size, chosen.size)
        }
    }

    @Test
    fun aStationJustHeardMovesBackAndAListedOneGoes() {
        val rows = listOf(found("A", clicks = 30), found("B"))
        fun best(from: List<Found>, listed: List<Station> = emptyList(), heard: List<String> = emptyList()) =
            Variety.best(from, base, listed, "TR", recent = heard).map { it.station.url }
        assertEquals(listOf("A", "B"), best(rows))
        assertEquals(listOf("B", "A"), best(rows, heard = listOf("A")))
        assertEquals(listOf("A"), best(rows.take(1), heard = listOf("A")))
        assertEquals(listOf("B"), best(rows, listed = listOf(Station("x", "A"))))
        // The same broadcast from another address stays away too.
        assertEquals(listOf("B"), best(rows, listed = listOf(rows[0].station.copy(url = "elsewhere"))))
    }

    @Test
    fun everyChosenStyleShowsAStation() {
        val chosen = listOf("indie rock", "alternative rock", "electronic", "classic rock", "dream pop", "jazz")
        // Loved songs lean to rock, and rock stations match three styles at once.
        val shares = listOf("classic rock" to 0.33) + (chosen - "classic rock").map { it to 0.134 }
        val rock = List(9) { found("Rock $it", "classic rock, indie rock, alternative rock", 50 + it) }
        val rest = listOf("electronic", "dream pop", "jazz").map { found(it, it) }
        val plan = Plan(chosen)
        val all = Variety.best(rock + rest, shares, emptyList(), "TR", plan, chosen = chosen).map { it.station.url }
        val shown = all.take(Variety.PAGE)
        assertEquals(7, shown.size)
        assertTrue("$shown", shown.containsAll(rest.map { it.station.url }))
        assertEquals("Rock 8", shown[0])
        val again = Variety.best(rest, shares, emptyList(), "TR", plan, listOf("jazz"), chosen = chosen).map { it.station.url }
        assertEquals(setOf("electronic", "dream pop", "jazz"), again.toSet())
    }

    @Test
    fun aLongDayCountsLess() {
        val log = listOf(30, 120).map { Listened(100, "$it", it) }
        assertEquals(listOf("120" to 60.0, "30" to 30.0), Suggest.liked(log, 100))
    }

    @Test
    fun enterFindsNamesThenTheGenreThenTheArtistsGenres() {
        val broad = found("Mix", "a,b,c,d,e,f,g,h,i,j,jazz")
        val names = Explore.find("Jazz", { listOf(found("Jazzville"), found("Jazz"), found("Bop", "jazz")) }, { listOf(broad, found("Bop", "jazz")) }, { emptyList() })
        assertEquals(listOf("Jazz", "Bop", "Mix", "Jazzville"), names.map { it.station.url })
        val artist = Explore.find("Can", { throw java.io.IOException() }, { if (it == "rock") listOf(found("R")) else emptyList() }, { listOf("rock") })
        assertTrue(artist.single().detail.startsWith("Can → rock"))
    }

    @Test
    fun artistsOfOneNameMustAgree() {
        fun shared(vararg genres: String) = Explore.shared(genres.map { "İZ" to listOf(it) } + ("İzmir" to listOf("Pop")), "iz")
        assertEquals(listOf("rock"), shared("Rock", "rock"))
        assertEquals(emptyList<String>(), shared("Rock", "Pop"))
    }
}
