package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.ComponentName
import android.graphics.Typeface
import android.os.Bundle
import android.view.KeyEvent
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.ArrayAdapter
import android.widget.EditText
import android.widget.ImageButton
import android.widget.ListView
import android.widget.TextView
import android.text.Editable
import android.text.TextWatcher
import android.view.View
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import java.util.Locale
import org.json.JSONException
import java.io.IOException
import kotlin.concurrent.thread

/** As long as the Windows app waits after the last typed letter. */
private const val TYPING_MS = 400L

/** Finds stations: a tap listens to one, the plus puts it in the list; the page stays open for both. */
class SearchActivity : Activity() {
    private lateinit var query: EditText
    private lateinit var status: TextView
    private lateinit var list: ListView
    private var searchId = 0
    private var suggesting = true
    private val remote by lazy { resources.getBoolean(R.bool.remote) }
    private var connection: ListenableFuture<MediaController>? = null
    private var controller: MediaController? = null

    /** The addresses in the list, for the mark on the results. */
    private var mine = emptySet<String>()

    /** The result being listened to. */
    private var tried: String? = null
    private val typed = Runnable { search(false) }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.search)
        query = findViewById(R.id.query)
        status = findViewById(R.id.status)
        list = findViewById(R.id.list)
        // Enter on a keyboard or a remote reports both its press and its release.
        query.setOnEditorActionListener { _, _, key ->
            if (key == null || key.action == KeyEvent.ACTION_DOWN) search(true)
            true
        }
        list.setOnItemClickListener { _, _, position, _ -> listen(list.getItemAtPosition(position) as Found) }
        // A remote cannot reach the plus inside a row.
        list.setOnItemLongClickListener { _, _, position, _ ->
            add(list.getItemAtPosition(position) as Found)
            true
        }
        findViewById<View>(R.id.suggested).setOnClickListener { browse(true) }
        findViewById<View>(R.id.popular).setOnClickListener { browse(false) }
        // Emptying the box brings the two lists back.
        query.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(text: CharSequence, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(text: CharSequence, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(text: Editable) {
                query.removeCallbacks(typed)
                if (text.isEmpty()) browse(suggesting) else query.postDelayed(typed, TYPING_MS)
            }
        })
        browse(true)
    }

    override fun onStart() {
        super.onStart()
        val token = SessionToken(this, ComponentName(this, RadioService::class.java))
        val future = MediaController.Builder(this, token).buildAsync()
        connection = future
        future.addListener({
            if (connection === future && !future.isCancelled) controller = future.get()
        }, Runnable::run)
    }

    override fun onStop() {
        query.removeCallbacks(typed)
        connection?.let(MediaController::releaseFuture)
        connection = null
        controller = null
        super.onStop()
    }

    private fun listen(found: Found) {
        val player = controller ?: return
        val station = Bundle().apply {
            putString(PREVIEW_NAME, found.station.name)
            putString(PREVIEW_URL, found.station.url)
        }
        player.sendCustomCommand(PREVIEW, station)
        // Kept, so that its country and genres are known if it is added later.
        Suggest.learn(this, found.station.url, found.info)
        tried = found.station.url
        (list.adapter as ArrayAdapter<*>).notifyDataSetChanged()
    }

    private fun add(found: Found) {
        val station = found.station
        try {
            Stations.add(this, station)
        } catch (e: IOException) {
            status.text = getString(R.string.write_failed, e.message)
            return
        }
        Suggest.learn(this, station.url, found.info)
        // What is on already goes on; from now on it is a station of the list.
        if (controller?.currentMediaItem?.mediaId == station.url) Stations.saveLast(this, station.url)
        mine = mine + station.url
        status.text = getString(R.string.listed, station.name)
        (list.adapter as ArrayAdapter<*>).notifyDataSetChanged()
    }

    private fun country() = Locale.getDefault().country

    /** The suggestions from what was heard, or the most played stations here. */
    private fun browse(suggestions: Boolean) {
        suggesting = suggestions
        val country = country()
        load { if (suggestions) Suggest.picks(this, country) else popularStations(country) }
    }

    /** [submitted] with Enter; otherwise the typing only paused and the keyboard stays. */
    private fun search(submitted: Boolean) {
        query.removeCallbacks(typed)
        val words = query.text.trim().toString()
        if (words.isEmpty()) return
        if (submitted) {
            getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(query.windowToken, 0)
        }
        // With a remote the next press has to land on the results, not in the text box.
        load(submitted) { searchStations(words) }
    }

    private fun load(focus: Boolean = false, ask: () -> List<Found>) {
        val id = ++searchId
        status.setText(R.string.searching)
        findViewById<View>(R.id.tabs).visibility = if (query.text.isEmpty()) View.VISIBLE else View.GONE
        findViewById<View>(R.id.suggested).isActivated = suggesting
        findViewById<View>(R.id.popular).isActivated = !suggesting
        thread {
            var found = emptyList<Found>()
            val message = try {
                found = ask()
                if (found.isEmpty()) getString(R.string.no_result) else ""
            } catch (_: IOException) {
                getString(R.string.search_failed)
            } catch (_: JSONException) {
                getString(R.string.search_failed)
            }
            runOnUiThread { if (id == searchId) show(found, message, focus) }
        }
    }

    private fun show(found: List<Found>, message: String, focus: Boolean) {
        status.text = if (remote && found.isNotEmpty()) getString(R.string.found_hint) else message
        mine = Stations.load(this).map { it.url }.toSet()
        list.adapter = object : ArrayAdapter<Found>(this, R.layout.row_found, R.id.name, found) {
            override fun getView(position: Int, old: View?, parent: ViewGroup): View {
                val row = super.getView(position, old, parent)
                val item = found[position]
                val playing = item.station.url == tried
                row.findViewById<TextView>(R.id.name).run {
                    text = item.station.name
                    setTypeface(null, if (playing) Typeface.BOLD else Typeface.NORMAL)
                }
                val added = item.station.url in mine
                val listed = getString(R.string.in_list).takeIf { added }
                val state = getString(R.string.playing).takeIf { playing }
                row.findViewById<TextView>(R.id.detail).text =
                    listOfNotNull(state, item.detail.takeIf(String::isNotEmpty), listed).joinToString(" · ")
                row.findViewById<ImageButton>(R.id.plus).run {
                    visibility = if (remote) View.GONE else View.VISIBLE
                    setImageResource(if (added) R.drawable.ic_check else R.drawable.ic_add)
                    contentDescription = getString(if (added) R.string.listed else R.string.add_found, item.station.name)
                    // A bare add() is the adapter's own: it only repeats the row.
                    setOnClickListener { this@SearchActivity.add(item) }
                }
                return row
            }
        }
        if (focus && found.isNotEmpty()) list.requestFocus()
    }
}
