package io.github.kalkanozgur.radiolet

import android.content.ComponentName
import android.graphics.Typeface
import android.os.Bundle
import android.os.SystemClock
import android.text.Editable
import android.text.TextWatcher
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.ImageButton
import android.widget.ListView
import android.widget.TextView
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import org.json.JSONException
import java.io.IOException
import java.util.Locale
import kotlin.concurrent.thread

/* The waits of the Windows app (software/src/search.rs). */
private const val TYPING_MS = 400L

/** An answer this quick shows no sign of waiting, which would only flicker. */
private const val FADE_MS = 300L
private const val SLOW_MS = 3_000L
private const val GIVE_UP_MS = 15_000L

/** Finds stations: a tap listens to one, the plus puts it in the list; the page stays open for both. */
class SearchActivity : Screen(), Player.Listener {
    /** Stations, and what the line above them says. */
    private class Answer(val found: List<Found>, val line: String)

    private lateinit var query: EditText
    private lateinit var status: TextView
    private lateinit var list: ListView
    private lateinit var first: Button
    private lateinit var second: Button
    private lateinit var allow: View
    private lateinit var styles: Button
    private lateinit var byAddress: View
    private var searchId = 0

    /** The words Enter was pressed on; they are looked for as a genre and an artist too. */
    private var submitted = ""

    /** With an empty box: the popular stations instead of the suggested ones. */
    private var popular = false

    /** For typed words: only stations of this country. */
    private var homeOnly = false
    private val remote by lazy { resources.getBoolean(R.bool.remote) }
    private var connection: ListenableFuture<MediaController>? = null
    private var controller: MediaController? = null
    private var results = emptyList<Found>()

    /** The addresses in the list, and those heard to name their songs, for the marks on the results. */
    private var mine = emptySet<String>()
    private var singing = emptySet<String>()
    private val typed = Runnable { search(false) }
    private val fade = Runnable { list.alpha = 0.4f }
    private val slow = Runnable { status.setText(R.string.slow) }
    private val giveUp = Runnable {
        searchId++
        endWait()
        status.setText(R.string.search_failed)
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.search)
        query = findViewById(R.id.query)
        status = findViewById(R.id.status)
        list = findViewById(R.id.list)
        first = findViewById(R.id.first)
        second = findViewById(R.id.second)
        allow = findViewById(R.id.allow)
        styles = findViewById(R.id.styles)
        styles.setOnClickListener { pickStyles { search(false) } }
        byAddress = findViewById(R.id.by_address)
        byAddress.setOnClickListener { askStation(null) { add(Found(it, Info("", emptyList()))) } }
        list.adapter = rows
        // Enter on a keyboard or a remote reports both its press and its release.
        query.setOnEditorActionListener { _, _, key ->
            if (key == null || key.action == KeyEvent.ACTION_DOWN) search(true)
            true
        }
        list.setOnItemClickListener { _, _, position, _ -> listen(results[position]) }
        // A remote cannot reach the plus inside a row.
        list.setOnItemLongClickListener { _, _, position, _ ->
            add(results[position])
            true
        }
        first.setOnClickListener { choose(false) }
        second.setOnClickListener { choose(true) }
        allow.setOnClickListener {
            Settings.set(this, Settings.LISTENING, true)
            search(false)
        }
        // Emptying the box brings the two lists back.
        query.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(text: CharSequence, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(text: CharSequence, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(text: Editable) {
                query.removeCallbacks(typed)
                query.postDelayed(typed, if (text.isEmpty()) 0 else TYPING_MS)
            }
        })
        if (state == null) query.setText(intent.getStringExtra(QUERY))
        search(false)
    }

    override fun onStart() {
        super.onStart()
        val token = SessionToken(this, ComponentName(this, RadioService::class.java))
        val future = MediaController.Builder(this, token).buildAsync()
        connection = future
        future.addListener({
            if (connection === future && !future.isCancelled) {
                controller = future.get().also { it.addListener(this) }
                mark()
            }
        }, Runnable::run)
    }

    override fun onStop() {
        query.removeCallbacks(typed)
        connection?.let(MediaController::releaseFuture)
        connection = null
        controller = null
        super.onStop()
    }

    override fun onDestroy() {
        searchId++
        endWait()
        super.onDestroy()
    }

    /** Another station, or its first song. */
    override fun onEvents(player: Player, events: Player.Events) = mark()

    private fun mark() {
        mine = Stations.load(this).map { it.url }.toSet()
        singing = Titles.known(this)
        rows.notifyDataSetChanged()
    }

    private fun isPlaying(found: Found) =
        controller?.run { playWhenReady && currentMediaItem?.mediaId == found.station.url } == true

    private fun listen(found: Found) {
        val player = controller ?: return
        if (isPlaying(found)) return
        val station = Bundle().apply {
            putString(PREVIEW_NAME, found.station.name)
            putString(PREVIEW_URL, found.station.url)
        }
        player.sendCustomCommand(PREVIEW, station)
        // Kept, so that its country and genres are known if it is added later.
        Suggest.learn(this, found.station.url, found.info)
    }

    private fun add(found: Found): Boolean {
        val station = found.station
        try {
            Stations.add(this, station)
        } catch (e: IOException) {
            status.text = getString(R.string.write_failed, e.message)
            return false
        }
        Suggest.learn(this, station.url, found.info)
        // What is on already goes on; from now on it is a station of the list.
        if (controller?.currentMediaItem?.mediaId == station.url) Stations.saveLast(this, station.url)
        status.text = getString(R.string.listed, station.name)
        mark()
        return true
    }

    private fun country() = Locale.getDefault().country

    private fun words() = query.text.trim().toString()

    /** The buttons under the box are tabs while it is empty, and a country filter for a search. */
    private fun showTabs() {
        val empty = words().isEmpty()
        val home = Locale.Builder().setRegion(country()).build().getDisplayCountry(Look.locale(this))
        first.setText(if (empty) R.string.suggested else R.string.all_songs)
        second.text = when {
            !empty -> home
            home.isEmpty() -> getString(R.string.popular)
            else -> getString(R.string.popular_in, home)
        }
        second.visibility = if (empty || home.isNotEmpty()) View.VISIBLE else View.GONE
        byAddress.visibility = if (empty) View.VISIBLE else View.GONE
        // A television has the styles in its settings.
        styles.visibility = if (empty && !popular && !remote) View.VISIBLE else View.GONE
        styles.text =
            if (Settings.byHand(this)) getString(R.string.loved_styles, styleNames()) else getString(R.string.choose_styles)
        val chosen = if (empty) popular else homeOnly
        first.isActivated = !chosen
        second.isActivated = chosen
    }

    private fun choose(other: Boolean) {
        if (words().isEmpty()) popular = other else homeOnly = other
        // Another tab's rows would look like this one's.
        show(emptyList())
        search(false)
    }

    /** What is typed, or the chosen tab. [enter] with Enter; else the typing only paused and the keyboard stays. */
    private fun search(enter: Boolean) {
        query.removeCallbacks(typed)
        val words = words()
        if (words.length == 1) return
        if (enter) submitted = words
        showTabs()
        val country = country()
        val suggesting = words.isEmpty() && !popular
        // Suggestions are asked for where they would show.
        val ask = suggesting && !Settings.suggests(this)
        allow.visibility = if (ask) View.VISIBLE else View.GONE
        if (ask) {
            searchId++
            endWait()
            show(emptyList())
            status.setText(R.string.suggestions_off)
            return
        }
        if (enter) {
            getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(query.windowToken, 0)
        }
        // With a remote the next press has to land on the results, not in the text box.
        val media = controller?.currentMediaItem
        val song = media?.mediaMetadata?.title?.toString()?.takeIf { media.mediaMetadata.artist != null }.orEmpty()
        val heard = Suggest.recent(this)
        val broad = submitted == words
        load(enter) {
            when {
                suggesting -> suggested(country, song, media?.mediaId, heard)
                words.isEmpty() -> Answer(popularStations(country), getString(R.string.most_played))
                else -> {
                    val where = if (homeOnly) country else ""
                    val found = if (broad) {
                        val known = History.songs(this) + History.favorites(this)
                        Explore.search(words, where, known, Settings.on(this, Settings.COVERS))
                    } else {
                        searchStations(words, where)
                    }
                    val line = if (remote) R.string.found_hint else R.string.found
                    Answer(found, if (found.isEmpty()) "" else getString(line, found.size))
                }
            }
        }
    }

    private fun suggested(country: String, song: String, url: String?, heard: List<String>): Answer {
        val picks = Suggest.picks(this, country, song, url, heard)
        val line = when {
            picks.found.isEmpty() -> getString(R.string.nothing_yet)
            Settings.byHand(this) -> getString(R.string.by_styles)
            else -> getString(if (picks.fromList) R.string.by_list else R.string.by_history, picks.liked)
        }
        // The others are for the discovery to go on to.
        val page = picks.found.take(Variety.PAGE)
        Suggest.keepShown(this, page)
        return Answer(page, line)
    }

    private fun load(focus: Boolean, ask: () -> Answer) {
        val id = ++searchId
        endWait()
        status.setText(R.string.searching)
        list.postDelayed(fade, FADE_MS)
        list.postDelayed(slow, SLOW_MS)
        list.postDelayed(giveUp, GIVE_UP_MS)
        val began = SystemClock.elapsedRealtime()
        thread {
            val answer = try {
                ask()
            } catch (e: IOException) {
                TestLog.add("search failed: $e")
                Answer(emptyList(), getString(R.string.search_failed))
            } catch (e: JSONException) {
                TestLog.add("search failed: $e")
                Answer(emptyList(), getString(R.string.search_failed))
            }
            TestLog.add("search: ${answer.found.size} in ${SystemClock.elapsedRealtime() - began} ms")
            runOnUiThread {
                if (id != searchId) return@runOnUiThread
                endWait()
                show(answer.found)
                // Whoever finds nothing may know the address.
                if (answer.found.isEmpty()) byAddress.visibility = View.VISIBLE
                status.text = answer.line.ifEmpty { getString(R.string.no_result) }
                if (focus && answer.found.isNotEmpty()) list.requestFocus()
            }
        }
    }

    private fun endWait() {
        for (sign in listOf(fade, slow, giveUp)) list.removeCallbacks(sign)
        list.alpha = 1f
    }

    private fun show(found: List<Found>) {
        results = found
        mark()
        list.setSelection(0)
    }

    private val rows = object : BaseAdapter() {
        override fun getCount() = results.size
        override fun getItem(position: Int) = results[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, old: View?, parent: ViewGroup): View {
            val row = old ?: layoutInflater.inflate(R.layout.row_found, parent, false)
            val item = results[position]
            val playing = isPlaying(item)
            val added = item.station.url in mine
            row.findViewById<TextView>(R.id.badge).text =
                item.info.country.ifEmpty { item.station.name.take(1).uppercase(Locale.ROOT) }
            row.findViewById<TextView>(R.id.name).run {
                text = item.station.name
                setTypeface(null, if (playing) Typeface.BOLD else Typeface.NORMAL)
                isActivated = playing
            }
            val state = getString(R.string.playing).takeIf { playing }
            val listed = getString(R.string.in_list).takeIf { added }
            row.findViewById<TextView>(R.id.detail).text =
                listOfNotNull(state, item.detail.takeIf(String::isNotEmpty), listed).joinToString(" · ")
            row.findViewById<View>(R.id.note).visibility =
                if (item.station.url in singing) View.VISIBLE else View.GONE
            row.findViewById<ImageButton>(R.id.plus).run {
                visibility = if (remote) View.GONE else View.VISIBLE
                setImageResource(if (added) R.drawable.ic_check else R.drawable.ic_add)
                contentDescription = getString(if (added) R.string.listed else R.string.add_found, item.station.name)
                setOnClickListener { this@SearchActivity.add(item) }
            }
            return row
        }
    }

    companion object {
        /** What to search for at once, from a shared link. */
        const val QUERY = "query"
    }
}
