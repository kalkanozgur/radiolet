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
        choice(R.string.theme, themes, Look.theme(this)) { Look.setTheme(this, it) }
        // Each language in its own words, so that a wrong choice can be undone.
        val languages = listOf(getString(R.string.language_auto), "Türkçe", "English")
        choice(R.string.language, languages, Look.language(this)) { Look.setLanguage(this, it) }
        switch(R.string.play_on_open, Settings.PLAY_ON_OPEN)
        switch(R.string.new_versions, Settings.UPDATES)

        heading(R.string.songs)
        // A television has nothing to search with.
        if (!resources.getBoolean(R.bool.remote)) {
            val services = Settings.MENU.map { Settings.SERVICES[it].first }
            choice(R.string.song_service, services, Settings.MENU.indexOf(Settings.service(this))) {
                Settings.setService(this, Settings.MENU[it])
            }
        }
        switch(R.string.covers, Settings.COVERS)
        note(R.string.covers_note)
        // Switching a history off also deletes it.
        switch(R.string.keep_songs, Settings.SONG_HISTORY) { on -> if (!on) History.clear(this) }
        // The artists only serve the suggestions, so neither switch is on without the other.
        lateinit var artists: Switch
        val listening = switch(R.string.keep_listening, Settings.LISTENING) { on ->
            if (!on) {
                Suggest.forget(this)
                artists.isChecked = false
            }
        }
        artists = switch(R.string.artists, Settings.ARTISTS) { on ->
            if (on) listening.isChecked = true else Artists.forget(this)
        }
        note(R.string.artists_note)
    }

    /** A row that opens a list to pick from. */
    private fun choice(name: Int, names: List<String>, now: Int, pick: (Int) -> Unit) {
        var chosen = now
        row(getString(name), names[now]) { value ->
            AlertDialog.Builder(this)
                .setTitle(name)
                .setSingleChoiceItems(names.toTypedArray(), chosen) { dialog, i ->
                    dialog.dismiss()
                    chosen = i
                    value.text = names[i]
                    pick(i)
                }
                .show()
        }
    }
}
