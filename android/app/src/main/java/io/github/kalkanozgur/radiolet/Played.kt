package io.github.kalkanozgur.radiolet

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Where a station publishes what it played. The rules are those of web/app/logic.js and played.rs. */
data class SongSource(val kind: String, val ask: String)

/** A song and the second it began. */
data class Played(val at: Long, val song: String)

private val MOUNT = Regex("[A-Za-z0-9_-]+")
private val CHANNEL = Regex("^([a-z0-9]+)-\\d")
private val HOUR = Regex("(\\d\\d):(\\d\\d)")
private const val DAY = 86_400L

/** Null for the many stations that publish nothing. */
fun songSource(url: String): SongSource? {
    val host = url.split('/').getOrElse(2) { "" }.substringBefore(':').lowercase(Locale.ROOT)
    val path = url.split('/', limit = 4).getOrElse(3) { "" }.substringBefore('?').substringBefore('#')
    val mount = path.substringAfterLast('/').replace(Regex("\\.(mp3|aac)$", RegexOption.IGNORE_CASE), "").removeSuffix("_SC")
    val channel = CHANNEL.find(path)?.groupValues?.get(1)
    return when {
        host.endsWith(".streamtheworld.com") && MOUNT.matches(mount) ->
            SongSource("triton", "https://np.tritondigital.com/public/nowplaying?mountName=$mount&numberToFetch=30&eventType=track")
        host.endsWith(".somafm.com") && channel != null -> SongSource("soma", "https://somafm.com/songs/$channel.json")
        host == "eksenwmp.radyotvonline.com" || host.endsWith(".radyotvonline.net") && path.startsWith("radyoeksen/") ->
            SongSource("eksen", "https://radioeksen.com/umbraco/api/EksenApi/GetLast10Songs")
        else -> null
    }
}

private fun played(at: Long?, artist: String, title: String): Played? {
    val (by, name) = listOf(artist, title).map { History.clean(it).trim() }
    return if (at == null || at <= 0 || name.isEmpty()) null else Played(at, if (by.isEmpty()) name else "$by - $name")
}

/** Radyo Eksen gives only the hour, in Turkey, which is three hours ahead all year. */
fun turkishHour(hour: String, now: Long): Long? {
    val (h, m) = HOUR.matchEntire(hour)?.destructured ?: return null
    val at = (now + 10_800) / DAY * DAY - 10_800 + h.toLong() * 3600 + m.toLong() * 60
    return if (at > now + 600) at - DAY else at
}

/** The songs of an answer, the newest first. */
@Throws(JSONException::class)
fun playedSongs(kind: String, text: String, now: Long): List<Played> = when (kind) {
    "triton" -> text.split("<nowplaying-info ").drop(1).mapNotNull { item ->
        fun of(name: String) = item.substringAfter("name=\"$name\"><![CDATA[", "").substringBefore("]]>")
        played(item.substringAfter("timestamp=\"", "").substringBefore('"').toLongOrNull(), of("track_artist_name"), of("cue_title"))
    }
    "soma" -> JSONObject(text).getJSONArray("songs")
        .map { played(it.optString("date").toLongOrNull(), it.optString("artist"), it.optString("title")) }.filterNotNull()
    else -> JSONArray(text)
        .map { played(turkishHour(it.optString("SongTime"), now), "", it.optString("SongName")) }.filterNotNull()
}

/** Asks the station; blocks. */
@Throws(IOException::class, JSONException::class)
fun askPlayed(source: SongSource, station: String): List<Heard> {
    val time = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.ROOT)
    return playedSongs(source.kind, download(source.ask, 1_000_000).decodeToString(), System.currentTimeMillis() / 1000)
        .map { Heard(time.format(Date(it.at * 1000)), station, it.song) }
        // An empty answer says no more than none.
        .ifEmpty { throw IOException("no songs") }
}
