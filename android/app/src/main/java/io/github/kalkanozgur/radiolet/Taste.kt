package io.github.kalkanozgur.radiolet

import java.text.ParseException
import java.text.SimpleDateFormat
import java.util.Locale
import kotlin.math.min
import kotlin.math.pow

/** Genres and how much of the taste each one is, largest first. */
typealias Shares = List<Pair<String, Double>>

/** A station that was discovered, for not coming back to it at once. */
class Recent(val url: String, val tags: List<String>, var skipped: Boolean = false)

/** What the person wants the next station chosen by; the rules of web/app/suggest.js. */
class Taste(val priority: Int, val styles: List<String>, val boostFavorites: Boolean) {
    /** The genres picked by hand, when they are what counts. */
    private val chosen = if (priority == PREFERENCES) STYLES.filter { it in styles } else emptyList()

    /** Genres picked by hand are looked for in every country. */
    val byHand get() = chosen.isNotEmpty()

    /** The genres to look for; without what the priority needs, [base] and the songs decide. */
    fun shares(
        base: Shares,
        history: List<Heard>,
        favorites: List<Heard>,
        day: Long,
        song: String,
        stationTags: List<String>,
    ): Shares {
        val liked = if (boostFavorites) favorites else emptyList()
        val personal = personal(base, history, liked, day)
        if (priority == ARTIST && " - " in song) {
            val artist = artistOf(song)
            val tracks = (history + liked).filter { " - " in it.song && artistOf(it.song) == artist && it.facts.isNotEmpty() }
            val exact = tracks.lastOrNull { History.normalize(it.song) == History.normalize(song) }
            return personal(personal, emptyList(), exact?.let(::listOf) ?: tracks, day, 0.75)
        }
        if (priority == STYLE) {
            val tags = stationTags.filter { Suggest.isMusic(it) }.take(3)
            if (tags.isNotEmpty()) return tags.map { it to 1.0 / tags.size }
        }
        if (byHand) return personal(chosen.map { it to 1.0 / chosen.size }, emptyList(), liked, day, 0.2)
        return personal
    }

    /** The genres to ask the directory for; what favorites add never pushes out a chosen one. */
    fun seeds(shares: Shares) =
        (chosen + shares.map { it.first }).distinct().take(if (byHand) MOST_STYLES else 3)

    companion object {
        const val SMART = 0
        const val ARTIST = 1
        const val STYLE = 2
        const val PREFERENCES = 3

        /**
         * As the station directory spells them, each with stations there. The settings keep places in
         * here, so new ones go to the end; the names shown are style_names, in the same order.
         */
        val STYLES = listOf(
            "indie rock", "psychedelic pop", "alternative rock", "electronic", "classic rock", "dream pop",
            "pop", "rock", "metal", "jazz", "blues", "classical", "hip hop", "rnb", "soul", "house",
            "ambient", "reggae", "latin", "folk", "oldies", "turkish pop", "arabesk", "türkü",
        )

        /** Each one is a question to the directory. */
        const val MOST_STYLES = 6

        private val GENRE = Regex("[\\p{L}\\d &./+-]{1,32}")

        fun artistOf(song: String) = History.normalize(song.substringBefore(" - "))

        /** A catalogue's genre as the station directory spells it: catalogues write "Rap/Hip Hop". */
        fun genre(name: String): String {
            val genre = name.trim().lowercase(Locale.ROOT)
            return if ('/' !in genre) genre else Artists.genres(listOf(genre)).firstOrNull() ?: genre.substringBefore('/').trim()
        }

        private fun dayOf(time: String): Long? = try {
            SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.ROOT).parse(time)?.let { it.time / 86_400_000 }
        } catch (_: ParseException) {
            null
        }

        /**
         * [base] with the genres of the songs mixed in, at most [limit] of the whole. An artist counts
         * from two different songs or one favorite on, and never for more than three.
         */
        fun personal(base: Shares, history: List<Heard>, favorites: List<Heard>, day: Long, limit: Double = 0.35): Shares {
            class Entry(val genres: HashMap<String, Double> = HashMap(), var count: Int = 0)

            val artists = HashMap<String, Entry>()
            val seen = HashSet<String>()
            for ((heard, favorite) in favorites.map { it to true } + history.map { it to false }) {
                val song = History.normalize(heard.song)
                val artist = artistOf(song)
                val genre = genre(heard.facts.substringBefore(" · "))
                if (artist.isEmpty() || song.substringAfter(" - ", "").isEmpty() || song in seen) continue
                if (!Suggest.isMusic(genre) || !GENRE.matches(genre) || genre.none(Char::isLetter)) continue
                val age = if (favorite) 0 else day - (dayOf(heard.time) ?: continue)
                if (age !in 0 until Suggest.KEPT_DAYS) continue
                seen += song
                val entry = artists.getOrPut(artist) { Entry() }
                entry.count += if (favorite) 2 else 1
                val weight = if (favorite) 3.0 else 0.5.pow(age / Suggest.HALF_LIFE)
                entry.genres[genre] = (entry.genres[genre] ?: 0.0) + weight
            }
            val gains = HashMap<String, Double>()
            for (entry in artists.values) {
                if (entry.count < 2) continue
                val most = min(1.0, 3 / entry.genres.values.sum())
                for ((genre, weight) in entry.genres) gains[genre] = (gains[genre] ?: 0.0) + weight * most
            }
            if (gains.isEmpty()) return base
            val total = gains.values.sum()
            val part = if (base.isEmpty()) 1.0 else limit * min(1.0, total / 2)
            val all = HashMap<String, Double>()
            for ((tag, share) in base) all[tag] = share * (1 - part)
            for ((tag, weight) in gains) all[tag] = (all[tag] ?: 0.0) + part * weight / total
            return Suggest.ranked(all)
        }

        /**
         * The station to go on to from [url]: around the ranking, leaving out what was heard or skipped
         * just now while there is something else. [explore] looks for another genre than the last two.
         */
        fun next(found: List<Found>, url: String?, recent: List<Recent>, explore: Boolean): Found? {
            val start = found.indexOfFirst { it.station.url == url } + 1
            val choices = (found.drop(start) + found.take(start)).filter { it.station.url != url }
            val preferred = choices.filter { f -> recent.none { it.skipped && it.url == f.station.url } }
            fun age(f: Found) = recent.indexOfFirst { it.url == f.station.url }.let { if (it < 0) recent.size else it }
            // Oldest first, so that a detour does not jump over the same stations for good.
            val fresh = preferred.filter { f -> recent.take(3).none { it.url == f.station.url } }.sortedByDescending(::age)
            if (explore && fresh.size > 1) {
                val familiar = recent.take(2).flatMap { it.tags }
                fresh.firstOrNull { f -> f.info.tags.any { Suggest.saysSomething(it) && it !in familiar } }?.let { return it }
            }
            return fresh.firstOrNull() ?: preferred.firstOrNull() ?: choices.firstOrNull()
        }
    }
}
