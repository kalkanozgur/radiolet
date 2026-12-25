package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.ArrayAdapter
import android.widget.EditText
import android.widget.ListView
import android.widget.TextView
import android.text.Editable
import android.text.TextWatcher
import android.view.View
import java.util.Locale
import org.json.JSONException
import java.io.IOException
import kotlin.concurrent.thread

/** Finds a station and hands it back to [MainActivity], which adds and plays it. */
class SearchActivity : Activity() {
    private lateinit var query: EditText
    private lateinit var status: TextView
    private lateinit var list: ListView
    private var searchId = 0
    private var suggesting = true

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.search)
        query = findViewById(R.id.query)
        status = findViewById(R.id.status)
        list = findViewById(R.id.list)
        // Enter on a keyboard or a remote reports both its press and its release.
        query.setOnEditorActionListener { _, _, key ->
            if (key == null || key.action == KeyEvent.ACTION_DOWN) search()
            true
        }
        list.setOnItemClickListener { _, _, position, _ ->
            val found = list.getItemAtPosition(position) as Found
            val result = Intent().putExtra(NAME, found.station.name).putExtra(URL, found.station.url)
                .putExtra(COUNTRY, found.info.country).putExtra(TAGS, found.info.tags.joinToString(","))
            setResult(RESULT_OK, result)
            finish()
        }
        findViewById<View>(R.id.suggested).setOnClickListener { browse(true) }
        findViewById<View>(R.id.popular).setOnClickListener { browse(false) }
        // Emptying the box brings the two lists back.
        query.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(text: CharSequence, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(text: CharSequence, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(text: Editable) {
                if (text.isEmpty()) browse(suggesting)
            }
        })
        browse(true)
    }

    private fun country() = Locale.getDefault().country

    /** The suggestions from what was heard, or the most played stations here. */
    private fun browse(suggestions: Boolean) {
        suggesting = suggestions
        val country = country()
        load { if (suggestions) Suggest.picks(this, country) else popularStations(country) }
    }

    private fun search() {
        val words = query.text.trim().toString()
        if (words.isEmpty()) return
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(query.windowToken, 0)
        // With a remote the next press has to land on the results, not in the text box.
        load(true) { searchStations(words) }
    }

    private fun load(focus: Boolean = false, ask: () -> List<Found>) {
        val id = ++searchId
        status.setText(R.string.searching)
        val mine = query.text.isEmpty()
        findViewById<View>(R.id.tabs).visibility = if (mine) View.VISIBLE else View.GONE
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
        status.text = message
        val mine = Stations.load(this).map { it.url }.toSet()
        list.adapter = object : ArrayAdapter<Found>(this, android.R.layout.simple_list_item_2, android.R.id.text1, found) {
            override fun getView(position: Int, old: View?, parent: ViewGroup): View {
                val row = super.getView(position, old, parent)
                val item = found[position]
                row.findViewById<TextView>(android.R.id.text1).text = item.station.name
                val listed = getString(R.string.in_list).takeIf { item.station.url in mine }
                row.findViewById<TextView>(android.R.id.text2).text =
                    listOfNotNull(item.detail.takeIf(String::isNotEmpty), listed).joinToString(" · ")
                return row
            }
        }
        if (focus && found.isNotEmpty()) list.requestFocus()
    }

    companion object {
        const val NAME = "name"
        const val URL = "url"
        const val COUNTRY = "country"
        const val TAGS = "tags"
    }
}
