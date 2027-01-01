package io.github.kalkanozgur.radiolet

import java.util.Locale
import kotlin.math.max
import kotlin.math.pow

/** What to ask the directory for: [seeds] decide, [near] and [surprise] are there for a change. */
data class Plan(val seeds: List<String> = emptyList(), val near: String = "", val surprise: String = "")

/** Keeps the suggestions from being the same ones all the time; the rules of web/app/suggest.js. */
object Variety {
    /**
     * Genres near another one, as the directory spells them; the first whose name is part of the genre
     * counts. Each has enough stations there.
     */
    private val NEAR = listOf(
        "turkish pop" to listOf("arabesk", "türkü", "dance"),
        "arabesk" to listOf("türkü", "turkish pop", "folk"),
        "türkü" to listOf("arabesk", "folk", "turkish pop"),
        "indie" to listOf("alternative rock", "new wave", "folk"),
        "psychedelic" to listOf("progressive rock", "indie rock", "ambient"),
        "dream pop" to listOf("indie rock", "ambient", "synthpop"),
        "alternative" to listOf("indie rock", "grunge", "punk"),
        "metal" to listOf("hard rock", "progressive rock", "punk"),
        "punk" to listOf("ska", "grunge", "alternative rock"),
        "rock" to listOf("blues", "indie rock", "progressive rock", "grunge"),
        "jazz" to listOf("soul", "swing", "funk", "blues"),
        "blues" to listOf("soul", "jazz", "country"),
        "classical" to listOf("opera", "ambient", "jazz"),
        "hip hop" to listOf("rnb", "funk", "soul"),
        "rap" to listOf("hip hop", "rnb", "funk"),
        "rnb" to listOf("soul", "hip hop", "funk"),
        "soul" to listOf("funk", "rnb", "jazz"),
        "funk" to listOf("soul", "disco", "jazz"),
        "house" to listOf("techno", "disco", "chillout"),
        "techno" to listOf("house", "electronic", "ambient"),
        "dance" to listOf("house", "disco", "electronic"),
        "electro" to listOf("house", "ambient", "synthpop"),
        "ambient" to listOf("chillout", "classical", "electronic"),
        "reggae" to listOf("ska", "latin", "soul"),
        "latin" to listOf("salsa", "reggae", "dance"),
        "folk" to listOf("country", "blues", "indie rock"),
        "oldies" to listOf("soul", "country", "classic rock"),
        "new wave" to listOf("synthpop", "indie rock", "punk"),
        "pop" to listOf("dance", "rnb", "synthpop", "disco"),
    )

    /** They carry the streams of stations that have nothing to do with each other. */
    private val HOSTS = setOf(
        "akamaized.net", "amazonaws.com", "asurahosting.com", "cdnstream.com", "cdnstream1.com", "citrus3.com", "cloudfront.net",
        "fastcast4u.com", "ihrhls.com", "infomaniak.ch", "laut.fm", "liderhost.com.tr", "live365.com", "mediacp.eu", "netradyom.com",
        "netyayin.net", "ozelip.com", "radio.co", "radioca.st", "radiojar.com", "radioking.com", "radyohizmeti.com",
        "radyotvonline.com", "radyotvonline.net", "rcast.net", "securenetsystems.net", "sharp-stream.com", "shoutca.st",
        "ssl-stream.com", "streamabc.net", "streamguys1.com", "streamtheworld.com", "torontocast.com", "yayin.com.tr",
        "yayindakiler.com", "yesstreaming.net", "zeno.fm",
    )

    /** Hardly any station has these. */
    private val RARE = setOf("psychedelic pop", "dream pop")
    private val AT_HOME_ONLY = setOf("turkish pop", "arabesk", "türkü")

    /**
     * The genres that decide, and when nothing was picked by hand also one of the smaller ones, one
     * near them and one for a surprise, others every day.
     */
    fun plan(shares: Shares, taste: Taste, home: String, day: Long): Plan {
        // What favorites add never pushes out a chosen one.
        val tags = shares.map { it.first }
        val top = (taste.chosen + tags).distinct().take(if (taste.byHand) Taste.MOST_STYLES else 3)
        val smart = !taste.byHand && taste.priority != Taste.ARTIST && taste.priority != Taste.STYLE
        if (!smart || top.isEmpty()) return Plan(top)
        fun ofDay(all: List<String>) = if (all.isEmpty()) null else all[(day % all.size).toInt()]
        fun fresh(tag: String) = tag !in tags && tag !in RARE && (home == "TR" || tag !in AT_HOME_ONLY)
        val small = ofDay(tags.drop(3).take(7).filter { !Suggest.talk(it) })
        val around = top.flatMap { tag -> NEAR.firstOrNull { it.first in tag }?.second.orEmpty() }.distinct()
        val near = ofDay(around.filter(::fresh)).orEmpty()
        val surprise = ofDay(Taste.STYLES.filter { fresh(it) && it !in around }).orEmpty()
        return Plan(if (small == null) top else top + small, near, surprise)
    }

    /** Who is behind a station: the domain, unless many share it, and what its name starts with. */
    fun owners(station: Station): List<String> {
        val start = station.name.split(Regex(" - |[:|]")).first().trim()
        val title = Suggest.sameAs(start.ifEmpty { station.name })
        val labels = station.url.split('/').getOrElse(2) { "" }.substringBefore(':').lowercase(Locale.ROOT).split('.')
        val wide = labels.size > 2 && labels.last().length == 2 && labels[labels.size - 2].length <= 3
        val domain = labels.takeLast(if (wide) 3 else 2).joinToString(".")
        val address = labels.last().isNotEmpty() && labels.last().all { it in '0'..'9' }
        return if (address || domain in HOSTS) listOf(title) else listOf(title, domain)
    }

    /** How many suggestions show at a time, and how many pages there are to go on to. */
    const val PAGE = 7
    private const val PAGES = 3
    private val SLOTS = listOf("", "home", "near", "", "abroad", "home", "surprise")

    /**
     * What was shown on earlier days moves back: further for every day, less the longer ago. Today's
     * page stays as it is.
     */
    fun shownBefore(log: List<Listened>, day: Long): Map<String, Double> {
        val back = HashMap<String, Double>()
        for (l in log) {
            if (l.day < day) back[l.url] = (back[l.url] ?: 0.0) + 0.12 * 0.5.pow((day - l.day - 1) / 3.0)
        }
        return back
    }

    private fun music(found: Found) = found.info.tags.filter(Suggest::saysSomething)

    /** How many of their genres two stations share, from 0 to 1. */
    private fun alike(a: Found, b: Found): Double {
        val x = music(a)
        val y = music(b)
        val both = x.count { it in y }
        val all = x.size + y.size - both
        return if (all == 0) 0.0 else both.toDouble() / all
    }

    private class Candidate(val f: Found, val value: Double, val owners: List<String>)

    /**
     * Stations to show, page after page: good ones that are also unlike the others of their page. Each
     * says in [Found.why] what it is there for: "", "near", "abroad" or "surprise". None is [listed];
     * the [recent] ones and those in [shown] move back. Of the styles [chosen] by hand each shows its
     * best station before any shows a second, and countries do not matter.
     */
    fun best(
        found: List<Found>,
        shares: Shares,
        listed: List<Station>,
        home: String,
        plan: Plan = Plan(),
        recent: List<String> = emptyList(),
        shown: Map<String, Double> = emptyMap(),
        chosen: List<String> = emptyList(),
    ): List<Found> {
        val (seeds, near, surprise) = plan
        val fit = found.filter { Suggest.allowed(it, shares, home, seeds + near + surprise) }
        val most = fit.maxOfOrNull { it.clicks } ?: 0
        val names = listed.map { Suggest.sameAs(it.name) }.toMutableSet()
        val urls = listed.map { it.url }.toMutableSet()
        val left = fit
            .map {
                val back = (if (it.station.url in recent) 0.5 else 0.0)
                val value = Suggest.score(it, shares, home, most) - back - (shown[it.station.url] ?: 0.0)
                Candidate(it, value, owners(it.station))
            }
            // The address decides between equals, so that every platform shows the same.
            .sortedWith(compareByDescending<Candidate> { it.value }.thenBy { it.f.station.url })
            .filter {
                val name = Suggest.sameAs(it.f.station.name)
                val new = name !in names && it.f.station.url !in urls
                if (new) {
                    names.add(name)
                    urls.add(it.f.station.url)
                }
                new
            }
            .toMutableList()
        fun has(c: Candidate, tag: String) = tag.isNotEmpty() && tag in c.f.info.tags
        fun own(c: Candidate) = seeds.any { has(c, it) } || !(has(c, near) || has(c, surprise))
        val all = ArrayList<Found>()
        repeat(PAGES) { p ->
            val page = ArrayList<Candidate>()
            fun take(c: Candidate, why: String) {
                left.remove(c)
                page.add(c)
                all.add(c.f.copy(why = why))
            }
            fun from(country: String) = page.count { it.f.info.country == country }
            /** The best of these, by rules that give way one after another when nothing else is left. */
            fun pick(these: List<Candidate>): Candidate? {
                val rules = listOf<(Candidate) -> Boolean>(
                    { c -> page.none { o -> o.owners.any { it in c.owners } } },
                    { c ->
                        val country = c.f.info.country
                        from(country) < if (chosen.isNotEmpty()) PAGE else if (country == home) 4 else 2
                    },
                )
                for (n in rules.size downTo 0) {
                    var top: Candidate? = null
                    var topValue = 0.0
                    for (c in these) {
                        if (!rules.take(n).all { it(c) }) continue
                        var like = 0.0
                        for (o in page) like = max(like, alike(o.f, c.f))
                        val value = 0.8 * c.value - 0.2 * like
                        if (top == null || value > topValue) {
                            top = c
                            topValue = value
                        }
                    }
                    if (top != null) return top
                }
                return null
            }
            if (p == 0) {
                for (style in chosen) {
                    val c = left.firstOrNull { has(it, style) }
                    if (c != null && page.size < PAGE) take(c, "")
                }
            }
            while (page.size < PAGE && left.isNotEmpty()) {
                val why = if (chosen.isNotEmpty()) "" else SLOTS[page.size]
                val special: ((Candidate) -> Boolean)? = when (why) {
                    "home" -> { c -> own(c) && home.isNotEmpty() && c.f.info.country == home }
                    "near" -> { c -> has(c, near) }
                    "abroad" -> { c ->
                        val country = c.f.info.country
                        own(c) && home.isNotEmpty() && country.isNotEmpty() && country != home && from(country) == 0
                    }
                    "surprise" -> { c -> has(c, surprise) && Suggest.fits(c.f.info, shares) == 0.0 }
                    else -> null
                }
                val c = special?.let { pick(left.filter(it)) }
                if (c != null) {
                    take(c, if (why == "home") "" else why)
                } else {
                    // Something is left, and without rules pick takes any of it.
                    take(pick(left.filter(::own)) ?: pick(left)!!, "")
                }
            }
        }
        return all
    }
}
