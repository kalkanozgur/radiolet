package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.view.View

/** What is new in this version and how the app is used; the texts are the phone's or the television's. */
class GuideActivity : Page() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        head(R.string.guide)
        // Nothing is new to who has just met the app.
        val parts = listOf(R.string.guide_new to R.array.guide_new_lines, R.string.guide_how to R.array.guide_how_lines)
        for ((title, lines) in if (isFirstInstall()) parts.asReversed() else parts) {
            heading(title)
            resources.getTextArray(lines).forEach(::paragraph)
        }
        val done = row(getString(R.string.guide_done), "") { finish() }
        // With a remote one press closes the page.
        if (resources.getBoolean(R.bool.remote)) (done.parent as View).requestFocus()
        Settings.setNumber(this, SEEN, EDITION)
    }

    private fun isFirstInstall() = packageManager.getPackageInfo(packageName, 0).run { firstInstallTime == lastUpdateTime }

    companion object {
        /** One more whenever the texts tell about a new version: then the page opens by itself, once. */
        private const val EDITION = 2
        private const val SEEN = "guide_seen"

        fun openOnce(activity: Activity) {
            if (Settings.number(activity, SEEN) < EDITION) open(activity)
        }

        fun open(activity: Activity) = activity.startActivity(Intent(activity, GuideActivity::class.java))
    }
}
