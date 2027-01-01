package io.github.kalkanozgur.radiolet

import android.annotation.SuppressLint
import android.app.AlertDialog
import android.graphics.Bitmap
import android.os.Bundle
import android.util.LruCache
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.ListView
import android.widget.PopupMenu
import android.widget.TextView
import org.json.JSONException
import java.io.File
import java.io.IOException
import kotlin.concurrent.thread

/** The songs heard, the favorite ones, and what the station says it played. */
class HistoryActivity : Screen() {
    /** The id of the chosen tab. */
    private var tab = R.id.all
    private val favorites get() = tab == R.id.favorites

    /** The list that the second tab shows; null is the favorites. */
    private var list: String? = null

    /** What the station played, and the line above it; without an answer, null: what was heard of it here. */
    private var played: List<Heard>? = null
    private var note = ""
    private var question = 0
    private var shown = emptyList<Heard>()
    private var liked = emptySet<String>()

    /** A few screens of covers by song; each is about 125 pixels square. */
    private val covers = LruCache<String, Bitmap>(40)

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.history)
        for (id in TABS) {
            findViewById<View>(id).setOnClickListener { if (id == R.id.favorites && favorites) openLists(it) else open(id) }
        }
        list = state?.getString(LIST)
        findViewById<View>(R.id.clear).setOnClickListener {
            History.clear(this)
            fill()
        }
        findViewById<View>(R.id.spotify).setOnClickListener {
            Settings.openBrowser(this, Share.favoritesLink(shown.map { it.song }))
        }
        val view = findViewById<ListView>(R.id.list)
        view.emptyView = findViewById(R.id.empty)
        view.adapter = rows
        // The ids of a new build may differ, so the place is kept.
        open(TABS[state?.getInt(TAB) ?: 0])
        val remote = resources.getBoolean(R.bool.remote)
        // A remote has nothing to search with, and cannot reach the button inside a row.
        view.setOnItemClickListener { _, _, position, _ ->
            if (remote) toggle(shown[position]) else Settings.searchSong(this, shown[position].song)
        }
        view.setOnItemLongClickListener { _, row, position, _ ->
            val heard = shown[position]
            // A television has nothing to copy or share with, so there only the lists are left.
            if (remote) addToList(heard) else Share.openSongMenu(this, row, heard) { cover(heard) }
            true
        }
    }

    /** Songs keep coming while the list is open. */
    override fun onResume() {
        super.onResume()
        History.changed = { runOnUiThread(::fill) }
        fill()
    }

    override fun onPause() {
        History.changed = null
        super.onPause()
    }

    override fun onSaveInstanceState(state: Bundle) {
        super.onSaveInstanceState(state)
        state.putInt(TAB, TABS.indexOf(tab))
        state.putString(LIST, list)
    }

    private fun open(id: Int) {
        tab = id
        if (id == R.id.on_air) askStation()
        fill()
    }

    private fun show(id: String?) {
        list = id
        fill()
    }

    /** The menu of the second tab: which list it shows, and what can be done with them. */
    private fun openLists(anchor: View) {
        val all = History.lists(this)
        val own = all.find { it.id == list }
        PopupMenu(this, anchor).apply {
            fun item(text: CharSequence, action: () -> Unit) = menu.add(text).setOnMenuItemClickListener {
                action()
                true
            }
            fun choice(text: CharSequence, id: String?) = item(text) { show(id) }.setCheckable(true).setChecked(id == own?.id)
            choice(getString(R.string.favorites), null)
            for (each in all) choice(each.name, each.id)
            item(getString(R.string.new_list)) { newList(null, ::show) }
            if (own != null) {
                item(getString(R.string.rename_list)) {
                    askName(R.string.list_name, own.name) { name ->
                        History.changeLists(this@HistoryActivity) { SongLists.renamed(it, own.id, name) }
                    }
                }
                item(getString(R.string.delete_list)) { deleteList(own) }
            }
            show()
        }
    }

    private fun deleteList(own: SongList) {
        fun delete() {
            History.changeLists(this) { SongLists.deleted(it, own.id) }
            show(null)
        }
        if (own.songs.isEmpty()) return delete()
        AlertDialog.Builder(this)
            .setMessage(getString(R.string.delete_question, own.name))
            .setPositiveButton(R.string.delete) { _, _ -> delete() }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private val station get() = intent.getStringExtra(STATION).orEmpty()

    private fun askStation() {
        val mine = ++question
        val source = intent.getStringExtra(URL)?.let(::songSource)
        played = null
        note = getString(R.string.heard_here, station)
        if (source == null) return
        played = emptyList()
        note = getString(R.string.searching)
        thread {
            val found = try {
                askPlayed(source, station)
            } catch (_: IOException) {
                null
            } catch (_: JSONException) {
                null
            }
            runOnUiThread {
                if (isDestroyed || mine != question) return@runOnUiThread
                played = found
                note = if (found == null) getString(R.string.no_station_list) else getString(R.string.played_by, station)
                fill()
            }
        }
    }

    /** When only a small one is kept, a larger one is asked for, for a moment, if songs may be sent; blocks. */
    private fun cover(heard: Heard): ByteArray? {
        val large = Covers.large(this, heard.song) ?: try {
            if (Settings.on(this, Settings.COVERS)) findTrack(heard.song, 3)?.let(::coverOf) else null
        } catch (_: IOException) {
            null
        } catch (_: JSONException) {
            null
        }
        return large ?: Covers.file(this, heard.song).takeIf(File::exists)?.readBytes()
    }

    private fun toggle(heard: Heard) {
        History.toggle(this, heard)
        fill()
    }

    @SuppressLint("SetTextI18n") // A name and a mark.
    private fun fill() {
        val kept = History.favorites(this)
        liked = kept.map { it.song }.toSet()
        val onAir = tab == R.id.on_air
        val own = History.lists(this).find { it.id == list }
        findViewById<TextView>(R.id.favorites).text = "${own?.name ?: getString(R.string.favorites)} ▾"
        shown = when {
            favorites -> (own?.songs ?: kept).asReversed()
            onAir -> played ?: History.songs(this).filter { it.station == History.clean(station) }.asReversed()
            else -> History.songs(this).asReversed()
        }
        for (id in TABS) findViewById<View>(id).isActivated = id == tab
        findViewById<TextView>(R.id.note).run {
            text = note
            visibility = if (onAir) View.VISIBLE else View.GONE
        }
        // Clearing the history leaves the favorites alone.
        // The playlist needs typing, which a remote cannot do.
        val spotify = favorites && shown.isNotEmpty() && !resources.getBoolean(R.bool.remote)
        findViewById<View>(R.id.spotify).visibility = if (spotify) View.VISIBLE else View.GONE
        findViewById<View>(R.id.clear).visibility =
            if (spotify) View.GONE else if (tab != R.id.all) View.INVISIBLE else View.VISIBLE
        // An empty list of the station is one still asked for.
        findViewById<TextView>(R.id.empty).text = if (onAir && played != null) "" else getString(
            when {
                favorites -> if (own == null) R.string.no_favorites else R.string.no_list_songs
                !onAir && !Settings.on(this, Settings.SONG_HISTORY) -> R.string.history_off
                else -> R.string.no_songs
            },
        )
        rows.notifyDataSetChanged()
    }

    private val rows = object : BaseAdapter() {
        override fun getCount() = shown.size
        override fun getItem(position: Int) = shown[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, old: View?, parent: ViewGroup): View {
            val row = old ?: layoutInflater.inflate(R.layout.row_song, parent, false)
            val heard = shown[position]
            val cover = covers[heard.song]
                ?: Covers.row(this@HistoryActivity, heard.song)
                    ?.also { covers.put(heard.song, it) }
            row.findViewById<ImageView>(R.id.picture).setImageBitmap(cover)
            row.findViewById<TextView>(R.id.badge).text = if (cover == null) heard.station.take(1).uppercase() else ""
            row.findViewById<TextView>(R.id.name).text = heard.song
            row.findViewById<TextView>(R.id.detail).text =
                listOf(heard.station, heard.facts, heard.time.drop(5)).filter(String::isNotEmpty).joinToString(" · ")
            row.findViewById<ImageButton>(R.id.like).apply {
                val on = heard.song in liked
                setImageResource(if (on) R.drawable.ic_heart_filled else R.drawable.ic_heart)
                contentDescription = getString(if (on) R.string.unlike else R.string.like, heard.song)
                setOnClickListener { toggle(heard) }
                if (!resources.getBoolean(R.bool.remote)) {
                    setOnLongClickListener {
                        setImageResource(R.drawable.ic_share)
                        ShareCard.send(this@HistoryActivity, Share.Item(true, heard.song), heard.station) { cover(heard) }
                        true
                    }
                }
            }
            return row
        }
    }

    companion object {
        const val STATION = "station"
        const val URL = "url"
        private const val TAB = "tab"
        private const val LIST = "list"
        private val TABS = intArrayOf(R.id.all, R.id.favorites, R.id.on_air)
    }
}
