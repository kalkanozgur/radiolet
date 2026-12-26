package io.github.kalkanozgur.radiolet

import android.content.Context
import org.json.JSONException
import java.io.File
import java.io.IOException
import java.util.Locale
import kotlin.math.ln
import kotlin.math.min
import kotlin.math.pow

/** What the search knew about a station: two capital letters or nothing, and a few genres. */
data class Info(val country: String, val tags: List<String>) {
    companion object {
        /** Both come from the network, so only what has the expected shape is kept. */
        fun of(country: String, tags: String): Info {
            val code = country.length == 2 && country.all { it in 'a'..'z' || it in 'A'..'Z' }
            val kept = tags.split(',')
                .map { History.clean(it).trim().lowercase(Locale.ROOT) }
                .filter { it.isNotEmpty() && it.length <= 32 }
                .take(5)
            return Info(if (code) country.uppercase(Locale.ROOT) else "", kept)
        }
    }
}

/** Minutes a station was heard on one day. */
data class Listened(val day: Long, val url: String, val minutes: Int)

/**
 * Suggestions from what was heard, scored as the Windows app scores them
 * (software/src/suggest.rs), without the artists' genres.
 */
object Suggest {
    private const val KEPT_DAYS = 90
    private const val HALF_LIFE = 30.0

    /** Less than this says too little about anyone's taste; a favorite says this much. */
    private const val ENOUGH_MINUTES = 30
    private val EMPTY_TAGS =
        setOf("radio", "radyo", "fm", "music", "müzik", "turkey", "türkiye", "turkiye", "live", "online")
    private val TALK = setOf(
        "news", "talk", "haber", "haberler", "sport", "sports", "spor", "politics", "podcast",
        "religious", "religion", "quran", "kuran", "christian", "gospel",
    )
    private val NOISE =
        setOf("radio", "radyo", "fm", "hd", "hq", "mp3", "aac", "kbps", "live", "64", "128", "192", "320")

    /** Country and genres of the stations in [Stations.DEFAULTS], in the same order. */
    private val DEFAULT_INFO = listOf(
        "US" to "rock,classic rock",
        "TR" to "rock,classic rock",
        "DE" to "classic rock,rock",
        "US" to "classic rock,70s",
        "US" to "new wave,80s",
        "TR" to "alternative,rock",
        "TR" to "turkish rock,rock",
        // News: no genre, so talk does not enter the suggestions.
        "TR" to "",
        "TR" to "",
    )

    private fun log(context: Context) = File(context.filesDir, "listening.txt")

    private fun today() = System.currentTimeMillis() / 86_400_000

    private fun listened(context: Context): List<Listened> = try {
        log(context).readLines().mapNotNull {
            val part = it.split('\t')
            val day = part[0].toLongOrNull()
            val minutes = part.getOrNull(2)?.toIntOrNull()
            if (day == null || minutes == null) null else Listened(day, part[1], minutes)
        }.filter { it.day + KEPT_DAYS > today() }
    } catch (_: IOException) {
        emptyList()
    }

    /** One more minute of this station; a lost minute does no harm. */
    fun record(context: Context, url: String) {
        val all = listened(context).toMutableList()
        val at = all.indexOfFirst { it.day == today() && it.url == url }
        if (at < 0) all.add(Listened(today(), url, 1)) else all[at] = all[at].copy(minutes = all[at].minutes + 1)
        try {
            log(context).writeText(all.joinToString("") { "${it.day}\t${it.url}\t${it.minutes}\n" })
        } catch (_: IOException) {
        }
    }

    fun forget(context: Context) {
        log(context).delete()
    }

    private fun infoFile(context: Context) = File(context.filesDir, "info.txt")

    @Synchronized
    fun info(context: Context): Map<String, Info> {
        val known = Stations.parse(Stations.DEFAULTS).zip(DEFAULT_INFO)
            .associate { (station, info) -> station.url to Info.of(info.first, info.second) }.toMutableMap()
        try {
            for (line in infoFile(context).readLines()) {
                val part = line.split('\t')
                if (part.size >= 2) known[part[0]] = Info.of(part[1], part.getOrElse(2) { "" })
            }
        } catch (_: IOException) {
        }
        return known
    }

    @Synchronized
    fun learn(context: Context, url: String, new: Info) {
        val all = info(context) + (url to new)
        try {
            infoFile(context)
                .writeText(all.entries.joinToString("") { "${it.key}\t${it.value.country}\t${it.value.tags.joinToString(",")}\n" })
        } catch (_: IOException) {
        }
    }

    /** Stations by how much they were listened to lately, most first. */
    fun liked(log: List<Listened>, day: Long): List<Pair<String, Double>> = log.groupBy { it.url }
        .map { (url, all) -> url to all.sumOf { it.minutes * 0.5.pow((day - it.day).coerceAtLeast(0) / HALF_LIFE) } }
        .sortedWith(compareByDescending<Pair<String, Double>> { it.second }.thenBy { it.first })

    /** The share of each genre in what was heard, largest first; the shares add up to 1. */
    fun profile(liked: List<Pair<String, Double>>, info: Map<String, Info>): List<Pair<String, Double>> {
        val tags = HashMap<String, Double>()
        for ((url, weight) in liked) {
            val music = info[url]?.tags?.filter { it !in EMPTY_TAGS } ?: continue
            // A station with many tags says less about each of them.
            for (tag in music) tags[tag] = (tags[tag] ?: 0.0) + weight / music.size
        }
        val total = tags.values.sum()
        return tags.map { it.key to it.value / total }
            .sortedWith(compareByDescending<Pair<String, Double>> { it.second }.thenBy { it.first })
    }

    private fun words(text: String) =
        text.replace('İ', 'i').lowercase(Locale.ROOT).split(Regex("[^\\p{L}\\p{N}]+")).filter(String::isNotEmpty)

    private fun talk(text: String) = words(text).any { it in TALK }

    /** Turkish and English are understood here. */
    private fun spoken(language: String) = "turkish" in language || "english" in language

    private fun fits(info: Info, profile: List<Pair<String, Double>>) =
        min(profile.filter { it.first in info.tags }.sumOf { it.second }, 1.0)

    fun allowed(f: Found, profile: List<Pair<String, Double>>, home: String): Boolean {
        val talked = profile.filter { talk(it.first) }.sumOf { it.second }
        val least = min(profile.firstOrNull()?.second ?: 0.0, 0.2)
        return (talked >= 0.1 || !(talk(f.tags) || talk(f.station.name))) &&
            f.tags.split(',').count { it.isNotBlank() } <= 10 &&
            f.rate !in 1..47 &&
            (f.info.country == home || spoken(f.language)) &&
            fits(f.info, profile) >= least
    }

    private fun score(f: Found, profile: List<Pair<String, Double>>, home: String, most: Int): Double {
        val count = f.tags.split(',').map(String::trim).count { it.isNotEmpty() && it !in EMPTY_TAGS }
        // Three at least, so one lucky tag does not count as a pure station.
        val purity = profile.count { it.first in f.info.tags } / maxOf(count, 3).toDouble()
        val place = if (f.info.country == home || spoken(f.language)) 1.0 else if (f.language.isEmpty()) 0.5 else 0.0
        val popular = ln(1.0 + f.clicks) / ln(2.0 + most)
        return 0.6 * fits(f.info, profile) + 0.2 * min(purity, 1.0) + 0.1 * place + 0.1 * popular
    }

    /** What makes two entries the same broadcast. */
    fun sameAs(name: String): String =
        words(name.substringBefore('(')).filter { it !in NOISE }.joinToString(" ")
            .ifEmpty { name.lowercase(Locale.ROOT) }

    /** The best of each broadcast that the list does not have, the best first; blocks. */
    @Throws(IOException::class, JSONException::class)
    fun picks(context: Context, country: String): List<Found> {
        val listed = Stations.load(context)
        val log = listened(context).toMutableList()
        // The station a favorite was heard on counts as listened to.
        for (favorite in History.favorites(context)) {
            listed.find { it.name == favorite.station }?.let { log.add(Listened(today(), it.url, ENOUGH_MINUTES)) }
        }
        // Until enough was heard, the list itself says what is liked.
        val heard = if (log.sumOf { it.minutes } < ENOUGH_MINUTES) listed.map { it.url to 1.0 } else liked(log, today())
        val info = info(context).toMutableMap()
        for ((url, _) in heard.take(5)) {
            val station = listed.find { it.url == url } ?: continue
            if (info[url]?.tags.isNullOrEmpty()) {
                describeStation(station, country)?.let {
                    info[url] = it
                    learn(context, url, it)
                }
            }
        }
        val profile = profile(heard, info)
        val found = profile.take(3).flatMap { (tag, _) ->
            taggedStations(tag, null) + if (country.isEmpty()) emptyList() else taggedStations(tag, country)
        }.filter { allowed(it, profile, country) }
        val most = found.maxOfOrNull { it.clicks } ?: 0
        val names = listed.map { sameAs(it.name) }.toMutableSet()
        val urls = listed.map { it.url }.toMutableSet()
        return found.sortedByDescending { score(it, profile, country, most) }
            .filter { names.add(sameAs(it.station.name)) && urls.add(it.station.url) }
            .take(40)
    }
}
