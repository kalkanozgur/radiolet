package io.github.kalkanozgur.radiolet

import android.app.AlertDialog
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.widget.Switch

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
        switch(R.string.new_versions, Settings.UPDATES)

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
        lateinit var pickStyles: () -> Unit
        val priority = choice(R.string.next_priority, priorities, { Settings.number(this, Settings.PRIORITY) }) {
            Settings.setNumber(this, Settings.PRIORITY, it)
            if (it == Taste.PREFERENCES && Settings.number(this, Settings.STYLES) == 0) pickStyles()
        }
        val styles = row(getString(R.string.styles), styleNames()) { pickStyles() }
        pickStyles = {
            var chosen = Settings.number(this, Settings.STYLES)
            AlertDialog.Builder(this)
                .setTitle(R.string.styles)
                .setMultiChoiceItems(Taste.STYLES.toTypedArray(), BooleanArray(Taste.STYLES.size) { chosen shr it and 1 == 1 }) { _, i, on ->
                    chosen = if (on) chosen or (1 shl i) else chosen and (1 shl i).inv()
                }
                .setNegativeButton(R.string.cancel, null)
                .setPositiveButton(R.string.save) { _, _ ->
                    Settings.setNumber(this, Settings.STYLES, chosen)
                    styles.text = styleNames()
                    if (chosen != 0) {
                        Settings.setNumber(this, Settings.PRIORITY, Taste.PREFERENCES)
                        priority.text = priorities[Taste.PREFERENCES]
                    }
                }
                .show()
        }
        switch(R.string.boost_favorites, Settings.BOOST_FAVORITES)
        switch(R.string.reduce_repeats, Settings.REDUCE_REPEATS)
    }

    private fun styleNames() = Taste.STYLES.filterIndexed { i, _ -> Settings.number(this, Settings.STYLES) shr i and 1 == 1 }
        .joinToString(", ").ifEmpty { getString(R.string.no_styles) }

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
}
