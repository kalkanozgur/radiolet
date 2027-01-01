package io.github.kalkanozgur.radiolet

import android.os.SystemClock
import androidx.media3.common.C
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.net.URLEncoder
import java.util.Locale
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset

const val USER_AGENT = "radiolet/0.1"

private const val DIRECTORY = "https://all.api.radio-browser.info/json/stations/"
private const val SEARCH = DIRECTORY + "search?hidebroken=true&order=clickcount&reverse=true&limit="
private const val BRAINZ = "https://musicbrainz.org/ws/2/"

/** It takes one question a second from an address. */
private const val PAUSE_MS = 1_100L
private const val MOST_ANSWER = 3_000_000

/** A station as the directory describes it. */
data class Found(
    val station: Station,
    val info: Info,
    /** As the directory has it: "turkish", "english,german", or empty. */
    val language: String = "",
    /** All its tags, before [Info] keeps the first few. */
    val tags: String = "",
    /** Bit rate in kbit/s; 0 when the directory does not know. */
    val rate: Int = 0,
    val clicks: Int = 0,
    /** Why it was found, when that is not plain. */
    val why: String = "",
) {
    val detail = listOf(why, info.country, info.tags.take(3).joinToString(", "), if (rate > 0) "$rate kbps" else "")
        .filter(String::isNotEmpty).joinToString(" · ")
}

fun <T> JSONArray.map(read: (JSONObject) -> T) = (0 until length()).map { read(getJSONObject(it)) }

private fun encode(text: String) = URLEncoder.encode(text, "UTF-8")

/** Asks radio-browser.info; blocks, so not for the main thread. */
private fun ask(url: String): JSONArray = JSONArray(download(url, MOST_ANSWER).decodeToString())

private fun found(url: String): List<Found> {
    val answer = ask(url)
    return (0 until answer.length()).mapNotNull { i ->
        val item = answer.getJSONObject(i)
        val station = Stations.fromInput(item.optString("name"), item.optString("url_resolved"))
        station?.let {
            val tags = item.optString("tags")
            Found(
                it,
                Info.of(item.optString("countrycode"), tags),
                item.optString("language"),
                tags,
                item.optInt("bitrate"),
                item.optInt("clickcount"),
            )
        }
    }.distinctBy { it.station.url }
}

private fun inCountry(country: String) = if (country.isEmpty()) "" else "&countrycode=" + encode(country)

/** By name, everywhere or in one [country]. */
fun searchStations(query: String, country: String): List<Found> =
    found(SEARCH + "100&name=" + encode(query) + inCountry(country))

/** The most played stations of a country. */
fun popularStations(country: String): List<Found> = found(SEARCH + "40" + inCountry(country))

/** The most played stations of a genre, in a country or in English anywhere. */
fun taggedStations(tag: String, country: String?): List<Found> {
    val where = if (country == null) "&language=english" else inCountry(country)
    return found(SEARCH + "40&tagExact=true&tag=" + encode(tag) + where)
}

/** A stream with a known distance from live has to keep half of it, or it would never begin. */
fun isEnough(readyUs: Long, wantedMs: Int, liveOffsetUs: Long): Boolean {
    val wanted = wantedMs * 1000L
    return readyUs >= if (liveOffsetUs == C.TIME_UNSET) wanted else minOf(wanted, liveOffsetUs / 2)
}

private val AT_HOME =
    Regex("^(10|127|192\\.168|169\\.254|172\\.(1[6-9]|2\\d|3[01]))\\.|\\.(local|lan|home|internal)$")

/**
 * Whether the directory may be asked about a stream by its address: not when that has a password or
 * a key in it, nor when it leads into a home network. The same rule as in net.rs and net.js.
 * shortcut: a key inside the path looks like any other path, ask by name alone if that matters.
 */
fun mayAsk(url: String): Boolean {
    val host = url.split('/').getOrElse(2) { "" }.substringBefore(':').lowercase(Locale.ROOT)
    return '.' in host && !AT_HOME.containsMatchIn(host) && url.none { it in "?#@" }
}

/** The directory's entries for a station's address; none for an address that stays here. */
private fun byAddress(station: Station) =
    if (mayAsk(station.url)) DIRECTORY + "byurl?url=" + encode(station.url) else null

/** What the directory knows of a station of the list: by its address, or else by its name. */
fun describeStation(station: Station, country: String): Info? {
    fun best(all: List<Found>) = (all.firstOrNull { it.info.tags.isNotEmpty() } ?: all.firstOrNull())?.info
    return byAddress(station)?.let { best(found(it)) }
        ?: best(
            found(SEARCH + "40&name=" + encode(station.name) + inCountry(country))
                .filter { it.station.name.equals(station.name, true) },
        )
}

private val turn = Any()
private var asked = 0L

/**
 * Asks MusicBrainz; blocks. Everyone waits here for their turn. When the service is full it refuses most
 * questions, so it is asked up to [tries] times, as long as the answer is [wanted]. It asks a program for a
 * way to reach its makers.
 */
@Throws(IOException::class, JSONException::class)
fun askBrainz(path: String, tries: Int, wanted: () -> Boolean = { true }): JSONObject {
    repeat(tries) {
        synchronized(turn) {
            val left = asked + PAUSE_MS - SystemClock.elapsedRealtime()
            if (left > 0) Thread.sleep(left)
            asked = SystemClock.elapsedRealtime()
        }
        if (!wanted()) throw BusyException()
        try {
            val answer = download("$BRAINZ$path&fmt=json", MOST_ANSWER, "$USER_AGENT (https://github.com/kalkanozgur/radiolet)")
            return JSONObject(answer.decodeToString())
        } catch (_: BusyException) {
        }
    }
    throw BusyException()
}

/**
 * The tags MusicBrainz' listeners gave an artist of exactly this name; none when it has no such
 * artist.
 */
@Throws(IOException::class, JSONException::class)
fun artistTags(artist: String): List<String> {
    val first = brainzArtists(artist, 1).optJSONObject(0)
    if (first == null || !first.optString("name").equals(artist, true)) return emptyList()
    val tags = first.optJSONArray("tags") ?: return emptyList()
    return (0 until tags.length()).map { tags.getJSONObject(it).optString("name") }
}

/** The artists MusicBrainz finds for a name, the likeliest first. */
@Throws(IOException::class, JSONException::class)
fun brainzArtists(artist: String, most: Int): JSONArray {
    // Quotes and backslashes would end the phrase in the service's query language.
    val phrase = "artist:\"" + artist.replace('"', ' ').replace('\\', ' ') + "\""
    return askBrainz("artist?limit=$most&query=" + encode(phrase), tries = 4).getJSONArray("artists")
}

/** The address of the station's logo: by its stream address, or else by its exact name. */
@Throws(IOException::class, JSONException::class)
fun logoAddress(station: Station): String? {
    fun first(url: String): String? {
        val answer = ask(url)
        return (0 until answer.length()).map { answer.getJSONObject(it).optString("favicon") }
            .firstOrNull { it.startsWith("http://") || it.startsWith("https://") }
    }
    return byAddress(station)?.let(::first)
        ?: first(SEARCH + "10&nameExact=true&name=" + encode(station.name))
}

/** Song name out of an ICY block; empty when it has none. UTF-8 or, on older Turkish servers, Windows-1254. */
fun songTitle(icy: ByteArray): String {
    val text = try {
        Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(icy)).toString()
    } catch (_: CharacterCodingException) {
        String(icy, Charset.forName("windows-1254"))
    }
    val rest = text.substringAfter("StreamTitle='", "")
    val title = rest.substringBefore("';", rest.trimEnd('\u0000', '\'')).trim()
    // Some stations put a tab between artist and song.
    return if (title == "-") "" else title.replace("\t", " - ")
}

/** Whether a title only repeats the station's name: no dash, and every word of it is in the name. */
fun isStationName(title: String, station: String): Boolean {
    fun words(text: String) = text.lowercase(Locale.ROOT).replace("\u0307", "")
        .map { "cgiosu".getOrNull("çğıöşü".indexOf(it)) ?: it }.joinToString("")
        .split(Regex("[^\\p{L}\\p{N}]+")).filter(String::isNotEmpty)
    val own = words(title)
    return " - " !in title && own.isNotEmpty() && words(station).containsAll(own)
}
