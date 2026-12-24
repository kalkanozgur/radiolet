package io.github.kalkanozgur.radiolet

import org.json.JSONArray
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset

const val USER_AGENT = "radiolet/0.1"

private const val API =
    "https://all.api.radio-browser.info/json/stations/search" +
        "?hidebroken=true&order=clickcount&reverse=true&limit=100&name="

class Found(val station: Station, val detail: String) {
    override fun toString() = if (detail.isEmpty()) station.name else "${station.name}  ($detail)"
}

/** Asks radio-browser.info; blocks, so not for the main thread. */
fun searchStations(query: String): List<Found> {
    val connection = URL(API + URLEncoder.encode(query, "UTF-8")).openConnection() as HttpURLConnection
    connection.connectTimeout = 10_000
    connection.readTimeout = 10_000
    connection.setRequestProperty("User-Agent", USER_AGENT)
    val answer = try {
        JSONArray(connection.inputStream.use { it.readBytes() }.decodeToString())
    } finally {
        connection.disconnect()
    }
    return (0 until answer.length()).mapNotNull { i ->
        val item = answer.getJSONObject(i)
        Stations.fromInput(item.optString("name"), item.optString("url_resolved"))?.let {
            val detail = listOf("countrycode", "codec", "bitrate").map(item::optString)
            Found(it, detail.filter { text -> text !in setOf("", "0", "UNKNOWN") }.joinToString(" "))
        }
    }.distinctBy { it.station.url }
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
