package io.github.kalkanozgur.radiolet

import android.content.Context
import android.util.AtomicFile
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException

data class Station(val name: String, val url: String)

/** The main list has no name. */
data class Group(val name: String, val stations: List<Station>)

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

    /** In the order shown: the main list, then the groups; parts of the same name are one. */
    fun grouped(text: String): List<Group> {
        val groups = linkedMapOf("" to ("" to mutableListOf<Station>()))
        var now = groups.getValue("")
        for (line in text.removePrefix("\uFEFF").lines()) {
            val name = groupLine(line)
            if (name != null) {
                now = groups.getOrPut(History.normalize(name)) { name to mutableListOf() }
            } else {
                parseLine(line)?.let(now.second::add)
            }
        }
        return groups.values.map { Group(it.first, it.second) }
    }

    fun parse(text: String): List<Station> = grouped(text).flatMap { it.stations }

    /** A group or list name as it is stored; null when nothing is left of it. */
    fun cleanName(typed: String): String? {
        val clean = History.clean(typed).trim()
        val short = if (clean.codePointCount(0, clean.length) > 40) clean.substring(0, clean.offsetByCodePoints(0, 40)) else clean
        return short.trimEnd().ifEmpty { null }
    }

    /** The name on a group's line; without one it is a comment like any other. */
    private fun groupLine(line: String): String? {
        val mark = line.trimStart().takeIf { it.startsWith('#') }?.drop(1)?.trimStart() ?: return null
        return if (mark.startsWith("@group:")) cleanName(mark.removePrefix("@group:")) else null
    }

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

    private fun lineEnd(line: String) = line.substring(line.trimEnd('\r', '\n').length)

    /** Changes the lines of [text], each with its end; the mark of the encoding stays before them. */
    private fun edited(text: String, change: (MutableList<String>) -> Unit): String {
        val body = text.removePrefix("\uFEFF")
        // Split where lines() does, so that these are the lines that are read.
        val lines = body.split(AFTER_LINE_END).filter { it.isNotEmpty() }.toMutableList()
        if (lines.isNotEmpty() && lineEnd(lines.last()).isEmpty()) lines[lines.lastIndex] += if ("\r\n" in body) "\r\n" else "\n"
        change(lines)
        return text.substring(0, text.length - body.length) + lines.joinToString("")
    }

    /** The group each line belongs to, as it is compared. */
    private fun keys(lines: List<String>): List<String> {
        var now = ""
        return lines.map { line ->
            groupLine(line)?.let { now = History.normalize(it) }
            now
        }
    }

    /** Puts a station's line after the last one of a group. */
    private fun insert(lines: MutableList<String>, line: String, group: String) {
        val name = cleanName(group).orEmpty()
        val wanted = History.normalize(name)
        val keys = keys(lines)
        val inside = lines.indices.filter { keys[it] == wanted }
        val last = inside.lastOrNull { parseLine(lines[it]) != null }
        val first = lines.indexOfFirst { groupLine(it) != null }
        val named = inside.firstOrNull { groupLine(lines[it]) != null }
        val at = when {
            wanted.isEmpty() && first < 0 -> lines.size
            last != null -> last + 1
            wanted.isEmpty() -> first
            named != null -> named + 1
            else -> {
                lines.add("# @group: $name${lineEnd(line)}")
                lines.size
            }
        }
        lines.add(at, line)
    }

    /** With a new station at the end of a group; null when its address is there already. */
    fun added(text: String, station: Station, group: String = ""): String? {
        if (parse(text).any { it.url == station.url }) return null
        return edited(text) {
            val end = if (it.firstOrNull()?.endsWith("\r\n") == true) "\r\n" else "\n"
            insert(it, toLine(station).removeSuffix("\n") + end, group)
        }
    }

    private fun find(lines: List<String>, station: Station) = lines.indexOfFirst { parseLine(it) == station }

    fun replaced(text: String, old: Station, new: Station) = edited(text) {
        val at = find(it, old)
        if (at >= 0) it[at] = toLine(new).removeSuffix("\n") + lineEnd(it[at])
    }

    fun removed(text: String, station: Station) = edited(text) {
        val at = find(it, station)
        if (at >= 0) it.removeAt(at)
    }

    /** One up or down inside its group. */
    fun swapped(text: String, station: Station, up: Boolean) = edited(text) { lines ->
        val at = find(lines, station)
        if (at < 0) return@edited
        val keys = keys(lines)
        val range = if (up) at - 1 downTo 0 else at + 1..lines.lastIndex
        val other = range.firstOrNull { keys[it] == keys[at] && parseLine(lines[it]) != null } ?: return@edited
        lines[at] = lines[other].also { lines[other] = lines[at] }
    }

    /** All parts of a group go before the first part of the one above it; one down is the next one up. The main list stays first. */
    fun movedGroup(text: String, group: String, up: Boolean): String {
        val order = grouped(text).map { History.normalize(it.name) }
        val index = order.indexOf(History.normalize(group))
        val later = if (up) index else index + 1
        if (index <= 0 || later < 2 || later >= order.size) return text
        val moving = order[later]
        val anchor = order[later - 1]
        return edited(text) { lines ->
            val owners = keys(lines)
            val at = owners.indexOf(anchor)
            val parts = lines.filterIndexed { i, _ -> owners[i] == moving }
            val kept = lines.filterIndexed { i, _ -> owners[i] != moving }
            lines.clear()
            lines.addAll(kept)
            lines.addAll(at, parts)
        }
    }

    fun movedAll(text: String, stations: List<Station>, group: String): String {
        val target = grouped(text).firstOrNull { History.normalize(it.name) == History.normalize(group) }
        return stations.distinct().filterNot { it in target?.stations.orEmpty() }
            .fold(text) { current, station -> moved(current, station, group) }
    }

    /** To the end of another group, a new one if need be. */
    fun moved(text: String, station: Station, group: String) = edited(text) {
        val at = find(it, station)
        if (at >= 0) insert(it, it.removeAt(at), group)
    }

    /** A name that is there already takes the stations in. */
    fun renamedGroup(text: String, old: String, new: String): String {
        val name = cleanName(new) ?: return text
        val key = History.normalize(old)
        return edited(text) { lines ->
            for (i in lines.indices) {
                if (groupLine(lines[i])?.let(History::normalize) == key) lines[i] = "# @group: $name${lineEnd(lines[i])}"
            }
        }
    }

    /** Its stations go to the end of the main list, or they would end up in the group above. */
    fun withoutGroup(text: String, group: String) = edited(text) { lines ->
        val key = History.normalize(group)
        if (key.isEmpty()) return@edited
        val keys = keys(lines)
        val mine = lines.indices.filter { keys[it] == key }
        val homeless = mine.map { lines[it] }.filter { parseLine(it) != null }
        for (i in mine.asReversed()) if (parseLine(lines[i]) != null || groupLine(lines[i]) != null) lines.removeAt(i)
        for (line in homeless) insert(lines, line, "")
    }

    /** A file from elsewhere with its station lines cleaned; what would not load or is there twice goes. */
    fun cleaned(text: String) = edited(text) { lines ->
        val seen = HashSet<String>()
        val kept = lines.mapNotNull { line ->
            val found = parseLine(line) ?: return@mapNotNull line
            val clean = fromInput(found.name, found.url)?.takeIf { seen.add(it.url) } ?: return@mapNotNull null
            if (clean == found) line else toLine(clean).removeSuffix("\n") + lineEnd(line)
        }
        lines.clear()
        lines.addAll(kept)
    }

    private fun file(context: Context) = AtomicFile(File(context.filesDir, "stations.txt"))

    /** The list as it is stored, comments included. */
    fun text(context: Context): String = try {
        file(context).readFully().decodeToString()
    } catch (_: FileNotFoundException) {
        DEFAULTS.removePrefix("\n")
    }

    fun load(context: Context): List<Station> = parse(text(context))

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

    /** Puts it at the end of the main list, unless its address is there already. */
    @Throws(IOException::class)
    fun add(context: Context, station: Station) {
        added(text(context), station)?.let { write(context, it) }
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
