package io.github.kalkanozgur.radiolet

import android.graphics.Bitmap
import android.os.Bundle
import android.util.LruCache
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.ListView
import android.widget.TextView
import org.json.JSONException
import java.io.File
import java.io.IOException

/** The songs heard, and the favorite ones. */
class HistoryActivity : Screen() {
    private var favorites = false
    private var shown = emptyList<Heard>()
    private var liked = emptySet<String>()

    /** A few screens of covers by song; each is about 125 pixels square. */
    private val covers = LruCache<String, Bitmap>(40)

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.history)
        favorites = state?.getBoolean(TAB) == true
        findViewById<View>(R.id.all).setOnClickListener { open(false) }
        findViewById<View>(R.id.favorites).setOnClickListener { open(true) }
        findViewById<View>(R.id.clear).setOnClickListener {
            History.clear(this)
            fill()
        }
        findViewById<View>(R.id.spotify).setOnClickListener {
            Settings.openBrowser(this, Share.favoritesLink(shown.map { it.song }))
        }
        val list = findViewById<ListView>(R.id.list)
        list.emptyView = findViewById(R.id.empty)
        list.adapter = rows
        val remote = resources.getBoolean(R.bool.remote)
        // A remote has nothing to search with, and cannot reach the button inside a row.
        list.setOnItemClickListener { _, _, position, _ ->
            if (remote) toggle(shown[position]) else Settings.searchSong(this, shown[position].song)
        }
        if (!remote) {
            list.setOnItemLongClickListener { _, row, position, _ ->
                val heard = shown[position]
                Share.openSongMenu(this, row, heard.song, heard.station) { cover(heard) }
                true
            }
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
        state.putBoolean(TAB, favorites)
    }

    private fun open(tab: Boolean) {
        favorites = tab
        fill()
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

    private fun fill() {
        val kept = History.favorites(this)
        liked = kept.map { it.song }.toSet()
        shown = (if (favorites) kept else History.songs(this)).asReversed()
        findViewById<View>(R.id.all).isActivated = !favorites
        findViewById<View>(R.id.favorites).isActivated = favorites
        // Clearing the history leaves the favorites alone.
        // The playlist needs typing, which a remote cannot do.
        val spotify = favorites && kept.isNotEmpty() && !resources.getBoolean(R.bool.remote)
        findViewById<View>(R.id.spotify).visibility = if (spotify) View.VISIBLE else View.GONE
        findViewById<View>(R.id.clear).visibility =
            if (spotify) View.GONE else if (favorites) View.INVISIBLE else View.VISIBLE
        findViewById<TextView>(R.id.empty).setText(
            when {
                favorites -> R.string.no_favorites
                !Settings.on(this, Settings.SONG_HISTORY) -> R.string.history_off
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

    private companion object {
        const val TAB = "favorites"
    }
}
