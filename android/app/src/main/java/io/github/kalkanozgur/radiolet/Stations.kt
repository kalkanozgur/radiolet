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
Radio Paradise Rock | https://stream.radioparadise.com/rock-192
ROCK FM | https://rockfm.rockfm.com.tr:9450/stream
Rock Antenne Classic | https://stream.rockantenne.de/classic-perlen/stream/mp3
SomaFM Left Coast 70s | https://ice2.somafm.com/seventies-128-mp3
SomaFM Underground 80s | https://ice6.somafm.com/u80s-128-mp3
Radyo Eksen | https://dygedge.radyotvonline.net/radyoeksen/playlist.m3u8
Türk Rock FM | https://yayin5.radyohizmeti.com/8090/stream;
Radyo Sputnik | https://icecast-rian.cdnvideo.ru/voicestm
CGTN Türk Radyo | https://criturk.radyotvonline.net/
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

    /** A list file from anywhere; what is not UTF-8 is no list. */
    @Throws(IOException::class)
    fun fromFile(bytes: ByteArray): List<Station> =
        parse(bytes.decodeToString(throwOnInvalidSequence = true)).mapNotNull { fromInput(it.name, it.url) }.distinctBy { it.url }

    fun toText(stations: List<Station>) = stations.joinToString("", transform = ::toLine)

    private val AFTER_LINE_END = Regex("(?<=\\n)|(?<=\\r)(?!\\n)")

    /** [text] with its station lines changed into [stations]; comments and other lines stay as they are. */
    fun merged(text: String, stations: List<Station>): String {
        val body = text.removePrefix("\uFEFF")
        // Split where lines() does, so that the slots are what parse() reads.
        val lines = body.split(AFTER_LINE_END).toMutableList()
        val slots = lines.indices.filter { parseLine(lines[it].trimEnd('\r', '\n')) != null }
        val old = parse(body)
        if (stations.size < old.size) {
            // Taken out first, so that the ones that stay do not slide into another group.
            var next = 0
            val gone = old.indices.filter { i -> (old[i].url != stations.getOrNull(next)?.url).also { if (!it) next++ } }
            if (next == stations.size) {
                for (i in gone) lines[slots[i]] = ""
                return text.substring(0, text.length - body.length) + merged(lines.joinToString(""), stations)
            }
        }
        val most = minOf(old.size, stations.size)
        var head = 0
        while (head < most && old[head] == stations[head]) head++
        var tail = 0
        while (tail < most - head && old[old.lastIndex - tail] == stations[stations.lastIndex - tail]) tail++
        val gone = old.size - head - tail
        val come = stations.size - head - tail
        val paired = minOf(gone, come)
        for (i in head until head + paired) {
            if (old[i] == stations[i]) continue
            val line = lines[slots[i]]
            lines[slots[i]] = toLine(stations[i]).removeSuffix("\n") + line.substring(line.trimEnd('\r', '\n').length)
        }
        for (i in head + paired until head + gone) lines[slots[i]] = ""
        val more = toText(stations.subList(head + paired, head + come))
        var end = ""
        when {
            more.isEmpty() -> {}
            tail == 0 -> end = more
            paired > 0 -> lines[slots[head + paired - 1]] += more
            else -> lines[slots[old.size - tail]] = more + lines[slots[old.size - tail]]
        }
        var result = lines.joinToString("")
        if (end.isNotEmpty() && result.isNotEmpty() && result.last() != '\n' && result.last() != '\r') result += "\n"
        return text.substring(0, text.length - body.length) + result + end
    }

    private fun file(context: Context) = AtomicFile(File(context.filesDir, "stations.txt"))

    /** The list as it is stored, comments included. */
    fun text(context: Context): String = try {
        file(context).readFully().decodeToString()
    } catch (_: FileNotFoundException) {
        DEFAULTS.removePrefix("\n")
    }

    fun load(context: Context): List<Station> = parse(text(context))

    fun save(context: Context, stations: List<Station>) = write(context, merged(text(context), stations))

    fun write(context: Context, text: String) {
        val file = file(context)
        val out = file.startWrite()
        try {
            out.write(text.toByteArray())
            file.finishWrite(out)
        } catch (e: IOException) {
            file.failWrite(out)
            throw e
        }
    }

    /** Puts it at the end of the list, unless its address is there already. */
    @Throws(IOException::class)
    fun add(context: Context, station: Station) {
        val all = load(context)
        if (all.none { it.url == station.url }) save(context, all + station)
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
