package io.github.kalkanozgur.radiolet

import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.Switch
import android.widget.TextView

/** A title and rows under it; every row can be reached with a remote. */
abstract class Page : Screen() {
    private lateinit var page: ViewGroup

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.page)
        page = findViewById(R.id.page)
    }

    /** Set here: the label in the manifest is in the device's language. */
    protected fun head(text: Int) = findViewById<TextView>(R.id.title).setText(text)

    /** The layout as one more line of the page. */
    private fun <T : View> line(layout: Int): T {
        val view = layoutInflater.inflate(layout, page, false)
        page.addView(view)
        @Suppress("UNCHECKED_CAST")
        return view as T
    }

    protected fun heading(text: Int) = line<TextView>(R.layout.setting_heading).setText(text)

    /** A few sentences, some words of them bold. */
    protected fun paragraph(text: CharSequence) = line<TextView>(R.layout.guide_line).setText(text)

    /** Small words under a row. */
    protected fun note(text: Int) = line<TextView>(R.layout.setting_note).setText(text)

    protected fun switch(text: Int, key: String, changed: (Boolean) -> Unit = {}): Switch =
        line<Switch>(R.layout.setting_switch).apply {
            setText(text)
            isChecked = Settings.on(this@Page, key)
            setOnCheckedChangeListener { _, on ->
                Settings.set(this@Page, key, on)
                changed(on)
            }
        }

    /** The view of the value, for changing it from elsewhere. */
    protected fun row(name: String, value: String, click: (TextView) -> Unit): TextView {
        val row = line<View>(R.layout.setting_row)
        row.findViewById<TextView>(R.id.name).text = name
        val shown = row.findViewById<TextView>(R.id.value)
        shown.text = value
        row.setOnClickListener { click(shown) }
        return shown
    }
}
