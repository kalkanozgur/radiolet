package io.github.kalkanozgur.radiolet

import android.os.Bundle

/** What the app is, and where it comes from. */
class AboutActivity : Page() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        head(R.string.about)
        val version = packageManager.getPackageInfo(packageName, 0).versionName.orEmpty()
        row(getString(R.string.version, version), getString(R.string.check_update)) { Update.check(this, asked = true) }
        // A television has nothing to send it with.
        if (!resources.getBoolean(R.bool.remote)) {
            row(getString(R.string.share_version), getString(R.string.share)) { Share.send(this, Share.versionLink(version)) }
        }
        if (TEST_BUILD.isNotEmpty()) {
            row(getString(R.string.test_log, TEST_BUILD), getString(R.string.share)) { TestLog.share(this) }
            note(R.string.test_log_note)
        }
        web(R.string.licence, "MIT", "$SOURCE/blob/main/LICENSE")
        web(R.string.source, "GitHub", SOURCE)
        web(R.string.station_data, "radio-browser.info", "https://www.radio-browser.info")
    }

    private fun web(name: Int, value: String, address: String) =
        row(getString(name), value) { Settings.openWeb(this, address) }

    private companion object {
        const val SOURCE = "https://github.com/kalkanozgur/radiolet"
    }
}
