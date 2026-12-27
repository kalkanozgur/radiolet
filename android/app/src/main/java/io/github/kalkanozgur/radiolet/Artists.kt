package io.github.kalkanozgur.radiolet

import android.content.Context
import android.os.SystemClock
import org.json.JSONException
import java.io.File
import java.io.IOException
import java.util.Locale

/**
 * The artists of the songs heard and the genres MusicBrainz gives them, for the suggestions, as the
 * Windows app counts them (software/src/suggest.rs). Off until switched on.
 */
object Artists {
    private const val MOST_LINES = 500

    /** Only the most heard artists count. */
    private const val COUNTED = 8

    /** The service takes one question a second. */
    private const val PAUSE_MS = 1_100L
    private var asked = -PAUSE_MS

    /** An artist's tags as the station directory spells them; anything else is dropped. */
    private val GENRES = listOf(
        "turkish pop" to "turkish pop", "arabesk" to "arabesk", "folk" to "folk", "hip hop" to "hip hop",
        "rap" to "hip hop", "metal" to "metal", "rock" to "rock", "grunge" to "rock", "jazz" to "jazz",
        "classical" to "classical", "electro" to "electronic", "dance" to "dance", "pop" to "pop",
        "blues" to "blues",
    )

    private fun log(context: Context) = File(context.filesDir, "artists.txt")

    private fun genreFile(context: Context) = File(context.filesDir, "genres.txt")

    /** The artist of an "Artist - Song" title; none for adverts, programme names and web addresses. */
    fun of(title: String, station: String): String? {
        val artist = title.substringBefore(" - ", "").trim()
        val lower = artist.lowercase(Locale.ROOT)
        return artist.takeIf {
            it.length in 2..60 && !it.any(Char::isISOControl) && !it.equals(station, true) &&
                listOf("http", "www.", ".com", "reklam").none(lower::contains)
        }
    }

    /** The first match only, so "turkish pop" does not count as "pop" as well. */
    fun genres(tags: List<String>): List<String> = tags.mapNotNull { tag ->
        GENRES.firstOrNull { it.first in tag.lowercase(Locale.ROOT) }?.second
    }.distinct()

    /** Most heard first; a favorite counts like half an hour of listening. */
    private fun heard(context: Context): List<Pair<String, Double>> {
        val favorites = History.favorites(context).mapNotNull { of(it.song, it.station) }
        return Suggest.liked(Suggest.read(log(context)) + favorites.map(Suggest::favorite), Suggest.today()).take(COUNTED)
    }

    private fun known(context: Context): Map<String, Info> = try {
        genreFile(context).readLines().associate { it.substringBefore('\t') to Info.of("", it.substringAfter('\t', "")) }
    } catch (_: IOException) {
        emptyMap()
    }

    /** Whether the service can take a question now; whoever hears yes asks it. */
    fun mayAsk(): Boolean = synchronized(GENRES) {
        val time = SystemClock.elapsedRealtime()
        (time - asked >= PAUSE_MS).also { if (it) asked = time }
    }

    /**
     * Counts the artist of a song that just began, and asks about one artist not asked about yet;
     * the rest have their turn with the next songs. Blocks.
     */
    @Synchronized
    fun hear(context: Context, song: String, station: String) {
        of(song, station)?.let { Suggest.count(log(context), it, MOST_LINES) }
        val known = known(context)
        val artist = heard(context).firstOrNull { it.first !in known }?.first ?: return
        if (!mayAsk()) return
        try {
            val genres = genres(artistTags(artist)).joinToString(",")
            // Not kept when it was switched off in the meantime.
            if (Settings.on(context, Settings.ARTISTS)) genreFile(context).appendText("$artist\t$genres\n")
        } catch (_: IOException) {
            // Asked again with another song.
        } catch (_: JSONException) {
        }
    }

    /** The share of each genre in what the artists heard play. */
    fun profile(context: Context) = Suggest.profile(heard(context), known(context))

    fun forget(context: Context) {
        log(context).delete()
        genreFile(context).delete()
    }
}
