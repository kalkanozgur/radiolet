package io.github.kalkanozgur.radiolet

import android.graphics.Bitmap
import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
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

    /** A code for the camera of a phone. */
    protected fun qrView(text: String): ImageView {
        val dark = Qr.of(text)
        // With the white edge that a camera needs.
        val side = Qr.SIDE + 8
        val picture = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        for (y in 0 until side) for (x in 0 until side) {
            picture.setPixel(x, y, if (dark.getOrNull(y - 4)?.getOrNull(x - 4) == true) Color.BLACK else Color.WHITE)
        }
        val size = (side * 5 * resources.displayMetrics.density).toInt()
        return ImageView(this).apply { setImageBitmap(Bitmap.createScaledBitmap(picture, size, size, false)) }
    }

    /** The view of the value, for changing it from elsewhere; omit [click] for a read-only row. */
    protected fun row(name: String, value: String, click: ((TextView) -> Unit)? = null): TextView {
        val row = line<View>(R.layout.setting_row)
        row.findViewById<TextView>(R.id.name).text = name
        val shown = row.findViewById<TextView>(R.id.value)
        shown.text = value
        if (click != null) row.setOnClickListener { click(shown) } else row.isFocusable = false
        return shown
    }
}
