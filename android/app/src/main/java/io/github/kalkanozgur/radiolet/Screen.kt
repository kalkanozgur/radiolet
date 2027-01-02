package io.github.kalkanozgur.radiolet

import android.app.Activity
import android.app.UiModeManager
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import java.util.Locale

/** The chosen theme and language, laid over the device's own. */
object Look {
    const val DARK = 1
    const val LIGHT = 2

    /** The first one follows the device. */
    val LANGUAGES = listOf("", "tr", "en")

    /** From Android 12 on the system keeps an app's theme itself, so that even its start screen has it. */
    private val systemKeepsTheme = Build.VERSION.SDK_INT >= 31

    fun language(context: Context) = Settings.number(context, "language").coerceIn(LANGUAGES.indices)

    fun theme(context: Context) = Settings.number(context, "theme").coerceIn(0, LIGHT)

    fun setLanguage(activity: Activity, language: Int) {
        Settings.setNumber(activity, "language", language)
        activity.recreate()
    }

    fun setTheme(activity: Activity, theme: Int) {
        Settings.setNumber(activity, "theme", theme)
        if (Build.VERSION.SDK_INT >= 31) {
            activity.getSystemService(UiModeManager::class.java).setApplicationNightMode(
                when (theme) {
                    DARK -> UiModeManager.MODE_NIGHT_YES
                    LIGHT -> UiModeManager.MODE_NIGHT_NO
                    else -> UiModeManager.MODE_NIGHT_AUTO // for one app: as the device
                },
            )
        } else {
            activity.recreate()
        }
    }

    /** The language the texts are in, for names that Java spells out. */
    fun locale(context: Context): Locale =
        LANGUAGES[language(context)].let { if (it.isEmpty()) Locale.getDefault() else Locale.forLanguageTag(it) }

    /** Tells a screen in the back that something was chosen meanwhile. */
    fun chosen(context: Context) = language(context) to if (systemKeepsTheme) 0 else theme(context)

    fun wrap(base: Context): Context {
        val chosen = Configuration()
        // Android 6 fills this one in; unset it follows the device.
        chosen.fontScale = 0f
        if (language(base) != 0) chosen.setLocale(locale(base))
        if (!systemKeepsTheme) {
            when (theme(base)) {
                DARK -> chosen.uiMode = Configuration.UI_MODE_NIGHT_YES
                LIGHT -> chosen.uiMode = Configuration.UI_MODE_NIGHT_NO
            }
        }
        return base.createConfigurationContext(chosen)
    }
}

/** Every screen of the app: in the chosen theme and language. */
abstract class Screen : Activity() {
    private var look: Any? = null

    override fun attachBaseContext(base: Context) {
        look = Look.chosen(base)
        super.attachBaseContext(Look.wrap(base))
    }

    override fun onStart() {
        super.onStart()
        if (look != Look.chosen(this)) recreate()
    }

    override fun onResume() {
        super.onResume()
        Update.resumed(this)
    }

    override fun onPause() {
        Update.paused(this)
        super.onPause()
    }
}
