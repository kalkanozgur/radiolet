package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.AlertDialog
import android.widget.EditText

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
