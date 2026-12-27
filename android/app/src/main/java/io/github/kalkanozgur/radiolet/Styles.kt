package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.widget.Toast
import java.text.Collator

/** The styles picked by hand, in the app's language. */
fun Context.styleNames(): String {
    val chosen = Settings.number(this, Settings.STYLES)
    return resources.getStringArray(R.array.style_names).filterIndexed { i, _ -> chosen shr i and 1 == 1 }.joinToString(", ")
}

/** Asks for the styles; suggestions follow them from then on, and without any what was heard. */
fun Activity.pickStyles(saved: () -> Unit) {
    val names = resources.getStringArray(R.array.style_names)
    val order = names.indices.sortedWith(compareBy(Collator.getInstance(Look.locale(this))) { names[it] })
    var chosen = Settings.number(this, Settings.STYLES)
    val checked = BooleanArray(order.size) { chosen shr order[it] and 1 == 1 }
    AlertDialog.Builder(this)
        .setTitle(R.string.styles)
        .setMultiChoiceItems(order.map { names[it] }.toTypedArray(), checked) { dialog, i, on ->
            val style = 1 shl order[i]
            if (!on) {
                chosen = chosen and style.inv()
            } else if (Integer.bitCount(chosen) < Taste.MOST_STYLES) {
                chosen = chosen or style
            } else {
                // The dialog draws from its array again when the row scrolls back in.
                checked[i] = false
                (dialog as AlertDialog).listView.setItemChecked(i, false)
                Toast.makeText(this, getString(R.string.most_styles, Taste.MOST_STYLES), Toast.LENGTH_SHORT).show()
            }
        }
        .setNegativeButton(R.string.cancel, null)
        .setPositiveButton(R.string.save) { _, _ ->
            Settings.setNumber(this, Settings.STYLES, chosen)
            if (chosen != 0) {
                Settings.setNumber(this, Settings.PRIORITY, Taste.PREFERENCES)
            } else if (Settings.number(this, Settings.PRIORITY) == Taste.PREFERENCES) {
                Settings.setNumber(this, Settings.PRIORITY, Taste.SMART)
            }
            saved()
        }
        .show()
}
