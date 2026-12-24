package io.github.kalkanozgur.radiolet

import android.content.Context
import android.util.AtomicFile
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException

data class Station(val name: String, val url: String)

/** Station list as plain text, one "Name | URL" per line: the format of the Windows app. */
object Stations {
    // Same list as software/src/stations.rs.
    const val DEFAULTS = """
Metro FM | http://22193.live.streamtheworld.com/METRO_FMAAC_SC
Virgin Radio Türkiye | http://29103.live.streamtheworld.com/VIRGIN_RADIO_SC
Süper FM | http://25603.live.streamtheworld.com/SUPER_FMAAC_SC
Radyo Fenomen | https://live.radyofenomen.com/fenomen/128/icecast.audio
Kral FM | https://dygedge2.radyotvonline.net/kralfm/playlist.m3u8
"""

    fun parse(text: String): List<Station> =
        text.removePrefix("\uFEFF").lines().mapNotNull(::parseLine)

    private fun parseLine(line: String): Station? {
        val bar = line.indexOf('|')
        if (bar < 0 || line.trimStart().startsWith('#')) return null
        val name = line.substring(0, bar).trim()
        val url = line.substring(bar + 1).trim()
        val isStream = url.startsWith("http://") || url.startsWith("https://")
        return if (name.isNotEmpty() && isStream) Station(name, url) else null
    }

    /** The name may come from the web, so it must not break the format. */
    fun toLine(station: Station): String {
        val name = station.name.map { if (it.isISOControl() || it == '|') ' ' else it }
        val clean = name.joinToString("").trim().trimStart('#').trim()
        return "$clean | ${station.url}\n"
    }

    /** Typed or downloaded text, cleaned the way it will be stored; null when it would not load again. */
    fun fromInput(name: String, url: String): Station? {
        val address = url.trim()
        if (address.any { it.isWhitespace() || it.isISOControl() }) return null
        return parseLine(toLine(Station(name, address)))
    }

    private fun file(context: Context) = AtomicFile(File(context.filesDir, "stations.txt"))

    fun load(context: Context): List<Station> = parse(
        try {
            file(context).readFully().decodeToString()
        } catch (_: FileNotFoundException) {
            DEFAULTS
        },
    )

    fun save(context: Context, stations: List<Station>) {
        val file = file(context)
        val out = file.startWrite()
        try {
            out.write(stations.joinToString("", transform = ::toLine).toByteArray())
            file.finishWrite(out)
        } catch (e: IOException) {
            file.failWrite(out)
            throw e
        }
    }

    private fun state(context: Context) = context.getSharedPreferences("state", Context.MODE_PRIVATE)

    fun saveLast(context: Context, url: String) = state(context).edit().putString("last", url).apply()

    /** The station played last, or the first one; null when the list is empty. */
    fun last(context: Context): Station? {
        val url = state(context).getString("last", null)
        val stations = load(context)
        return stations.find { it.url == url } ?: stations.firstOrNull()
    }
}
