package io.github.kalkanozgur.radiolet

data class SongList(val id: String, val name: String, val songs: List<Heard> = emptyList())

/** The lists of songs besides the favorites, as `lists.txt` keeps them (docs/data-format.md §2). */
object SongLists {
    const val MOST = 12
    private const val MARK = "@list"
    private val ID = Regex("[0-9a-f]{16}")

    /** What has not the right shape is left out, and the second part of a list joins the first. */
    fun read(text: String): List<SongList> {
        val all = linkedMapOf<String, Pair<String, MutableList<Heard>>>()
        var songs: MutableList<Heard>? = null
        for (line in text.removePrefix("\uFEFF").lines()) {
            val part = line.split('\t')
            if (part[0] == MARK) {
                val id = part.getOrNull(1)?.takeIf(ID::matches)
                val name = part.getOrNull(2)?.let(Stations::cleanName)
                songs = if (id == null || name == null) null else all.getOrPut(id) { name to mutableListOf() }.second
            } else {
                songs?.addAll(History.parse(line))
            }
        }
        return all.map { (id, list) -> SongList(id, list.first, list.second.distinctBy { History.normalize(it.song) }) }
    }

    fun text(all: List<SongList>) = all.joinToString("") { "$MARK\t${it.id}\t${it.name}\n" + History.text(it.songs) }

    fun newId() = "%016x".format(java.util.Random().nextLong())

    /** With a new empty list at the end; unchanged without a name or with [MOST] there. */
    fun added(all: List<SongList>, id: String, name: String): List<SongList> {
        val clean = Stations.cleanName(name)
        return if (clean == null || all.size >= MOST) all else all + SongList(id, clean)
    }

    fun renamed(all: List<SongList>, id: String, name: String): List<SongList> {
        val clean = Stations.cleanName(name) ?: return all
        return all.map { if (it.id == id) it.copy(name = clean) else it }
    }

    fun deleted(all: List<SongList>, id: String) = all.filter { it.id != id }

    fun candidates(list: SongList, history: List<Heard>, favorites: List<Heard>): List<Heard> {
        val seen = list.songs.mapTo(mutableSetOf()) { History.normalize(it.song) }
        val recent = (history.asReversed() + favorites.asReversed()).sortedByDescending { it.time }
        val facts = mutableMapOf<String, String>()
        for (song in recent) {
            if (song.facts.isNotEmpty()) facts.getOrPut(History.normalize(song.song)) { song.facts }
        }
        return recent.mapNotNull {
            val key = History.normalize(it.song)
            if (seen.add(key)) it.copy(facts = facts[key].orEmpty()) else null
        }
    }

    fun has(list: SongList, song: String) = History.normalize(song).let { key -> list.songs.any { History.normalize(it.song) == key } }

    /** The song at the end of the list; one that is there already stays as it was. */
    fun put(all: List<SongList>, id: String, song: Heard) =
        all.map { if (it.id == id && !has(it, song.song)) it.copy(songs = it.songs + song) else it }

    fun taken(all: List<SongList>, id: String, song: String): List<SongList> {
        val key = History.normalize(song)
        return all.map { list -> if (list.id == id) list.copy(songs = list.songs.filter { History.normalize(it.song) != key }) else list }
    }
}
