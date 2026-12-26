package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.AlertDialog
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.Switch
import android.widget.TextView

/** The settings and, below them, what the app is; every row can be reached with a remote. */
class SettingsActivity : Activity() {
    private lateinit var page: ViewGroup

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.settings)
        page = findViewById(R.id.page)

        heading(R.string.general)
        switch(R.string.play_on_open, Settings.PLAY_ON_OPEN)
        switch(R.string.new_versions, Settings.UPDATES)

        heading(R.string.songs)
        // A television has nothing to search with.
        if (!resources.getBoolean(R.bool.remote)) {
            fun name() = Settings.SERVICES[Settings.service(this)].first
            row(getString(R.string.song_service), name()) { value ->
                val names = Settings.MENU.map { Settings.SERVICES[it].first }.toTypedArray()
                AlertDialog.Builder(this)
                    .setTitle(R.string.song_service)
                    .setSingleChoiceItems(names, Settings.MENU.indexOf(Settings.service(this))) { dialog, i ->
                        Settings.setService(this, Settings.MENU[i])
                        value.text = name()
                        dialog.dismiss()
                    }
                    .show()
            }
        }
        switch(R.string.covers, Settings.COVERS)
        // Switching a history off also deletes it.
        switch(R.string.keep_songs, Settings.SONG_HISTORY) { History.clear(this) }
        switch(R.string.keep_listening, Settings.LISTENING) { Suggest.forget(this) }

        heading(R.string.about)
        val version = packageManager.getPackageInfo(packageName, 0).versionName.orEmpty()
        row(getString(R.string.version, version), getString(R.string.check_update)) { Update.check(this, asked = true) }
        web(R.string.licence, "MIT", "$SOURCE/blob/main/LICENSE")
        web(R.string.source, "GitHub", SOURCE)
        web(R.string.station_data, "radio-browser.info", "https://www.radio-browser.info")
    }

    /** The layout as one more line of the page. */
    private fun <T : View> line(layout: Int): T {
        val view = layoutInflater.inflate(layout, page, false)
        page.addView(view)
        @Suppress("UNCHECKED_CAST")
        return view as T
    }

    private fun heading(text: Int) = line<TextView>(R.layout.setting_heading).setText(text)

    private fun switch(text: Int, key: String, off: () -> Unit = {}) = line<Switch>(R.layout.setting_switch).run {
        setText(text)
        isChecked = Settings.on(this@SettingsActivity, key)
        setOnCheckedChangeListener { _, on ->
            Settings.set(this@SettingsActivity, key, on)
            if (!on) off()
        }
    }

    private fun row(name: String, value: String, click: (TextView) -> Unit) {
        val row = line<View>(R.layout.setting_row)
        row.findViewById<TextView>(R.id.name).text = name
        val shown = row.findViewById<TextView>(R.id.value)
        shown.text = value
        row.setOnClickListener { click(shown) }
    }

    private fun web(name: Int, value: String, address: String) =
        row(getString(name), value) { Settings.openWeb(this, address) }

    private companion object {
        const val SOURCE = "https://github.com/kalkanozgur/radiolet"
    }
}
