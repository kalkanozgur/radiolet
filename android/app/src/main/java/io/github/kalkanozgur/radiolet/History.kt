package io.github.kalkanozgur.radiolet

import android.content.Context
import android.util.AtomicFile
import android.widget.Toast
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.text.Normalizer
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

data class Heard(val time: String, val station: String, val song: String, val facts: String = "")

/** The local time as the lists keep it. */
fun now(): String = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.ROOT).format(Date())

/** Songs heard and favorite songs, one tab separated line each, as the Windows app keeps them. */
object History {
    private const val KEPT = 200
    const val SONGS = "history.txt"
    const val FAVORITES = "favorites.txt"
    const val LISTS = "lists.txt"

    /** Told after a list was written, from whichever thread wrote it. */
    @Volatile
    var changed: (() -> Unit)? = null

    fun parse(text: String): List<Heard> = text.lines().mapNotNull {
        val part = it.split('\t', limit = 4)
        if (part.size < 3) null else Heard(part[0], part[1], part[2], part.getOrElse(3) { "" })
    }

    fun text(all: List<Heard>) = all.joinToString("") {
        listOf(it.time, it.station, it.song, it.facts).joinToString("\t").trimEnd('\t') + "\n"
    }

    /** Names come from the network and must not break the lines. */
    fun clean(text: String) = text.map { if (it.isISOControl()) ' ' else it }.joinToString("")

    /** What makes two titles the same song: stations differ in capitals and spaces. */
    fun normalize(text: String) = Normalizer.normalize(text, Normalizer.Form.NFC).replace('İ', 'i')
        .trim().lowercase(Locale.ROOT).replace(Regex("[\\s\\p{Z}]+"), " ")

    /**
     * The oldest first; a song heard again moves to the end and keeps its facts. Null when the same
     * song of the same station was just written.
     */
    fun added(all: List<Heard>, new: Heard): List<Heard>? {
        val last = all.lastOrNull()
        if (last?.song == new.song && last.station == new.station) return null
        val facts = all.lastOrNull { normalize(it.song) == normalize(new.song) }?.facts.orEmpty()
        // Copies written by older versions go too.
        return (all + new.copy(facts = facts)).asReversed().distinctBy { normalize(it.song) }.asReversed().takeLast(KEPT)
    }

    /** Genre and year for the last time the song was heard. */
    fun described(all: List<Heard>, song: String, facts: String): List<Heard> {
        val at = all.indexOfLast { it.song == song }
        return all.mapIndexed { i, heard -> if (i == at) heard.copy(facts = clean(facts)) else heard }
    }

    /** With the song added, or taken out; a song is a favorite once. */
    fun toggled(all: List<Heard>, new: Heard): List<Heard> {
        val others = all.filter { normalize(it.song) != normalize(new.song) }
        return if (others.size == all.size) all + new else others
    }

    private fun file(context: Context, name: String) = AtomicFile(File(context.filesDir, name))

    private fun readText(context: Context, name: String) = try {
        file(context, name).readFully().decodeToString()
    } catch (_: IOException) {
        ""
    }

    private fun read(context: Context, name: String) = parse(readText(context, name))

    /** A lost line does no harm, so a failed write is ignored. */
    private fun write(context: Context, name: String, all: List<Heard>) = writeText(context, name, text(all))

    private fun writeText(context: Context, name: String, text: String) {
        try {
            put(context, name, text)
        } catch (_: IOException) {
        }
        written(context)
    }

    private fun written(context: Context) {
        changed?.invoke()
        Account.listChanged(context)
    }

    /** One of the files as it is; empty when there is none, and an error when it cannot be read. */
    fun load(context: Context, name: String) = try {
        file(context, name).readFully().decodeToString()
    } catch (_: FileNotFoundException) {
        ""
    }

    fun put(context: Context, name: String, text: String) = put(file(context, name), text)

    /** The old text stays when it cannot be written. */
    fun put(file: AtomicFile, text: String) {
        val out = file.startWrite()
        try {
            out.write(text.toByteArray())
            file.finishWrite(out)
        } catch (e: IOException) {
            file.failWrite(out)
            throw e
        }
    }

    fun songs(context: Context) = read(context, SONGS)

    fun favorites(context: Context) = read(context, FAVORITES)

    fun lists(context: Context) = SongLists.read(readText(context, LISTS))

    /** A list may be the only place of a song: a file that cannot be read stays as it is, and a failure is told. */
    fun changeLists(context: Context, change: (List<SongList>) -> List<SongList>) {
        try {
            put(context, LISTS, SongLists.text(change(SongLists.read(load(context, LISTS)))))
        } catch (e: IOException) {
            Toast.makeText(context, context.getString(R.string.write_failed, e.message), Toast.LENGTH_LONG).show()
        }
        written(context)
    }

    /** The genre and year of [heard], or else those known from the history. */
    fun withFacts(context: Context, heard: Heard) =
        if (heard.facts.isNotEmpty()) heard else heard.copy(facts = songs(context).lastOrNull { it.song == heard.song }?.facts.orEmpty())

    fun add(context: Context, heard: Heard) {
        added(songs(context), heard)?.let { write(context, SONGS, it) }
    }

    /** Genre and year from when the song was heard before; empty when they are not known. */
    fun factsOf(context: Context, song: String) =
        (songs(context) + favorites(context)).lastOrNull { it.facts.isNotEmpty() && normalize(it.song) == normalize(song) }?.facts.orEmpty()

    fun describe(context: Context, song: String, facts: String) =
        write(context, SONGS, described(songs(context), clean(song), facts))

    fun isFavorite(context: Context, song: String) = favorites(context).any { normalize(it.song) == normalize(clean(song)) }

    /** With the genre and year known from the history, which outlive it there. */
    fun toggle(context: Context, heard: Heard) {
        write(context, FAVORITES, toggled(favorites(context), withFacts(context, heard)))
    }

    fun clear(context: Context) {
        file(context, SONGS).delete()
        Covers.prune(context)
    }
}
