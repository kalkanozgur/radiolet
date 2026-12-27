package io.github.kalkanozgur.radiolet

import org.json.JSONArray
import org.json.JSONObject
import java.net.SocketTimeoutException
import java.net.URLEncoder
import java.util.concurrent.atomic.AtomicReferenceArray
import kotlin.concurrent.thread

/** A genre with this many stations needs no artist's help. */
private const val MANY = 40

/** Milliseconds the stations already found wait for the music catalogues; the web app's number. */
private const val PATIENCE = 4000L

/** All answers, asked for at once; blocks, for [most] milliseconds unless that is 0. */
fun <T> together(questions: List<() -> T>, most: Long = 0): List<Result<T>> {
    val answers = AtomicReferenceArray<Result<T>?>(questions.size)
    val end = System.nanoTime() + most * 1_000_000
    questions.mapIndexed { i, ask -> thread { answers.set(i, runCatching(ask)) } }.forEach {
        it.join(if (most == 0L) 0 else ((end - System.nanoTime()) / 1_000_000).coerceAtLeast(1))
    }
    return questions.indices.map { answers.get(it) ?: Result.failure(SocketTimeoutException()) }
}

/** What Enter in the search finds: names, a genre, and the genre of an artist; the rules of web/app/net.js. */
object Explore {
    /** What the words look like when they are compared, or null when they are no question. */
    private fun wanted(words: String) = History.normalize(words).takeIf { it.isNotEmpty() && it.length <= 120 }

    /** Every genre that all artists of this name share: two artists can have one name. */
    fun shared(artists: List<Pair<String, List<String>>>, wanted: String): List<String> {
        val groups = artists.filter { History.normalize(it.first) == wanted }.map { (_, tags) ->
            tags.map(Taste::genre).filter { tag ->
                tag.any(Char::isLetter) && tag.length <= 48 && tag.none { it.isISOControl() || it == ',' }
            }
        }
        return groups.firstOrNull().orEmpty().filter { tag -> groups.all { tag in it } }
    }

    /** The stations that carry the genre first; a long list of tags says little. */
    private fun focused(found: List<Found>, tag: String) = found.sortedBy {
        if (it.tags.split(',').size > 10) 2 else if (tag in it.info.tags) 0 else 1
    }

    /** Exact names and the genre before the stations of the artist's genres, then the other names. */
    fun find(
        words: String,
        named: () -> List<Found>,
        tagged: (String) -> List<Found>,
        genres: () -> List<String>,
    ): List<Found> {
        val wanted = wanted(words) ?: return emptyList()
        val (names, direct) = together(listOf(named, { tagged(wanted) }))
        if (names.isFailure && direct.isFailure) names.getOrThrow()
        val byName = names.getOrDefault(emptyList())
        val byTag = focused(direct.getOrDefault(emptyList()), wanted)
        val found = (byName.filter { History.normalize(it.station.name) == wanted } + byTag).toMutableList()
        if (byTag.size < MANY && wanted.none { it == ':' || it == '@' }) {
            val others = genres().filter { it != wanted }
            val related = together(others.map { { tagged(it) } })
            if (byName.isEmpty() && found.isEmpty() && related.isNotEmpty() && related.all { it.isFailure }) related[0].getOrThrow()
            for ((genre, answer) in others zip related) {
                found += focused(answer.getOrDefault(emptyList()), genre).map { it.copy(why = "$words → $genre") }
            }
        }
        return (found + byName).distinctBy { it.station.url }
    }

    /**
     * The genres of an artist: from the songs heard, or else, when [ask] allows it, from iTunes and
     * MusicBrainz. None when the two disagree.
     */
    private fun genresOf(words: String, heard: List<Heard>, ask: Boolean): List<String> {
        val wanted = wanted(words) ?: return emptyList()
        val local = shared(
            heard.filter { " - " in it.song }.map { it.song.substringBefore(" - ") to listOf(it.facts.substringBefore(" · ")) },
            wanted,
        )
        if (local.isNotEmpty() || !ask) return local
        val questions = mutableListOf({ shared(itunesArtists(words), wanted) })
        if (Artists.mayAsk()) questions += { shared(brainzArtists(words), wanted) }
        val answers = together(questions, PATIENCE).map { it.getOrDefault(emptyList()) }
        val primary = answers[0]
        val tags = answers.getOrElse(1) { emptyList() }
        return when {
            primary.isEmpty() -> tags.take(2)
            // "Alternative" and "alternative rock" agree.
            tags.isNotEmpty() && tags.none { primary[0] in it || it in primary[0] } -> emptyList()
            else -> primary
        }
    }

    /** Blocks; [heard] are the songs whose genres are known here. */
    fun search(words: String, country: String, heard: List<Heard>, ask: Boolean) = find(
        words,
        { searchStations(words, country) },
        { taggedStations(it, country) },
        { genresOf(words, heard, ask) },
    )

    private fun <T> JSONArray.map(read: (JSONObject) -> T) = (0 until length()).map { read(getJSONObject(it)) }

    private fun itunesArtists(words: String): List<Pair<String, List<String>>> {
        val url = "https://itunes.apple.com/search?media=music&entity=musicArtist&limit=20&term=" + URLEncoder.encode(words, "UTF-8")
        return JSONObject(download(url, 500_000).decodeToString()).getJSONArray("results")
            .map { it.optString("artistName") to listOf(it.optString("primaryGenreName")) }
    }

    private fun brainzArtists(words: String) = askBrainz(words, 10).map { artist ->
        val tags = (artist.optJSONArray("tags") ?: JSONArray()).map { it.optString("name") to it.optInt("count") }
        artist.optString("name") to tags.filter { it.second > 0 }.sortedByDescending { it.second }.map { it.first }
    }
}
