package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.AlertDialog
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.Toast

/** Asks for name and address of a station, a new one or [old]; closes once [save] took it. */
fun Activity.askStation(old: Station?, save: (Station) -> Boolean) {
    val view = layoutInflater.inflate(R.layout.edit, findViewById(android.R.id.content), false)
    val name = view.findViewById<EditText>(R.id.name).apply { setText(old?.name) }
    val url = view.findViewById<EditText>(R.id.url).apply { setText(old?.url) }
    val dialog = AlertDialog.Builder(this)
        .setTitle(if (old == null) R.string.add_title else R.string.edit_title)
        .setView(view)
        .setPositiveButton(R.string.save, null)
        .setNegativeButton(R.string.cancel, null)
        .show()
    // Set here, not in the builder: that one closes the dialog even when the input is wrong.
    dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
        val new = Stations.fromInput(name.text.toString(), url.text.toString())
        // The error only shows on the field that has the focus.
        url.requestFocus()
        when {
            new == null -> url.error = getString(R.string.invalid)
            Stations.load(this).any { it != old && it.url == new.url } -> url.error = getString(R.string.exists)
            save(new) -> dialog.dismiss()
        }
    }
}

/** Asks for the name of a group or list; without one nothing happens. */
fun Activity.askName(title: Int, old: String, save: (String) -> Unit) {
    val field = EditText(this).apply {
        setText(old)
        setSelectAllOnFocus(true)
        isSingleLine = true
        imeOptions = EditorInfo.IME_ACTION_DONE
        hint = getString(title)
    }
    val edge = (20 * resources.displayMetrics.density).toInt()
    val view = FrameLayout(this).apply {
        setPadding(edge, 0, edge, 0)
        addView(field)
    }
    val dialog = AlertDialog.Builder(this)
        .setTitle(title)
        .setView(view)
        .setPositiveButton(R.string.save) { _, _ -> Stations.cleanName(field.text.toString())?.let(save) }
        .setNegativeButton(R.string.cancel, null)
        .show()
    field.setOnEditorActionListener { _, _, _ -> dialog.getButton(AlertDialog.BUTTON_POSITIVE).performClick() }
    field.requestFocus()
}

/** Asks for the name of a new list and makes it, with [song] in it; not when there are enough. */
fun Activity.newList(song: Heard?, made: (String) -> Unit = {}) {
    if (History.lists(this).size >= SongLists.MOST) {
        Toast.makeText(this, getString(R.string.most_lists), Toast.LENGTH_LONG).show()
        return
    }
    askName(R.string.list_name, "") { name ->
        val id = SongLists.newId()
        History.changeLists(this) { all ->
            val more = SongLists.added(all, id, name)
            if (song == null) more else SongLists.put(more, id, History.withFacts(this, song))
        }
        made(id)
    }
}

/** The lists, those with the song marked; picking one puts the song in or takes it out. */
fun Activity.addToList(heard: Heard) {
    val all = History.lists(this)
    if (all.isEmpty()) return newList(heard)
    val has = BooleanArray(all.size) { SongLists.has(all[it], heard.song) }
    AlertDialog.Builder(this)
        .setTitle(R.string.add_to_list)
        .setMultiChoiceItems(all.map { it.name }.toTypedArray(), has) { dialog, i, on ->
            dialog.dismiss()
            History.changeLists(this) {
                if (on) SongLists.put(it, all[i].id, History.withFacts(this, heard)) else SongLists.taken(it, all[i].id, heard.song)
            }
        }
        .setNeutralButton(R.string.new_list) { _, _ -> newList(heard) }
        .setNegativeButton(R.string.close, null)
        .show()
}
