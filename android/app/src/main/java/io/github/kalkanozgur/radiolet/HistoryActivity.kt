package io.github.kalkanozgur.radiolet

import android.annotation.SuppressLint
import android.app.AlertDialog
import android.graphics.Bitmap
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.util.LruCache
import android.view.View
import android.view.ViewGroup
import android.view.animation.DecelerateInterpolator
import android.widget.BaseAdapter
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.PopupMenu
import android.widget.TextView
import android.widget.Toast
import org.json.JSONException
import java.io.File
import java.io.IOException
import kotlin.concurrent.thread

/** The songs heard, the favorite ones, and what the station says it played. */
class HistoryActivity : Screen() {
    private val remote by lazy { resources.getBoolean(R.bool.remote) }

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

    /** Vertical place per page (tab and list id), kept in memory while the screen lives. */
    private val places = mutableMapOf<Pair<Int, String?>, Pair<Int, Int>>()
    private var shownPage: Pair<Int, String?>? = null
    private var lastTitle: String? = null
    private lateinit var listView: ListView
    private lateinit var swipe: SwipeFrame

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.history)
        for (id in TABS) {
            findViewById<View>(id).setOnClickListener {
                if (remote && id == R.id.favorites && favorites) openLists(it) else open(id)
            }
        }
        list = state?.getString(LIST)
        if (!remote) {
            findViewById<TextView>(R.id.favorites).setText(R.string.song_lists)
            findViewById<View>(R.id.new_list).setOnClickListener {
                newList(null) { id ->
                    show(id)
                    History.lists(this).find { it.id == id }?.let { addSongs(it, quiet = true) }
                }
            }
            findViewById<View>(R.id.list_more).setOnClickListener(::openLists)
        }
        swipe = findViewById(R.id.swipe)
        if (!remote) swipe.swiped = ::turn
        listView = findViewById(R.id.list)
        listView.emptyView = findViewById(R.id.empty)
        listView.adapter = rows
        // The ids of a new build may differ, so the place is kept.
        open(TABS[state?.getInt(TAB) ?: 0])
        // A remote has nothing to search with, and cannot reach the button inside a row.
        listView.setOnItemClickListener { _, _, position, _ ->
            if (remote) toggle(shown[position]) else Settings.searchSong(this, shown[position].song)
        }
        listView.setOnItemLongClickListener { _, row, position, _ ->
            swipe.cancel()
            val heard = shown[position]
            // A television has nothing to copy or share with, so there only the lists are left.
            if (remote) addToList(heard) else songMenu(row, heard)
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
        if (id != tab) saveScroll()
        tab = id
        if (id == R.id.on_air) askStation()
        fill()
    }

    private fun show(id: String?) {
        if (id != list) saveScroll()
        list = id
        fill()
    }

    private fun pageKey() = tab to list.takeIf { favorites }

    private fun pages(): List<Pair<Int, String?>> =
        listOf(R.id.all to null, R.id.favorites to null) +
            History.lists(this).map { R.id.favorites to it.id } +
            (R.id.on_air to null)

    private fun turn(by: Int) {
        val all = pages()
        val at = all.indexOf(pageKey()).takeIf { it >= 0 } ?: 1
        val to = at + by
        if (to !in all.indices) return
        val (nextTab, nextList) = all[to]
        saveScroll()
        tab = nextTab
        if (nextTab == R.id.favorites) list = nextList
        if (nextTab == R.id.on_air) askStation()
        fill()
        slide(by)
    }

    private fun saveScroll() {
        val key = shownPage ?: return
        places[key] = listView.firstVisiblePosition to (listView.getChildAt(0)?.top ?: 0)
    }

    private fun restoreScroll(page: Pair<Int, String?>) {
        val (position, top) = places[page] ?: (0 to 0)
        if (position in shown.indices) listView.setSelectionFromTop(position, top) else listView.setSelectionFromTop(0, 0)
    }

    private fun slide(by: Int) {
        swipe.animate().cancel()
        swipe.translationX = by * 24f * resources.displayMetrics.density
        swipe.alpha = 0f
        swipe.animate()
            .translationX(0f)
            .alpha(1f)
            .setDuration(150L)
            .setInterpolator(DecelerateInterpolator())
            .start()
    }

    private fun announcePage(own: SongList?) {
        val title = when (tab) {
            R.id.all -> getString(R.string.all_songs)
            R.id.on_air -> getString(R.string.on_air)
            else -> own?.name ?: getString(R.string.favorites)
        }
        if (title == lastTitle) return
        val changed = lastTitle != null
        lastTitle = title
        if (Build.VERSION.SDK_INT >= 28) {
            swipe.accessibilityPaneTitle = title
        } else if (changed) {
            @Suppress("DEPRECATION")
            swipe.announceForAccessibility(title)
        }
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
            if (remote) {
                choice(getString(R.string.favorites), null)
                for (each in all) choice(each.name, each.id)
                item(getString(R.string.new_list)) { newList(null, ::show) }
            } else if (shown.isNotEmpty()) {
                val export = menu.add(R.string.to_spotify)
                export.titleCondensed = getString(R.string.spotify)
                export.setOnMenuItemClickListener {
                    Settings.openBrowser(this@HistoryActivity, Share.favoritesLink(shown.map { it.song }))
                    true
                }
            }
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
            places.remove(R.id.favorites to own.id)
            list = null
            History.changeLists(this) { SongLists.deleted(it, own.id) }
            show(null)
        }
        if (own.songs.isEmpty()) return delete()
        AlertDialog.Builder(this)
            .setMessage(getString(if (remote) R.string.delete_question else R.string.delete_list_question, own.name))
            .setPositiveButton(R.string.delete) { _, _ -> delete() }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun songMenu(anchor: View, heard: Heard) {
        Share.openSongMenu(this, anchor, heard, list.takeIf { favorites }, ::fill) { cover(heard) }
    }

    private fun addSongs(own: SongList, quiet: Boolean = false) {
        val choices = SongLists.candidates(own, History.songs(this), History.favorites(this))
        if (choices.isEmpty()) {
            if (!quiet) Toast.makeText(this, R.string.nothing_to_add, Toast.LENGTH_SHORT).show()
            return
        }
        val checked = BooleanArray(choices.size)
        val dialog = AlertDialog.Builder(this)
            .setTitle(getString(R.string.add_songs_to, own.name))
            .setMultiChoiceItems(choices.map { it.song }.toTypedArray(), checked) { box, i, on ->
                checked[i] = on
                (box as AlertDialog).getButton(AlertDialog.BUTTON_POSITIVE).isEnabled = checked.any { it }
            }
            .setPositiveButton(R.string.add_chosen) { _, _ ->
                val chosen = choices.filterIndexed { i, _ -> checked[i] }.asReversed()
                History.changeLists(this) { all ->
                    // Otherwise fill reports the missing selection after this write.
                    if (all.none { it.id == own.id } && list != own.id) {
                        Toast.makeText(this, R.string.list_gone, Toast.LENGTH_SHORT).show()
                    }
                    all.map { current ->
                        if (current.id != own.id) current else current.copy(
                            songs = (current.songs + chosen).distinctBy { History.normalize(it.song) },
                        )
                    }
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).isEnabled = false
    }

    private var labels = emptyList<Pair<String?, String>>()
    private var selected: String? = null

    private fun listBar(all: List<SongList>, own: SongList?, count: Int) {
        val bar = findViewById<View>(R.id.list_bar)
        val add = findViewById<View>(R.id.add_songs)
        val opening = bar.visibility != View.VISIBLE
        bar.visibility = if (favorites) View.VISIBLE else View.GONE
        add.visibility = if (favorites && own != null) View.VISIBLE else View.GONE
        if (!favorites) return
        val name = getString(R.string.favorites)
        findViewById<View>(R.id.list_more).apply {
            contentDescription = getString(R.string.more, own?.name ?: name)
            isEnabled = own != null || count > 0
            alpha = if (isEnabled) 1f else 0.38f
        }
        if (own != null) add.setOnClickListener { addSongs(own) }
        val chips = findViewById<LinearLayout>(R.id.chips)
        val next = listOf(null to getString(R.string.with_count, name, count)) +
            all.map { it.id to getString(R.string.with_count, it.name, it.songs.size) }
        val changed = labels != next
        if (!opening && !changed && selected == list) return
        if (changed) {
            labels = next
            chips.removeAllViews()
            for ((id, label) in labels) {
                val chip = layoutInflater.inflate(R.layout.song_chip, chips, false) as TextView
                chip.text = label
                chip.contentDescription = label
                chip.setOnClickListener { show(id) }
                chips.addView(chip)
            }
        }
        selected = list
        for (i in labels.indices) {
            val chip = chips.getChildAt(i)
            chip.isActivated = labels[i].first == list
            chip.isSelected = chip.isActivated
            if (chip.isSelected) {
                fun reveal() {
                    if (chip.isSelected) chip.requestRectangleOnScreen(Rect(0, 0, chip.width, chip.height), true)
                }
                if (changed) chip.addOnLayoutChangeListener(object : View.OnLayoutChangeListener {
                    override fun onLayoutChange(
                        v: View, l: Int, t: Int, r: Int, b: Int, oldL: Int, oldT: Int, oldR: Int, oldB: Int,
                    ) {
                        v.removeOnLayoutChangeListener(this)
                        v.post { reveal() }
                    }
                }) else chip.post { reveal() }
            }
        }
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
        liked = kept.map { History.normalize(it.song) }.toSet()
        val onAir = tab == R.id.on_air
        val all = History.lists(this)
        val own = all.find { it.id == list }
        if (remote) {
            findViewById<TextView>(R.id.favorites).text = "${own?.name ?: getString(R.string.favorites)} ▾"
        } else {
            if (list != null && own == null) {
                list = null
                Toast.makeText(this, R.string.list_gone, Toast.LENGTH_SHORT).show()
            }
            listBar(all, own, kept.size)
        }
        shown = when {
            favorites -> (own?.songs ?: kept).asReversed()
            onAir -> played ?: History.songs(this).filter { it.station == History.clean(station) }.asReversed()
            else -> History.songs(this).asReversed()
        }
        for (id in TABS) findViewById<View>(id).apply {
            isActivated = id == tab
            if (!remote) isSelected = isActivated
        }
        findViewById<TextView>(R.id.note).run {
            text = note
            visibility = if (onAir) View.VISIBLE else View.GONE
        }
        // An empty list of the station is one still asked for.
        findViewById<TextView>(R.id.empty).text = if (onAir && played != null) "" else getString(
            when {
                favorites -> if (own == null) R.string.no_favorites else R.string.no_list_songs
                !onAir && !Settings.on(this, Settings.SONG_HISTORY) -> R.string.history_off
                else -> R.string.no_songs
            },
        )
        val page = pageKey()
        val switched = shownPage != null && shownPage != page
        shownPage = page
        if (!remote) announcePage(own)
        rows.notifyDataSetChanged()
        if (switched) restoreScroll(page)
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
                val on = History.normalize(heard.song) in liked
                setImageResource(if (on) R.drawable.ic_heart_filled else R.drawable.ic_heart)
                contentDescription = getString(if (on) R.string.unlike else R.string.like, heard.song)
                setOnClickListener { toggle(heard) }
                if (!remote) {
                    isSelected = on
                    setOnLongClickListener {
                        swipe.cancel()
                        setImageResource(R.drawable.ic_share)
                        ShareCard.send(this@HistoryActivity, Share.Item(true, heard.song), heard.station) { cover(heard) }
                        true
                    }
                }
            }
            if (!remote) row.findViewById<View>(R.id.song_more).apply {
                visibility = View.VISIBLE
                contentDescription = getString(R.string.more, heard.song)
                setOnClickListener { songMenu(it, heard) }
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
