package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.view.inputmethod.InputMethodManager
import android.widget.ArrayAdapter
import android.widget.EditText
import android.widget.ListView
import android.widget.TextView
import org.json.JSONException
import java.io.IOException
import kotlin.concurrent.thread

/** Finds a station and hands it back to [MainActivity], which adds and plays it. */
class SearchActivity : Activity() {
    private lateinit var query: EditText
    private lateinit var status: TextView
    private lateinit var list: ListView
    private var searchId = 0

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.search)
        query = findViewById(R.id.query)
        status = findViewById(R.id.status)
        list = findViewById(R.id.list)
        query.setOnEditorActionListener { _, _, _ ->
            search(query.text.trim().toString())
            true
        }
        list.setOnItemClickListener { _, _, position, _ ->
            val station = (list.getItemAtPosition(position) as Found).station
            setResult(RESULT_OK, Intent().putExtra(NAME, station.name).putExtra(URL, station.url))
            finish()
        }
    }

    private fun search(words: String) {
        if (words.isEmpty()) return
        val id = ++searchId
        status.setText(R.string.searching)
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(query.windowToken, 0)
        thread {
            var found = emptyList<Found>()
            val message = try {
                found = searchStations(words)
                if (found.isEmpty()) getString(R.string.no_result) else ""
            } catch (e: IOException) {
                getString(R.string.search_failed, e.message)
            } catch (e: JSONException) {
                getString(R.string.search_failed, e.message)
            }
            runOnUiThread { if (id == searchId) show(found, message) }
        }
    }

    private fun show(found: List<Found>, message: String) {
        status.text = message
        list.adapter = ArrayAdapter(this, android.R.layout.simple_list_item_1, found)
        // With a remote the next press has to land on the results, not in the text box.
        if (found.isNotEmpty()) list.requestFocus()
    }

    companion object {
        const val NAME = "name"
        const val URL = "url"
    }
}
