package io.github.kalkanozgur.radiolet

import android.app.AlertDialog
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.widget.ImageView

/** What the app is, and where it comes from. */
class AboutActivity : Page() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        head(R.string.about)
        val version = packageManager.getPackageInfo(packageName, 0).versionName.orEmpty()
        row(getString(R.string.version, version), getString(R.string.check_update)) { Update.check(this, asked = true) }
        row(getString(R.string.guide), version) { GuideActivity.open(this) }
        // A television has nothing to send it with.
        if (!resources.getBoolean(R.bool.remote)) {
            row(getString(R.string.share_version), getString(R.string.share)) { Share.send(this, Share.versionLink(version)) }
        }
        row(getString(R.string.feedback), getString(R.string.write)) { feedback(version) }
        if (TEST_BUILD.isNotEmpty()) {
            row(getString(R.string.test_log, TEST_BUILD), getString(R.string.share)) { TestLog.share(this) }
            note(R.string.test_log_note)
        }
        web(R.string.licence, "MIT", "$SOURCE/blob/main/LICENSE")
        web(R.string.source, "GitHub", SOURCE)
        web(R.string.station_data, "radio-browser.info", "https://www.radio-browser.info")
    }

    /** A form on the web; a television shows its address for the phone, as nobody wants to type with a remote. */
    private fun feedback(version: String) {
        if (!resources.getBoolean(R.bool.remote)) {
            return Settings.openWeb(this, Share.feedbackLink("phone", version, Build.MODEL))
        }
        val dark = Qr.of(Share.feedbackLink("tv", version, Build.MODEL))
        // With the white edge that a camera needs.
        val side = Qr.SIDE + 8
        val picture = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        for (y in 0 until side) for (x in 0 until side) {
            picture.setPixel(x, y, if (dark.getOrNull(y - 4)?.getOrNull(x - 4) == true) Color.BLACK else Color.WHITE)
        }
        val size = (side * 5 * resources.displayMetrics.density).toInt()
        val view = ImageView(this)
        view.contentDescription = getString(R.string.feedback)
        view.setImageBitmap(Bitmap.createScaledBitmap(picture, size, size, false))
        AlertDialog.Builder(this).setTitle(R.string.feedback).setMessage(R.string.feedback_scan).setView(view)
            .setPositiveButton(R.string.close, null).show()
    }

    private fun web(name: Int, value: String, address: String) =
        row(getString(name), value) { Settings.openWeb(this, address) }

    private companion object {
        const val SOURCE = "https://github.com/kalkanozgur/radiolet"
    }
}
