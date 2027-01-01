package io.github.kalkanozgur.radiolet

import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import java.io.ByteArrayOutputStream
import java.io.IOException
import kotlin.concurrent.thread

/** The settings; what the app is stands behind the "i" at the top. */
class SettingsActivity : Page() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        head(R.string.menu)
        findViewById<View>(R.id.about).run {
            visibility = View.VISIBLE
            setOnClickListener { startActivity(Intent(this@SettingsActivity, AboutActivity::class.java)) }
        }

        heading(R.string.general)
        val themes = listOf(R.string.theme_system, R.string.theme_dark, R.string.theme_light).map(::getString)
        choice(R.string.theme, themes, { Look.theme(this) }) { Look.setTheme(this, it) }
        // Each language in its own words, so that a wrong choice can be undone.
        val languages = listOf(getString(R.string.language_auto), "Türkçe", "English")
        choice(R.string.language, languages, { Look.language(this) }) { Look.setLanguage(this, it) }
        switch(R.string.play_on_open, Settings.PLAY_ON_OPEN)
        val seconds = Settings.BUFFERS.map { getString(R.string.seconds, if (it < 1000) "%.1f".format(it / 1000f) else "${it / 1000}") }
        choice(R.string.buffer, seconds, { Settings.buffer(this) }) { Settings.setNumber(this, Settings.BUFFER, it) }
        note(R.string.buffer_note)
        switch(R.string.even_loudness, Settings.EVEN) { Levels.refresh(this) }
        note(R.string.even_loudness_note)
        switch(R.string.new_versions, Settings.UPDATES)

        // A television has nothing to pick files with.
        if (!resources.getBoolean(R.bool.remote)) {
            heading(R.string.station_list)
            row(getString(R.string.export_list), LIST_FILE) {
                val file = Intent(Intent.ACTION_CREATE_DOCUMENT).setType("text/plain").putExtra(Intent.EXTRA_TITLE, LIST_FILE)
                pickFile(file, EXPORT)
            }
            row(getString(R.string.import_list), LIST_FILE) { pickFile(Intent(Intent.ACTION_OPEN_DOCUMENT).setType("text/*"), IMPORT) }
        }

        heading(R.string.songs)
        // A television has nothing to search with.
        if (!resources.getBoolean(R.bool.remote)) {
            val services = Settings.MENU.map { Settings.SERVICES[it].first }
            choice(R.string.song_service, services, { Settings.MENU.indexOf(Settings.service(this)) }) {
                Settings.setService(this, Settings.MENU[it])
            }
        }
        switch(R.string.covers, Settings.COVERS)
        note(R.string.covers_note)
        // Switching a history off also deletes it.
        switch(R.string.keep_songs, Settings.SONG_HISTORY) { on -> if (!on) History.clear(this) }
        // The artists only serve the suggestions, so neither switch is on without the other.
        lateinit var artists: Switch
        lateinit var smart: Switch
        val listening = switch(R.string.keep_listening, Settings.LISTENING) { on ->
            if (!on) {
                Suggest.forget(this)
                artists.isChecked = false
                smart.isChecked = false
            }
        }
        artists = switch(R.string.artists, Settings.ARTISTS) { on ->
            if (on) listening.isChecked = true else Artists.forget(this)
        }
        note(R.string.artists_note)

        heading(R.string.discovery)
        smart = switch(R.string.smart_next, Settings.SMART_NEXT) { on -> if (on) listening.isChecked = true }
        note(R.string.smart_next_note)
        val priorities = listOf(R.string.by_smart, R.string.by_artist, R.string.by_style, R.string.by_preferences).map(::getString)
        lateinit var askStyles: () -> Unit
        val priority = choice(R.string.next_priority, priorities, { Settings.number(this, Settings.PRIORITY) }) {
            Settings.setNumber(this, Settings.PRIORITY, it)
            if (it == Taste.PREFERENCES && Settings.number(this, Settings.STYLES) == 0) askStyles()
        }
        fun chosenStyles() = styleNames().ifEmpty { getString(R.string.no_styles) }
        val styles = row(getString(R.string.styles), chosenStyles()) { askStyles() }
        askStyles = {
            pickStyles {
                styles.text = chosenStyles()
                priority.text = priorities[Settings.number(this, Settings.PRIORITY)]
            }
        }
        switch(R.string.boost_favorites, Settings.BOOST_FAVORITES)
        switch(R.string.reduce_repeats, Settings.REDUCE_REPEATS)
        if (Settings.unwanted(this).isNotEmpty()) {
            row(getString(R.string.unwanted), "${Settings.unwanted(this).size}", ::pickUnwanted)
        }
    }

    /** Those whose mark is taken away may be suggested again. */
    private fun pickUnwanted(value: TextView) {
        val all = Settings.unwanted(this)
        val still = BooleanArray(all.size) { true }
        AlertDialog.Builder(this)
            .setTitle(R.string.unwanted)
            .setMultiChoiceItems(all.map { it.name }.toTypedArray(), still) { _, i, on -> still[i] = on }
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.save) { _, _ ->
                val left = all.filterIndexed { i, _ -> still[i] }
                Settings.setUnwanted(this, left)
                value.text = "${left.size}"
            }
            .show()
    }

    private fun pickFile(intent: Intent, code: Int) = try {
        startActivityForResult(intent.addCategory(Intent.CATEGORY_OPENABLE), code)
    } catch (_: ActivityNotFoundException) {
        tell(getString(R.string.no_browser))
    }

    override fun onActivityResult(code: Int, result: Int, data: Intent?) {
        super.onActivityResult(code, result, data)
        val file = data?.data?.takeIf { result == RESULT_OK } ?: return
        // It may lie on a cloud drive.
        thread {
            try {
                if (code == EXPORT) {
                    val text = Stations.text(this)
                    (contentResolver.openOutputStream(file, "wt") ?: throw IOException()).use { it.write(text.toByteArray()) }
                    runOnUiThread { tell(getString(R.string.list_exported)) }
                } else {
                    val bytes = read(file)
                    val found = Stations.fromFile(bytes)
                    runOnUiThread { if (!isDestroyed) askImport(bytes.decodeToString(), found) }
                }
            } catch (e: IOException) {
                TestLog.add("list file failed: $e")
                runOnUiThread { tell(getString(R.string.file_failed)) }
            }
        }
    }

    /** The whole file; one that is too large for a station list is refused. */
    private fun read(file: Uri): ByteArray = (contentResolver.openInputStream(file) ?: throw IOException()).use { from ->
        val all = ByteArrayOutputStream()
        val part = ByteArray(8192)
        var size = from.read(part)
        while (size >= 0) {
            all.write(part, 0, size)
            if (all.size() > 1_000_000) throw IOException("too large")
            size = from.read(part)
        }
        all.toByteArray()
    }

    private fun askImport(imported: String, found: List<Station>) {
        if (found.isEmpty()) return tell(getString(R.string.no_result))
        fun change(write: () -> Unit) = try {
            write()
            tell(getString(R.string.list_changed))
        } catch (e: IOException) {
            tell(getString(R.string.write_failed, e.message))
        }
        AlertDialog.Builder(this)
            .setMessage(getString(R.string.stations_in_file, found.size))
            .setNeutralButton(R.string.cancel, null)
            .setNegativeButton(R.string.replace_list) { _, _ -> change { Stations.write(this, Stations.cleaned(imported)) } }
            .setPositiveButton(R.string.append_list) { _, _ -> change { Stations.write(this, appended(imported)) } }
            .show()
    }

    /** The list with the new stations of a file at the ends of their groups. */
    private fun appended(imported: String) = Stations.grouped(Stations.cleaned(imported)).fold(Stations.text(this)) { text, group ->
        group.stations.fold(text) { now, station -> Stations.added(now, station, group.name) ?: now }
    }

    private fun tell(text: String) = Toast.makeText(this, text, Toast.LENGTH_LONG).show()

    /** A row that opens a list to pick from. */
    private fun choice(name: Int, names: List<String>, now: () -> Int, pick: (Int) -> Unit) =
        row(getString(name), names[now()]) { value ->
            AlertDialog.Builder(this)
                .setTitle(name)
                .setSingleChoiceItems(names.toTypedArray(), now()) { dialog, i ->
                    dialog.dismiss()
                    value.text = names[i]
                    pick(i)
                }
                .show()
        }

    private companion object {
        const val LIST_FILE = "stations.txt"
        const val EXPORT = 1
        const val IMPORT = 2
    }
}
