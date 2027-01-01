package io.github.kalkanozgur.radiolet

import java.util.Locale

/** The lists of this device; the history is null when it is not synced. */
data class Local(
    val favorites: List<Heard> = emptyList(),
    val lists: List<SongList> = emptyList(),
    val history: List<Heard>? = null,
    val loudness: Map<String, Level> = emptyMap(),
)

/**
 * Joins what the devices of one account wrote, and what this one makes of its own lists. The format and its
 * rules: docs/data-format.md; the same as web/app/sync.js and software/src/sync.rs, with the same cases.
 */
object Sync {
    /** Bytes of a file; a longer one is neither read nor written. */
    const val LIMIT = 1_000_000
    private const val DAY = 86_400_000L

    /** The newest that stay, of the kinds that would grow without end. */
    private val KEPT = mapOf("heard" to 200, "loud" to 500)

    private val TIME = Regex("\\d{1,15}")
    private val ID = Regex("[0-9a-f]{16}")
    private val LUFS = Regex("-\\d{1,2}(\\.\\d)?")
    private val SECONDS = Regex("\\d{1,5}")
    private val ADDRESS = Regex("https?://[^\\s/?#]\\S*")
    private val HEAD = Regex("radiolet-sync\t1\t[0-9a-f]{16}\t[^\t]*")

    /** Who writes, when, and how its lists write a time. */
    class Writer(val device: String, val now: Long, val ms: (String) -> Long?)

    private class Entry(val time: Long, val device: String, val plus: Boolean, val kind: String, val key: String, val line: String) {
        val id get() = "$kind\t$key"
        val fields get() = line.split('\t').drop(5)
    }

    /** By code points, as the other platforms do; Kotlin itself compares halves of them. */
    private fun compare(a: String, b: String): Int {
        var at = 0
        while (at < a.length && at < b.length) {
            val x = a.codePointAt(at)
            val y = b.codePointAt(at)
            if (x != y) return x.compareTo(y)
            at += Character.charCount(x)
        }
        return a.length.compareTo(b.length)
    }

    private val newer = Comparator<Entry> { a, b ->
        a.time.compareTo(b.time).takeIf { it != 0 } ?: compare(a.device, b.device).takeIf { it != 0 } ?: compare(a.line, b.line)
    }

    private fun isSong(key: String, song: String) = key.isNotEmpty() && History.normalize(song) == key

    /** The lines come from a file, so only what has the expected shape is kept. */
    private fun parseLine(line: String, now: Long): Entry? {
        if (line.any { it.isISOControl() && it != '\t' }) return null
        val part = line.split('\t')
        if (part.size < 5 || !TIME.matches(part[0]) || !ID.matches(part[1]) || part[2] !in setOf("+", "-")) return null
        val time = part[0].toLong()
        if (time > now + DAY) return null
        val plus = part[2] == "+"
        val (kind, key) = part.subList(3, 5)
        val fields = part.drop(5)
        fun saved(song: String) = fields.size == 4 && TIME.matches(fields[0]) && isSong(song, fields[2])
        val goodKey = when (kind) {
            "fav", "heard" -> key.isNotEmpty()
            "list" -> ID.matches(key)
            "in" -> key.length > 17 && ID.matches(key.take(16)) && key[16] == ' '
            // A clearing cannot be taken back.
            "forget" -> key == "heard" && plus
            "loud" -> ADDRESS.matches(key)
            else -> false
        }
        val goodFields = if (!plus) fields.isEmpty() else when (kind) {
            "fav" -> saved(key)
            "list" -> fields.size == 1 && fields[0].isNotBlank()
            "in" -> saved(key.drop(17))
            "heard" -> fields.size == 3 && isSong(key, fields[1])
            "loud" -> fields.size == 2 && LUFS.matches(fields[0]) && SECONDS.matches(fields[1])
            else -> fields.isEmpty()
        }
        return if (goodKey && goodFields) Entry(time, part[1], plus, kind, key, line) else null
    }

    private fun join(entries: Iterable<Entry>): List<String> {
        val all = HashMap<String, Entry>()
        for (entry in entries) {
            val known = all[entry.id]
            if (known == null || newer.compare(entry, known) > 0) all[entry.id] = entry
        }
        val forgotten = all["forget\theard"]?.time ?: -1
        all.values.removeAll { it.kind == "heard" && it.time <= forgotten }
        for ((kind, most) in KEPT) {
            // What was taken out stays known, or an old copy would bring it back.
            val old = all.values.filter { it.kind == kind && it.plus }.sortedWith(newer).dropLast(most)
            all.values.removeAll(old.toSet())
        }
        return all.values.sortedWith { a, b -> compare(a.id, b.id) }.map { it.line }
    }

    /** The joined lines of all the files, in any order of them; [now] is the time of the server. */
    fun merge(files: List<String>, now: Long): List<String> = join(
        files.flatMap { file ->
            val lines = file.split('\n').map { it.removeSuffix("\r") }
            if (HEAD.matches(lines[0])) lines.drop(1).mapNotNull { parseLine(it, now) } else emptyList()
        },
    )

    /** A whole file of this device. */
    fun fileOf(device: String, lines: List<String>) = "radiolet-sync\t1\t$device\tAndroid\n" + lines.joinToString("") { "$it\n" }

    private fun bySong(songs: List<Heard>) = songs.associateBy { History.normalize(History.clean(it.song)) } - ""

    private class Book(lines: List<String>, private val by: Writer) {
        val known = lines.mapNotNull { parseLine(it, by.now) }.associateByTo(HashMap()) { it.id }

        fun get(kind: String, key: String) = known["$kind\t$key"]

        fun has(kind: String, key: String) = get(kind, key)?.plus == true

        fun put(sign: String, kind: String, key: String, fields: List<String> = emptyList(), time: Long = by.now) {
            val at = maxOf(time, (get(kind, key)?.time ?: -1) + 1)
            val line = (listOf("$at", by.device, sign, kind, key) + fields.map(History::clean)).joinToString("\t")
            parseLine(line, by.now)?.let { known[it.id] = it }
        }

        fun songs(kind: String, prefix: String, mine: List<Heard>, before: List<Heard>) {
            val new = bySong(mine)
            val old = bySong(before)
            for ((key, song) in new) {
                if (key in old || has(kind, prefix + key)) continue
                val added = minOf(by.ms(song.time) ?: by.now, by.now)
                put("+", kind, prefix + key, listOf("$added", song.station, song.song, song.facts))
            }
            for (key in old.keys) if (key !in new && has(kind, prefix + key)) put("-", kind, prefix + key)
        }
    }

    /** The lines with what changed between [seen] and [local]. */
    fun changes(lines: List<String>, local: Local, seen: Local, by: Writer): List<String> {
        val book = Book(lines, by)
        book.songs("fav", "", local.favorites, seen.favorites)
        val before = seen.lists.associateBy { it.id }
        for (list in local.lists) {
            val old = before[list.id]
            if (!book.has("list", list.id) || old != null && old.name != list.name) book.put("+", "list", list.id, listOf(list.name))
            book.songs("in", "${list.id} ", list.songs, old?.songs.orEmpty())
        }
        for (id in before.keys - local.lists.map { it.id }.toSet()) if (book.has("list", id)) book.put("-", "list", id)

        if (local.history != null) heard(book, local.history, seen.history.orEmpty(), by)

        // With as many as stay, one more would push out another, which its device would then bring again.
        var room = KEPT.getValue("loud") - book.known.values.count { it.kind == "loud" && it.plus }
        for ((url, level) in local.loudness) {
            if (level.seconds <= 0) continue
            // Only a longer measurement: two devices would take turns with their own forever.
            val known = book.get("loud", url)?.takeIf { it.plus }?.fields?.get(1)?.toInt()
            if (known == null && --room < 0) continue
            if (known == null || level.seconds > known) {
                book.put("+", "loud", url, listOf("%.1f".format(Locale.ROOT, level.lufs), "${level.seconds}"))
            }
        }
        return join(book.known.values)
    }

    private fun heard(book: Book, mine: List<Heard>, before: List<Heard>, by: Writer) {
        val old = bySong(before)
        var least = (book.get("forget", "heard")?.time ?: -1) + 1
        for ((key, song) in bySong(mine)) {
            val was = old[key]
            val line = book.get("heard", key)
            val fields = listOf(song.station, song.song, song.facts)
            if (was?.time != song.time) {
                // The minute alone would put a song heard just now before a clearing of the same minute.
                val at = by.ms(song.time) ?: by.now
                val time = maxOf(if (by.now - at < 120_000) by.now else at, least)
                if (line == null || !line.plus || line.time < time) book.put("+", "heard", key, fields, time)
                least = time + 1
            } else if (line?.plus == true && History.clean(was.facts) != History.clean(song.facts)) {
                book.put("+", "heard", key, fields, line.time + 1)
            }
        }
    }

    private fun kindOf(line: String) = line.split('\t', limit = 5).getOrNull(3)

    /** The lines after the history was cleared here: nothing heard up to now comes back, whatever its clock said. */
    fun cleared(lines: List<String>, device: String, now: Long): List<String> {
        val times = lines.filter { kindOf(it) == "heard" || kindOf(it) == "forget" }.map { it.substringBefore('\t').toLong() + 1 }
        val time = maxOf(now, times.maxOrNull() ?: 0)
        return join((lines + "$time\t$device\t+\tforget\theard").mapNotNull { parseLine(it, now) })
    }

    /** What another device must not get from one that does not sync its history. */
    fun withoutHistory(lines: List<String>) = lines.filter { kindOf(it) != "heard" }

    /** The lists of this device after the lines; [text] writes a time as its lists keep it. */
    fun apply(lines: List<String>, local: Local, text: (Long) -> String): Local {
        val all = lines.mapNotNull { parseLine(it, Long.MAX_VALUE - DAY) }.filter { it.plus }
            .sortedWith { a, b -> a.time.compareTo(b.time).takeIf { it != 0 } ?: compare(a.key, b.key) }
        fun of(kind: String) = all.filter { it.kind == kind }
        fun songs(entries: List<Entry>) = entries
            .sortedWith { a, b -> a.fields[0].toLong().compareTo(b.fields[0].toLong()).takeIf { it != 0 } ?: compare(a.key, b.key) }
            .map { it.fields.let { (time, station, song, facts) -> Heard(text(time.toLong()), station, song, facts) } }
        val inLists = of("in")
        val place = local.lists.withIndex().associate { (i, list) -> list.id to i }
        val loudness = LinkedHashMap(local.loudness)
        for (entry in of("loud")) {
            val (lufs, seconds) = entry.fields
            val old = loudness[entry.key] ?: Level()
            if (old.seconds < seconds.toInt()) loudness[entry.key] = old.copy(lufs = lufs.toDouble(), seconds = seconds.toInt())
        }
        return Local(
            songs(of("fav")),
            // The sort keeps the order of those that are new here.
            of("list").sortedBy { place[it.key] ?: Int.MAX_VALUE }
                .map { list -> SongList(list.key, list.fields[0], songs(inLists.filter { it.key.startsWith(list.key) })) },
            local.history?.let { of("heard").map { it.fields.let { (station, song, facts) -> Heard(text(it.time), station, song, facts) } } },
            loudness,
        )
    }
}
