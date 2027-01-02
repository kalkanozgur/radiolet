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
import java.io.IOException
import kotlin.concurrent.thread

/** The settings; what the app is stands behind the "i" at the top. */
class SettingsActivity : Page() {
    private class Section(val key: String, val title: Int, val build: () -> Unit)

    private val tv by lazy { resources.getBoolean(R.bool.remote) }

    private val sections by lazy {
        listOfNotNull(
            Section("look", R.string.section_look, ::look),
            Section("play", R.string.section_play, ::play),
            if (!tv) Section("station_list", R.string.station_list, ::stationList) else null,
            Section("songs", R.string.section_songs, ::songs),
            Section("picks", R.string.section_picks, ::picks),
            if (Account.offered) Section("account", R.string.section_account, ::accountRows) else null,
        )
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val chosen = intent.getStringExtra(SECTION)?.let { key -> sections.find { it.key == key } }
        if (tv || chosen == null) {
            head(R.string.menu)
            findViewById<View>(R.id.about).run {
                visibility = View.VISIBLE
                setOnClickListener { startActivity(Intent(this@SettingsActivity, AboutActivity::class.java)) }
            }
        }
        if (tv) {
            for (section in sections) {
                heading(section.title)
                section.build()
            }
        } else if (chosen != null) {
            head(chosen.title)
            chosen.build()
        } else {
            for (section in sections) {
                row(getString(section.title), "›") {
                    startActivity(Intent(this, SettingsActivity::class.java).putExtra(SECTION, section.key))
                }.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
        }
    }

    private fun look() {
        val themes = listOf(R.string.theme_system, R.string.theme_dark, R.string.theme_light).map(::getString)
        choice(R.string.theme, themes, { Look.theme(this) }) { Look.setTheme(this, it) }
        // Each language in its own words, so that a wrong choice can be undone.
        val languages = listOf(getString(R.string.language_auto), "Türkçe", "English")
        choice(R.string.language, languages, { Look.language(this) }) { Look.setLanguage(this, it) }
        switch(R.string.new_versions, Settings.UPDATES)
    }

    private fun play() {
        switch(R.string.play_on_open, Settings.PLAY_ON_OPEN)
        val seconds = Settings.BUFFERS.map { getString(R.string.seconds, if (it < 1000) "%.1f".format(it / 1000f) else "${it / 1000}") }
        choice(R.string.buffer, seconds, { Settings.buffer(this) }) { Settings.setNumber(this, Settings.BUFFER, it) }
        note(R.string.buffer_note)
        switch(R.string.even_loudness, Settings.EVEN) { Levels.refresh(this) }
        note(R.string.even_loudness_note)
        if (!tv) {
            row(getString(R.string.mobile_used), getString(R.string.megabytes, MobileData.megabytes(this)))
            note(R.string.mobile_used_note)
            val limits = listOf(getString(R.string.off)) + MobileData.LIMITS.filter { it != 0 }.map { getString(R.string.megabytes, it) }
            choice(R.string.mobile_warning, limits, { MobileData.limit(this) }) { Settings.setNumber(this, MobileData.LIMIT, it) }
            note(R.string.mobile_warning_note)
        }
    }

    private fun stationList() {
        row(getString(R.string.export_list), LIST_FILE) {
            val file = Intent(Intent.ACTION_CREATE_DOCUMENT).setType("text/plain").putExtra(Intent.EXTRA_TITLE, LIST_FILE)
            pickFile(file, EXPORT)
        }
        row(getString(R.string.import_list), LIST_FILE) { pickFile(Intent(Intent.ACTION_OPEN_DOCUMENT).setType("text/*"), IMPORT) }
    }

    private fun songs() {
        // A television has nothing to search with.
        if (!tv) {
            val services = Settings.MENU.map { Settings.SERVICES[it].first }
            choice(R.string.song_service, services, { Settings.MENU.indexOf(Settings.service(this)) }) {
                Settings.setService(this, Settings.MENU[it])
            }
        }
        switch(R.string.covers, Settings.COVERS)
        note(R.string.covers_note)
        switch(R.string.keep_songs, Settings.SONG_HISTORY) { on ->
            if (!on) Account.setHistory(this, false)
        }
        row(getString(R.string.clear_history), "") { clearHistory() }
    }

    private fun picks() {
        // The artists and Smart Next only serve the suggestions, so neither stays on without listening.
        lateinit var listening: Switch
        lateinit var artists: Switch
        val smart = switch(R.string.smart_next, Settings.SMART_NEXT) { on -> if (on) listening.isChecked = true }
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
        listening = switch(R.string.keep_listening, Settings.LISTENING) { on ->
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
    }

    private fun accountRows() {
        account = row(getString(R.string.sync_songs), "") { openAccount() }
        note(R.string.account_note)
        remote = switch(R.string.remote, Settings.REMOTE) { on ->
            if (on) withNetwork { Control.refresh(this) } else Control.refresh(this)
        }
        note(R.string.remote_note)
        // A television is the one that is told.
        if (!tv) {
            switch(R.string.show_devices, Settings.SHOW_DEVICES)
            note(R.string.show_devices_note)
            row(getString(R.string.devices), "") { startActivity(Intent(this, DevicesActivity::class.java)) }
        }
    }

    private fun clearHistory() {
        val shared = Account.state(this).run { signedIn && history }
        val dialog = AlertDialog.Builder(this)
            .setMessage(if (shared) R.string.clear_everywhere else R.string.clear_here)
            .setPositiveButton(R.string.delete) { _, _ ->
                Account.clearHistory(this)
                History.clear(this)
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
        // So that OK pressed once more on a remote deletes nothing.
        dialog.getButton(AlertDialog.BUTTON_NEGATIVE).requestFocus()
    }

    private var account: TextView? = null
    private var remote: Switch? = null

    /** Waits for the answer to the question of Android 17. */
    private var allowed: (() -> Unit)? = null

    private fun withNetwork(then: () -> Unit) {
        if (Control.isAllowed(this)) return then()
        allowed = then
        requestPermissions(arrayOf(Control.PERMISSION), NETWORK)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        val then = allowed.also { allowed = null }
        if (Control.isAllowed(this)) return then?.invoke() ?: Unit
        remote?.isChecked = false
        tell(getString(R.string.network_not_allowed))
    }

    private var code: Pair<Account.Code, AlertDialog>? = null

    override fun onResume() {
        super.onResume()
        if (account != null) {
            Account.changed = ::showAccount
            showAccount()
        }
    }

    override fun onPause() {
        Account.changed = null
        super.onPause()
    }

    override fun onDestroy() {
        closeCode()
        super.onDestroy()
    }

    private fun closeCode() {
        code?.run {
            first.cancelled = true
            second.dismiss()
        }
        code = null
    }

    private fun showAccount() {
        val row = account ?: return
        val state = Account.state(this)
        row.setText(
            when {
                !state.signedIn -> R.string.off
                state.key.isEmpty() -> R.string.connect_again
                else -> Account.status
            },
        )
        if (state.signedIn && state.key.isNotEmpty() || Account.waiting != null) closeCode()
        val new = Account.waiting ?: return
        AlertDialog.Builder(this)
            .setMessage(getString(R.string.add_to_account, new.email))
            .setPositiveButton(R.string.add) { _, _ -> Account.join(this, true) }
            .setNegativeButton(R.string.cancel) { _, _ -> Account.join(this, false) }
            .setCancelable(false)
            .show()
    }

    private fun openAccount() {
        val state = Account.state(this)
        val keeps = Settings.on(this, Settings.SONG_HISTORY)
        val ready = state.signedIn && state.key.isNotEmpty()
        val items = mutableListOf<Pair<Int, () -> Unit>>()
        if (ready) {
            items += R.string.sync_now to { Account.sync(this) }
            if (keeps) items += (if (state.history) R.string.keep_history_here else R.string.sync_history) to { Account.setHistory(this, !state.history) }
        } else {
            items += R.string.sign_in to { signIn(false) }
            if (keeps) items += R.string.sign_in_history to { signIn(true) }
        }
        if (state.signedIn) items += R.string.sign_out to { Account.leave(this, false) }
        if (ready) items += R.string.sign_out_trash to { Account.leave(this, true) }
        AlertDialog.Builder(this)
            .setTitle(if (state.signedIn) state.email else getString(R.string.sync_songs))
            .setItems(items.map { getString(it.first) }.toTypedArray()) { _, i -> items[i].second() }
            .show()
    }

    private fun signIn(history: Boolean) {
        account?.setText(R.string.searching)
        Account.signIn(this, history, ::showCode) {
            closeCode()
            if (!isDestroyed) {
                tell(getString(R.string.not_signed_in))
                showAccount()
            }
        }
    }

    /** Google's page is opened here on a phone; a television shows it to the phone. */
    private fun showCode(new: Account.Code) {
        closeCode()
        if (isDestroyed) {
            new.cancelled = true
            return
        }
        val dialog = AlertDialog.Builder(this)
            .setTitle(new.code)
            .setNegativeButton(R.string.cancel, null)
            .setOnDismissListener {
                new.cancelled = true
                showAccount()
            }
        if (tv) {
            val view = qrView(new.page).apply { contentDescription = new.page }
            dialog.setMessage(getString(R.string.code_on_tv, new.page.removePrefix("https://www."))).setView(view)
        } else {
            dialog.setMessage(R.string.code_on_phone).setPositiveButton(R.string.copy_and_open, null)
        }
        val shown = dialog.show()
        // Set here, so that a press leaves the code on the screen.
        shown.getButton(AlertDialog.BUTTON_POSITIVE)?.setOnClickListener {
            Settings.copy(this, new.code, R.string.copied)
            Settings.openWeb(this, new.page)
        }
        code = new to shown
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
        readUpTo(from, 1_000_000)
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
        val all = group.stations.fold(text) { now, station -> Stations.added(now, station, group.name) ?: now }
        // What is new is not to be hidden.
        if (all != text) Settings.setClosedGroups(this, Settings.closedGroups(this) - History.normalize(group.name))
        all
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
        const val SECTION = "section"
        const val LIST_FILE = "stations.txt"
        const val EXPORT = 1
        const val IMPORT = 2
        const val NETWORK = 3
    }
}
