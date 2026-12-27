package io.github.kalkanozgur.radiolet

import android.app.AlertDialog
import android.content.ComponentName
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.BitmapFactory
import android.graphics.drawable.Animatable
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.text.format.DateFormat
import android.view.KeyEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.ListView
import android.widget.PopupMenu
import android.widget.TextView
import android.widget.Toast
import java.util.Locale
import kotlin.concurrent.thread
import org.json.JSONException
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.CommandButton
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import java.io.IOException
import java.util.Date

private const val NO_ANSWER_MS = 20_000L

/** Stations already asked about, so that the directory is asked once a run. */
private val asked = HashSet<String>()

class MainActivity : Screen(), Player.Listener, MediaController.Listener {
    private lateinit var title: TextView
    private lateinit var status: TextView
    private lateinit var now: View
    private lateinit var toggle: ImageButton
    private lateinit var sleep: View
    private lateinit var list: ListView
    private lateinit var keep: Button
    private lateinit var artist: TextView
    private lateinit var badge: TextView
    private lateinit var picture: ImageView
    private lateinit var antenna: ImageView
    private var antennaState = 0
    private var shownPicture: ByteArray? = null
    private var info = emptyMap<String, Info>()
    private var singing = emptySet<String>()
    private val logos = HashMap<String, ByteArray?>()
    private val remote by lazy { resources.getBoolean(R.bool.remote) }
    private var stations = emptyList<Station>()
    private var connection: ListenableFuture<MediaController>? = null
    private var controller: MediaController? = null

    /** Picked while the player was not connected yet. */
    private var pending: Station? = null

    /** Play once the player is connected, as the setting asks on opening the app. */
    private var playOnOpen = false

    /** Since when the station is being connected to, in uptime; 0 when it is not. */
    private var connectingSince = 0L

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.main)
        title = findViewById(R.id.title)
        status = findViewById(R.id.status)
        toggle = findViewById(R.id.toggle)
        now = findViewById(R.id.now)
        now.setOnClickListener { song()?.let { Settings.searchSong(this, it) } }
        now.setOnLongClickListener { song()?.let { Share.openSongMenu(this, now, it) } != null }
        // TalkBack says what the two presses do.
        now.accessibilityDelegate = object : View.AccessibilityDelegate() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                if (!host.isClickable) return
                val open = getString(R.string.open_on, Settings.SERVICES[Settings.service(this@MainActivity)].first)
                info.addAction(AccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, open))
                info.addAction(AccessibilityAction(AccessibilityNodeInfo.ACTION_LONG_CLICK, getString(R.string.more, song().orEmpty())))
            }
        }
        stations = Stations.load(this)
        playOnOpen = state == null && intent.data == null && Settings.on(this, Settings.PLAY_ON_OPEN)
        findViewById<View>(R.id.search).setOnClickListener {
            startActivity(Intent(this, SearchActivity::class.java))
        }
        sleep = findViewById(R.id.sleep)
        sleep.setOnClickListener { openSleepMenu() }
        artist = findViewById(R.id.artist)
        badge = findViewById(R.id.badge)
        picture = findViewById(R.id.picture)
        antenna = findViewById(R.id.antenna)
        findViewById<View>(R.id.cover).clipToOutline = true
        findViewById<View>(R.id.menu).setOnClickListener {
            startActivity(Intent(this, SettingsActivity::class.java))
        }
        findViewById<View>(R.id.previous).setOnClickListener { controller?.seekToPrevious() }
        findViewById<View>(R.id.next).setOnClickListener {
            if (Settings.smartNext(this)) discover(true) else controller?.seekToNext()
        }
        findViewById<View>(R.id.discover).setOnClickListener { discover(false) }
        findViewById<View>(R.id.history).setOnClickListener {
            startActivity(Intent(this, HistoryActivity::class.java))
        }
        findViewById<View>(R.id.like).setOnClickListener { controller?.sendCustomCommand(LIKE, Bundle.EMPTY) }
        if (Settings.on(this, Settings.UPDATES)) Update.check(this, asked = false)
        // With nothing loaded the service starts the last station.
        toggle.setOnClickListener { controller?.run { if (playWhenReady) pause() else play() } }
        list = findViewById(R.id.list)
        list.apply {
            emptyView = this@MainActivity.findViewById(R.id.empty)
            adapter = rows
            setOnItemClickListener { _, _, position, _ ->
                val station = stations[position]
                if (isPlaying(station)) controller?.pause() else play(station)
            }
            setOnItemLongClickListener { _, row, position, _ ->
                openMenu(row, position)
                true
            }
            // On a TV one press then plays the last station.
            Stations.last(this@MainActivity)?.let { setSelection(stations.indexOf(it)) }
            requestFocus()
        }
        keep = findViewById(R.id.keep)
        keep.setOnClickListener { keepStation() }
        if (remote) {
            findViewById<TextView>(R.id.hint).setText(R.string.remote_hint)
            // Below the list a remote would reach these only after the last station.
            val main = findViewById<ViewGroup>(R.id.main)
            val at = main.indexOfChild(findViewById(R.id.search)) + 1
            for (view in listOf<View>(keep, findViewById(R.id.card))) {
                main.removeView(view)
                main.addView(view, at)
            }
        }
        if (Build.VERSION.SDK_INT >= 26) {
            // A long press on a picture without words says what it is.
            for (id in intArrayOf(R.id.sleep, R.id.menu, R.id.like, R.id.discover, R.id.previous, R.id.next, R.id.history)) {
                findViewById<View>(id).run { tooltipText = contentDescription }
            }
        }
        if (state == null) receive(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        receive(intent)
    }

    /** A shared link: says what it is about and does nothing before the answer. */
    private fun receive(intent: Intent) {
        val address = intent.dataString ?: return
        // Back from the recent apps it is an old one.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        if (Share.isWebOnly(address)) return Settings.openBrowser(this, address)
        val item = Share.parse(address)
        if (item == null) {
            if ('#' in address) Toast.makeText(this, R.string.bad_link, Toast.LENGTH_LONG).show()
            return
        }
        val dialog = AlertDialog.Builder(this).setNegativeButton(R.string.close, null)
        if (item.isSong) {
            dialog.setMessage(getString(R.string.shared_song, item.text))
            // A television has nothing to search with.
            if (!remote) {
                val service = Settings.SERVICES[Settings.service(this)].first
                dialog.setPositiveButton(getString(R.string.open_on, service)) { _, _ -> Settings.searchSong(this, item.text) }
            }
        } else {
            dialog.setMessage(getString(R.string.shared_station, item.text))
            val station = Stations.load(this).filter { it.name == item.text }.singleOrNull()
            if (station != null) {
                dialog.setPositiveButton(R.string.play) { _, _ -> play(station) }
            } else {
                dialog.setPositiveButton(R.string.search_title) { _, _ ->
                    startActivity(Intent(this, SearchActivity::class.java).putExtra(SearchActivity.QUERY, item.text))
                }
            }
        }
        dialog.show()
    }

    /** Remote keys that do not reach the player on their own. */
    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        when (code) {
            KeyEvent.KEYCODE_CHANNEL_UP -> controller?.seekToNext()
            KeyEvent.KEYCODE_CHANNEL_DOWN -> controller?.seekToPrevious()
            KeyEvent.KEYCODE_MENU -> Unit // on release, below
            else -> return super.onKeyDown(code, event)
        }
        return true
    }

    override fun onKeyUp(code: Int, event: KeyEvent): Boolean {
        if (code != KeyEvent.KEYCODE_MENU) return super.onKeyUp(code, event)
        // Opened on the press, the menu would get the release itself, and it closes on that.
        list.selectedView?.takeIf { list.hasFocus() }?.let { openMenu(it, list.selectedItemPosition) }
        return true
    }

    override fun onStart() {
        super.onStart()
        // The search may have changed the list and its countries meanwhile.
        stations = Stations.load(this)
        info = Suggest.info(this)
        learnCountries()
        val smart = Settings.smartNext(this)
        findViewById<ImageButton>(R.id.next).run {
            contentDescription = getString(if (smart) R.string.next_pick else R.string.next)
            if (Build.VERSION.SDK_INT >= 26) tooltipText = contentDescription
            // Without a tint the icon is white, whatever the theme.
            imageTintList = if (smart) ColorStateList.valueOf(getColor(R.color.accent)) else title.textColors
        }
        val token = SessionToken(this, ComponentName(this, RadioService::class.java))
        val future = MediaController.Builder(this, token).setListener(this).buildAsync()
        connection = future
        future.addListener({
            if (connection === future && !future.isCancelled) {
                controller = future.get().also { it.addListener(this) }
                pending?.let(::play)
                if (playOnOpen && controller?.playWhenReady == false) controller?.play()
                playOnOpen = false
                show()
            }
        }, Runnable::run)
        show()
    }

    override fun onStop() {
        connection?.let(MediaController::releaseFuture)
        connection = null
        controller = null
        super.onStop()
    }

    /** The station on air that is not in the list: it was only tried out from the search. */
    private fun unlisted(): Station? {
        val item = controller?.currentMediaItem ?: return null
        if (stations.any { it.url == item.mediaId }) return null
        return item.mediaMetadata.station?.let { Station(it.toString(), item.mediaId) }
    }

    /** Has the service play a suggestion, or with [orNext] the next station when there is none. */
    private fun discover(orNext: Boolean) {
        // Suggestions are switched on where they show.
        if (!Settings.on(this, Settings.LISTENING)) return startActivity(Intent(this, SearchActivity::class.java))
        val button = findViewById<View>(if (orNext) R.id.next else R.id.discover)
        val answer = controller?.sendCustomCommand(DISCOVER, Bundle().apply { putBoolean(OR_NEXT, orNext) }) ?: return
        button.alpha = 0.4f
        answer.addListener({
            val message = if (answer.isCancelled) 0 else answer.get().extras.getInt(MESSAGE)
            runOnUiThread {
                button.alpha = 1f
                if (message != 0 && !isDestroyed) Toast.makeText(this, message, Toast.LENGTH_LONG).show()
            }
        }, Runnable::run)
    }

    private fun keepStation() {
        val station = unlisted() ?: return
        if (!save(stations + station)) return
        Stations.saveLast(this, station.url)
        // The button goes away; a remote would be left without a focus.
        list.setSelection(stations.lastIndex)
        list.requestFocus()
        show()
    }

    private fun play(station: Station) {
        val player = controller
        pending = if (player == null) station else null
        player?.run {
            setMediaItem(mediaItem(station))
            prepare()
            play()
        }
    }

    /** Only names the station; the service looks it up in the list. */
    private fun mediaItem(station: Station) = MediaItem.Builder().setMediaId(station.url).build()

    private fun isPlaying(station: Station) =
        isLoaded(station) && controller?.playWhenReady == true

    override fun onEvents(player: Player, events: Player.Events) {
        if (events.contains(Player.EVENT_MEDIA_ITEM_TRANSITION)) connectingSince = 0
        show()
    }

    override fun onExtrasChanged(controller: MediaController, extras: Bundle) = show()

    /** The service changes the button when the song becomes a favorite. */
    @OptIn(UnstableApi::class)
    override fun onMediaButtonPreferencesChanged(controller: MediaController, preferences: List<CommandButton>) = show()

    /** The song on air, if the station names it. */
    private fun song(): String? {
        val media = controller?.currentMediaItem?.mediaMetadata
        return media?.title?.toString()?.takeIf { media.artist != null }
    }

    private fun badgeOf(station: Station) =
        info[station.url]?.country?.takeIf(String::isNotEmpty) ?: station.name.take(1).uppercase(Locale.ROOT)

    private fun show() {
        val player = controller
        val media = player?.currentMediaItem?.mediaMetadata
        val playing = player != null && player.playWhenReady && media != null
        val connecting = playing && player.playbackState != Player.STATE_READY
        val time = SystemClock.uptimeMillis()
        if (!connecting) {
            connectingSince = 0
        } else if (connectingSince == 0L) {
            connectingSince = time
            status.postDelayed(::show, NO_ANSWER_MS)
        }
        singing = Titles.known(this)
        val item = player?.currentMediaItem
        // A station being tried out from the search is not in the list.
        val tried = unlisted()
        val shown = stations.find { it.url == item?.mediaId } ?: tried ?: Stations.last(this)
        keep.visibility = if (tried == null) View.GONE else View.VISIBLE
        list.nextFocusUpId = if (tried == null) R.id.search else R.id.keep
        val song = song()
        val words = song?.split(" - ", limit = 2)
        val heading = words?.last() ?: media?.title?.toString() ?: shown?.name ?: getString(R.string.app_name)
        // Setting it again would start the sliding of a long name over.
        if (title.text.toString() != heading) title.text = heading
        title.isSelected = true
        artist.text = words?.takeIf { it.size > 1 }?.first().orEmpty()
        artist.visibility = if (artist.text.isEmpty()) View.GONE else View.VISIBLE
        badge.text = shown?.let(::badgeOf).orEmpty()
        // The song's cover, as in the notification, or else the station's logo.
        val data = media?.artworkData ?: shown?.let(::logoOf)
        if (data !== shownPicture) {
            shownPicture = data
            picture.setImageBitmap(data?.let { BitmapFactory.decodeByteArray(it, 0, it.size) })
        }
        badge.visibility = if (data == null) View.VISIBLE else View.INVISIBLE
        showLike(song)
        findViewById<View>(R.id.line).visibility = if (playing) View.VISIBLE else View.INVISIBLE
        val lost = connecting && time - connectingSince >= NO_ANSWER_MS
        showAntenna(
            when {
                !playing -> R.color.stopped
                lost -> R.color.lost
                connecting -> R.color.connecting
                else -> R.color.playing
            },
        )
        val state = getString(
            when {
                !playing -> R.string.stopped
                player.playbackSuppressionReason != Player.PLAYBACK_SUPPRESSION_REASON_NONE -> R.string.waiting
                lost -> R.string.no_answer
                connecting -> R.string.connecting
                else -> R.string.playing
            },
        )
        // TalkBack reads this line out every time it is set.
        val sleepAt = player?.sessionExtras?.getLong(SLEEP_AT)?.takeIf { it > 0 }
        val end = sleepAt?.let { getString(R.string.sleep_at, DateFormat.getTimeFormat(this).format(Date(it))) }
        val line = listOfNotNull(media?.artist, state, end).joinToString(" · ")
        val spoken = listOfNotNull(state, media?.station, end).joinToString(" · ")
        if (line != status.text.toString() || spoken != status.contentDescription?.toString()) {
            status.text = line
            status.contentDescription = spoken
        }
        toggle.setImageResource(if (playing) R.drawable.ic_stop else R.drawable.ic_play)
        toggle.contentDescription = getString(if (playing) R.string.stop else R.string.play)
        // Only a song has an artist line; on a TV the row would be a useless stop for the remote.
        now.isClickable = song != null && !remote
        now.isLongClickable = now.isClickable
        sleep.visibility = if (playing) View.VISIBLE else View.GONE
        rows.notifyDataSetChanged()
    }

    /** The country codes of the list, for the stations typed in by hand. */
    private fun learnCountries() {
        val missing = stations.filter { info[it.url]?.country.isNullOrEmpty() && asked.add(it.url) }
        if (missing.isEmpty()) return
        val context = applicationContext
        thread {
            for (station in missing) {
                val learned = try {
                    describeStation(station, Locale.getDefault().country)
                } catch (_: IOException) {
                    null
                } catch (_: JSONException) {
                    null
                } ?: continue
                Suggest.learn(context, station.url, learned)
            }
            runOnUiThread {
                info = Suggest.info(this)
                rows.notifyDataSetChanged()
            }
        }
    }

    /** The logo, fetched off the main thread; null until it is there. */
    private fun logoOf(station: Station): ByteArray? {
        if (station.url !in logos) {
            logos[station.url] = null
            val context = applicationContext
            thread {
                val logo = stationLogo(context, station) ?: return@thread
                runOnUiThread {
                    logos[station.url] = logo
                    show()
                }
            }
        }
        return logos[station.url]
    }

    private fun showLike(song: String?) {
        val like = findViewById<ImageButton>(R.id.like)
        val on = song != null && History.isFavorite(this, song)
        like.setImageResource(if (on) R.drawable.ic_heart_filled else R.drawable.ic_heart)
        like.contentDescription = getString(if (on) R.string.unlike_song else R.string.like_song)
        like.visibility = if (song == null) View.GONE else View.VISIBLE
    }

    private fun showAntenna(color: Int) {
        if (antennaState == color) return
        antennaState = color
        antenna.imageTintList = ColorStateList.valueOf(getColor(color))
        val connecting = color == R.color.connecting
        antenna.setImageResource(if (connecting) R.drawable.antenna_connecting else R.drawable.ic_antenna_3)
        (antenna.drawable as? Animatable)?.start()
    }

    private fun openSleepMenu() {
        PopupMenu(this, sleep).apply {
            for (minutes in intArrayOf(15, 30, 60, 0)) {
                val text = if (minutes == 0) getString(R.string.sleep_off) else getString(R.string.minutes, minutes)
                menu.add(text).setOnMenuItemClickListener {
                    controller?.sendCustomCommand(SLEEP, Bundle().apply { putInt(SLEEP_MINUTES, minutes) })
                    true
                }
            }
            show()
        }
    }

    private fun save(changed: List<Station>): Boolean {
        try {
            Stations.save(this, changed)
        } catch (e: IOException) {
            Toast.makeText(this, getString(R.string.write_failed, e.message), Toast.LENGTH_LONG).show()
            return false
        }
        stations = changed
        rows.notifyDataSetChanged()
        return true
    }

    private fun openMenu(row: View, position: Int) {
        val station = stations[position]
        fun swap(other: Int) {
            val saved = save(stations.toMutableList().apply { this[position] = set(other, station) })
            // The remote stays on the station, so it can be moved on.
            if (saved && !list.isInTouchMode) list.setSelection(other)
        }
        PopupMenu(this, row).apply {
            fun item(text: Int, action: () -> Unit) = menu.add(text).setOnMenuItemClickListener {
                action()
                true
            }
            item(R.string.edit) { edit(station) }
            if (!remote) item(R.string.share) { Share.send(this@MainActivity, Share.Item(false, station.name)) }
            if (position > 0) item(R.string.move_up) { swap(position - 1) }
            if (position < stations.lastIndex) item(R.string.move_down) { swap(position + 1) }
            item(R.string.delete) { delete(station) }
            show()
        }
    }

    private fun isLoaded(station: Station) = controller?.currentMediaItem?.mediaId == station.url

    private fun delete(station: Station) {
        AlertDialog.Builder(this)
            .setMessage(getString(R.string.delete_question, station.name))
            .setPositiveButton(R.string.delete) { _, _ ->
                if (save(stations - station) && isLoaded(station)) {
                    controller?.pause()
                    controller?.clearMediaItems()
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun edit(old: Station) = askStation(old) { new ->
        val saved = save(stations.map { if (it == old) new else it })
        // Goes on playing under the new name; another address is connected to at once.
        if (saved && old != new && isLoaded(old)) controller?.replaceMediaItem(0, mediaItem(new))
        saved
    }

    private val rows = object : BaseAdapter() {
        override fun getCount() = stations.size
        override fun getItem(position: Int) = stations[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, old: View?, parent: ViewGroup): View {
            val row = old ?: layoutInflater.inflate(R.layout.row, parent, false)
            val station = stations[position]
            row.findViewById<TextView>(R.id.badge).text = badgeOf(station)
            row.findViewById<TextView>(R.id.name).apply {
                text = station.name
                setTypeface(null, if (isPlaying(station)) Typeface.BOLD else Typeface.NORMAL)
                isActivated = isPlaying(station)
                contentDescription = if (isActivated) getString(R.string.row_playing, station.name) else null
            }
            row.findViewById<View>(R.id.note).visibility = if (station.url in singing) View.VISIBLE else View.GONE
            row.findViewById<View>(R.id.more).apply {
                contentDescription = getString(R.string.more, station.name)
                setOnClickListener { openMenu(it, position) }
                // A remote cannot reach it inside a row; there a long press opens the menu.
                if (remote) visibility = View.GONE
            }
            return row
        }
    }
}
