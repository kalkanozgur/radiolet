package io.github.kalkanozgur.radiolet

import android.content.Context
import android.os.SystemClock
import org.json.JSONException
import java.io.File
import java.io.IOException
import java.util.Collections
import java.util.Locale
import kotlin.math.ln
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sqrt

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

/** Suggested stations and the genres they were chosen by; [fromList] until enough was heard. */
class Picks(val found: List<Found>, val liked: String, val fromList: Boolean)

/**
 * Suggestions from what was heard, scored as the Windows app scores them
 * (software/src/suggest.rs).
 */
object Suggest {
    const val KEPT_DAYS = 90
    const val HALF_LIFE = 30.0

    /** Less than this says too little about anyone's taste; a favorite says this much. */
    private const val ENOUGH_MINUTES = 30

    /** The directory's answers are used again for this long. */
    private const val FRESH_MS = 6 * 60 * 60_000L

    /** Every fifth discovery looks for another genre. */
    private const val DETOUR = 5

    /** Discoveries kept in mind, so that those longest unheard come back first. */
    private const val REMEMBERED = 20

    /** The last stations the directory gave, for what and when; they are ranked anew each time. */
    @Volatile
    private var last: Triple<String, Long, List<Found>>? = null

    /** Stations asked about in this run, whether or not the directory had genres for them. */
    private val described = Collections.synchronizedSet(HashSet<String>())

    /** The stations discovered in this run, the latest first; only the main thread uses them. */
    private val recent = ArrayDeque<Recent>()
    private var discovered = 0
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

    /** What was suggested and on which day, in the lines of [log], so that other days show others. */
    private fun shownFile(context: Context) = File(context.filesDir, "shown.txt")

    fun hasLog(context: Context) = log(context).exists()

    fun today() = System.currentTimeMillis() / 86_400_000

    fun read(file: File): List<Listened> = try {
        file.readLines().mapNotNull {
            val part = it.split('\t')
            val day = part[0].toLongOrNull()
            val minutes = part.getOrNull(2)?.toIntOrNull()
            if (day == null || minutes == null) null else Listened(day, part[1], minutes)
        }.filter { it.day + KEPT_DAYS > today() }
    } catch (_: IOException) {
        emptyList()
    }

    /** One more of [name] today, an address or an artist; a lost one does no harm. */
    fun count(file: File, name: String, most: Int = Int.MAX_VALUE) = count(file, listOf(name), most)

    /** One more of each of [names], written once. */
    private fun count(file: File, names: List<String>, most: Int) {
        val all = read(file).toMutableList()
        for (name in names) {
            val at = all.indexOfFirst { it.day == today() && it.url == name }
            if (at < 0) all.add(Listened(today(), name, 1)) else all[at] = all[at].copy(minutes = all[at].minutes + 1)
        }
        try {
            file.writeText(all.takeLast(most).joinToString("") { "${it.day}\t${it.url}\t${it.minutes}\n" })
        } catch (_: IOException) {
        }
    }

    /** One more minute of this station. */
    fun record(context: Context, url: String) = count(log(context), url)

    @Synchronized
    private fun shown(context: Context) = read(shownFile(context))

    /**
     * These were suggested; nothing is kept while no listening is. The search and the discovery may say
     * so at the same time.
     */
    @Synchronized
    fun keepShown(context: Context, found: List<Found>) {
        if (found.isNotEmpty() && Settings.on(context, Settings.LISTENING)) count(shownFile(context), found.map { it.station.url }, Int.MAX_VALUE)
    }

    /** Liked by hand: that says as much as [ENOUGH_MINUTES] of listening. */
    fun like(context: Context, url: String) {
        if (!Settings.on(context, Settings.LISTENING)) return
        try {
            log(context).appendText("${today()}\t$url\t$ENOUGH_MINUTES\n")
        } catch (_: IOException) {
        }
    }

    /** What a favorite song adds to its station or artist. */
    fun favorite(name: String) = Listened(today(), name, ENOUGH_MINUTES)

    @Synchronized
    fun forget(context: Context) {
        log(context).delete()
        shownFile(context).delete()
        last = null
        recent.clear()
        discovered = 0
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
    fun liked(log: List<Listened>, day: Long): Shares = ranked(
        log.groupBy { it.url }.mapValues { (_, all) ->
            all.sumOf { minutes(it.minutes) * 0.5.pow((day - it.day).coerceAtLeast(0) / HALF_LIFE) }
        },
    )

    /** A radio left on all day should not drown out a daily favorite. */
    private fun minutes(heard: Int) = if (heard <= 30) heard.toDouble() else sqrt(30.0 * heard)

    fun ranked(all: Map<String, Double>): Shares =
        all.toList().sortedWith(compareByDescending<Pair<String, Double>> { it.second }.thenBy { it.first })

    /** The share of each genre in what was heard, largest first; the shares add up to 1. */
    fun profile(liked: List<Pair<String, Double>>, info: Map<String, Info>): List<Pair<String, Double>> {
        val tags = HashMap<String, Double>()
        for ((url, weight) in liked) {
            val music = info[url]?.tags?.filter { it !in EMPTY_TAGS } ?: continue
            // A station with many tags says less about each of them.
            for (tag in music) tags[tag] = (tags[tag] ?: 0.0) + weight / music.size
        }
        val total = tags.values.sum()
        return ranked(tags.mapValues { it.value / total })
    }

    /** Songs say more than the station they came from; either alone stands for both. */
    fun blend(songs: List<Pair<String, Double>>, stations: List<Pair<String, Double>>): List<Pair<String, Double>> {
        if (songs.isEmpty()) return stations
        if (stations.isEmpty()) return songs
        return ranked(
            (songs.map { it.first to 0.6 * it.second } + stations.map { it.first to 0.4 * it.second })
                .groupBy({ it.first }, { it.second }).mapValues { it.value.sum() },
        )
    }

    private fun words(text: String) =
        text.replace('İ', 'i').lowercase(Locale.ROOT).split(Regex("[^\\p{L}\\p{N}]+")).filter(String::isNotEmpty)

    fun talk(text: String) = words(text).any { it in TALK }

    /** "Radio" and the like are on every station. */
    fun saysSomething(tag: String) = tag !in EMPTY_TAGS

    fun isMusic(tag: String) = saysSomething(tag) && !talk(tag)

    /** Turkish and English are understood here. */
    private fun spoken(language: String) = "turkish" in language || "english" in language

    fun fits(info: Info, profile: List<Pair<String, Double>>) =
        min(profile.filter { it.first in info.tags }.sumOf { it.second }, 1.0)

    /** One of the genres that were [asked] for is enough. */
    fun allowed(f: Found, profile: List<Pair<String, Double>>, home: String, asked: List<String> = emptyList()): Boolean {
        val talked = profile.filter { talk(it.first) }.sumOf { it.second }
        val least = min(profile.firstOrNull()?.second ?: 0.0, 0.2)
        return (talked >= 0.1 || !(talk(f.tags) || talk(f.station.name))) &&
            f.tags.split(',').count { it.isNotBlank() } <= 10 &&
            f.rate !in 1..47 &&
            (f.info.country == home || spoken(f.language)) &&
            (fits(f.info, profile) >= least || asked.any { it in f.info.tags })
    }

    fun score(f: Found, profile: List<Pair<String, Double>>, home: String, most: Int): Double {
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

    /** What the settings say the stations are chosen by. */
    private fun taste(context: Context) = Taste(
        Settings.number(context, Settings.PRIORITY),
        Taste.STYLES.filterIndexed { i, _ -> Settings.number(context, Settings.STYLES) shr i and 1 == 1 },
        Settings.on(context, Settings.BOOST_FAVORITES),
    )

    /** The addresses not to put first again; call it on the main thread. */
    fun recent(context: Context) =
        if (Settings.on(context, Settings.REDUCE_REPEATS)) recent.take(3).map { it.url } else emptyList()

    /** The one to go on to from [url]; [skipped] when that was left after a few seconds. Main thread only. */
    fun next(context: Context, found: List<Found>, url: String?, skipped: Boolean): Found? {
        val known = if (Settings.on(context, Settings.REDUCE_REPEATS)) recent else recent.filter { it.skipped }
        val next = Taste.next(found, url, known, (discovered + 1) % DETOUR == 0) ?: return null
        recent.firstOrNull()?.let { if (skipped && it.url == url) it.skipped = true }
        recent.addFirst(Recent(next.station.url, next.info.tags))
        if (recent.size > REMEMBERED) recent.removeLast()
        discovered++
        keepShown(context, listOf(next))
        return next
    }

    /** Stations of the genres liked; [song] and [url] are what is on, [heard] what was just discovered. Blocks. */
    @Throws(IOException::class, JSONException::class)
    fun picks(context: Context, country: String, song: String, url: String?, heard: List<String>): Picks {
        val listed = Stations.load(context)
        val log = read(log(context)).toMutableList()
        val songs = History.songs(context)
        // Those from before facts were kept with them.
        val favorites = History.favorites(context).map { favorite ->
            if (favorite.facts.isNotEmpty()) favorite
            else favorite.copy(facts = songs.lastOrNull { it.song == favorite.song }?.facts.orEmpty())
        }
        // The station a favorite was heard on counts as listened to, once for all its songs.
        for (name in favorites.map { it.station }.distinct()) {
            listed.find { it.name == name }?.let { log.add(favorite(it.url)) }
        }
        // Until enough was heard, the list itself says what is liked.
        val enough = log.sumOf { it.minutes } >= ENOUGH_MINUTES
        val stations = if (enough) liked(log, today()) else listed.map { it.url to 1.0 }
        val info = info(context).toMutableMap()
        val taste = taste(context)
        // Styles picked by hand need nothing known about the stations.
        for ((address, _) in if (taste.byHand) emptyList() else stations.take(5)) {
            val station = listed.find { it.url == address } ?: continue
            if (!info[address]?.tags.isNullOrEmpty() || address in described) continue
            try {
                describeStation(station, country)?.let {
                    info[address] = it
                    learn(context, address, it)
                }
                described += address
            } catch (_: IOException) {
                // The others may say enough.
            } catch (_: JSONException) {
            }
        }
        val artists = if (Settings.on(context, Settings.ARTISTS)) Artists.profile(context) else emptyList()
        val weighted = blend(artists, profile(stations, info))
        val base = weighted.ifEmpty { profile(listed.map { it.url to 1.0 }, info) }
        val history = if (Settings.on(context, Settings.SONG_HISTORY)) songs else emptyList()
        val shares = taste.shares(base, history, favorites, today(), song, info[url]?.tags.orEmpty())
        val wanted = Variety.plan(shares, taste, country, today())
        val genres = (wanted.seeds + wanted.near + wanted.surprise).filter { it.isNotEmpty() }
        val pool = pool(genres, country, taste.byHand)
        val repeats = !Settings.on(context, Settings.REDUCE_REPEATS)
        val before = if (repeats) emptyMap() else Variety.shownBefore(shown(context), today())
        val known = listed + Settings.unwanted(context)
        val found = Variety.best(pool, shares, known, country, wanted, heard, before, taste.chosen).map { f ->
            val match = shares.firstOrNull { it.first in f.info.tags }?.first
            val why = when (f.why) {
                "near" -> context.getString(R.string.similar, wanted.near)
                "abroad" -> context.getString(R.string.from_abroad, match ?: f.info.country)
                "surprise" -> context.getString(R.string.surprise, wanted.surprise)
                else -> match?.let { context.getString(R.string.match, it) }.orEmpty()
            }
            f.copy(why = why)
        }
        val own = (enough && weighted.isNotEmpty()) || shares != base
        return Picks(found, genres.take(2).joinToString(", "), !own)
    }

    private fun pool(genres: List<String>, country: String, everywhere: Boolean): List<Found> {
        val key = "$country $everywhere $genres"
        val time = SystemClock.elapsedRealtime()
        last?.let { (from, since, pool) -> if (from == key && time - since < FRESH_MS) return pool }
        val answers = together(
            genres.flatMap { tag ->
                if (everywhere) listOf({ taggedStations(tag, "") })
                else listOfNotNull({ taggedStations(tag, null) }, { taggedStations(tag, country) }.takeIf { country.isNotEmpty() })
            },
        )
        val pool = answers.flatMap { it.getOrDefault(emptyList()) }
        if (answers.isNotEmpty() && answers.all { it.isFailure }) answers[0].getOrThrow()
        if (pool.isNotEmpty() && answers.all { it.isSuccess }) last = Triple(key, time, pool)
        return pool
    }
}
