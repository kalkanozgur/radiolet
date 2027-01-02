package io.github.kalkanozgur.radiolet

import android.annotation.SuppressLint
import android.app.AlertDialog
import android.content.DialogInterface
import android.content.ComponentName
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.BitmapFactory
import android.graphics.drawable.Animatable
import android.graphics.Typeface
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.text.format.DateFormat
import android.view.Gravity
import android.view.KeyEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.View
import android.view.ViewGroup
import android.widget.AbsListView
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.PopupMenu
import android.widget.TextView
import android.widget.Toast
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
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

/** How opaque a button without a use is, of 255. */
private const val PALE = 90

/** What the OK key of a remote may be called. */
private val CONFIRM = intArrayOf(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER)

/** What the television shows: what is on, the same with the menu open, or all the stations. */
private enum class Part { PLAYER, MENU, GUIDE }

/** A cell of the station list: a station, the title of a group, or the room left beside either. */
private sealed interface Cell {
    data class Of(val station: Station) : Cell
    data class Title(val group: String) : Cell
    object NewGroup : Cell
    data class Blank(val ofTitle: Boolean) : Cell
}

/** Stations already asked about, so that the directory is asked once a run. */
private val asked = HashSet<String>()

class MainActivity : Screen(), Player.Listener, MediaController.Listener {
    private lateinit var title: TextView
    private lateinit var status: TextView
    private lateinit var now: View
    private lateinit var toggle: ImageButton
    private lateinit var sleep: View
    private lateinit var list: AbsListView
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
    private var part = Part.PLAYER

    /** On a television: the stations left with Next, as Smart Next does not follow the list. */
    private val trail = ArrayDeque<Station>()

    /** From Android 16 on the Back key no longer comes as a key. */
    private val back by lazy { OnBackInvokedCallback { showPart(Part.PLAYER) } }
    /** The list as it is shown: the stations in order, and with their titles between the groups. */
    private var stations = emptyList<Station>()
    private var groups = emptyList<Group>()
    private var cells = emptyList<Cell>()

    /** Stations side by side: a television has a grid. */
    private val columns by lazy { if (remote) 4 else 1 }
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
        fun openSongMenu(anchor: View): Boolean {
            val title = song() ?: return false
            val heard = Heard(now(), History.clean(onAir()?.name.orEmpty()), title)
            Share.openSongMenu(this, anchor, heard, closed = { showLike(song()) }, picture = artwork())
            return true
        }
        now.setOnLongClickListener { openSongMenu(it) }
        findViewById<View>(R.id.song_menu)?.setOnClickListener { openSongMenu(it) }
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
        reload()
        playOnOpen = state == null && intent.data == null && Settings.on(this, Settings.PLAY_ON_OPEN)
        findViewById<View>(R.id.search).setOnClickListener {
            startActivity(Intent(this, SearchActivity::class.java))
        }
        sleep = findViewById(R.id.sleep)
        sleep.setOnClickListener { if (controller?.playWhenReady == true) openSleepMenu() else tell(R.string.tv_not_playing) }
        artist = findViewById(R.id.artist)
        badge = findViewById(R.id.badge)
        picture = findViewById(R.id.picture)
        antenna = findViewById(R.id.antenna)
        findViewById<View>(R.id.cover).clipToOutline = true
        findViewById<View>(R.id.devices)?.setOnClickListener {
            startActivity(Intent(this, DevicesActivity::class.java))
        }
        findViewById<View>(R.id.menu).setOnClickListener {
            startActivity(Intent(this, SettingsActivity::class.java))
        }
        findViewById<View>(R.id.previous).setOnClickListener { previous() }
        findViewById<View>(R.id.next).setOnClickListener { next() }
        findViewById<View>(R.id.discover).setOnClickListener { discover(false) }
        findViewById<View>(R.id.smart).setOnClickListener {
            val on = !Settings.smartNext(this)
            Settings.setSmartNext(this, on)
            showNext()
            // With suggestions on, a station can be refused.
            show()
            Toast.makeText(this, if (on) R.string.smart_is_on else R.string.smart_is_off, Toast.LENGTH_LONG).show()
        }
        findViewById<View>(R.id.history).setOnClickListener {
            val station = onAir() ?: Stations.last(this)
            startActivity(
                Intent(this, HistoryActivity::class.java)
                    .putExtra(HistoryActivity.STATION, station?.name).putExtra(HistoryActivity.URL, station?.url),
            )
        }
        findViewById<View>(R.id.like).setOnClickListener {
            if (song() == null) tell(R.string.tv_no_song) else controller?.sendCustomCommand(LIKE, Bundle.EMPTY)
        }
        if (!remote) {
            findViewById<ImageButton>(R.id.like).run {
                setOnLongClickListener {
                    val song = song() ?: return@setOnLongClickListener false
                    // It is the share button until the person is back.
                    setImageResource(R.drawable.ic_share)
                    ShareCard.send(this@MainActivity, Share.Item(true, song), onAir()?.name.orEmpty(), artwork())
                    true
                }
                accessibilityDelegate = object : View.AccessibilityDelegate() {
                    override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                        super.onInitializeAccessibilityNodeInfo(host, info)
                        info.addAction(AccessibilityAction(AccessibilityNodeInfo.ACTION_LONG_CLICK, getString(R.string.share)))
                    }
                }
            }
        }
        if (state == null) Update.tellDone(this, opened = true)
        if (Settings.on(this, Settings.UPDATES)) Update.check(this, asked = false)
        // With nothing loaded the service starts the last station.
        toggle.setOnClickListener { controller?.run { if (isMuted()) volume = 1f else if (playWhenReady) pause() else play() } }
        list = findViewById(R.id.list)
        list.apply {
            emptyView = this@MainActivity.findViewById(R.id.empty)
            adapter = rows
            setOnItemClickListener { _, row, position, _ ->
                val station = when (val cell = cells[position]) {
                    is Cell.Title -> return@setOnItemClickListener if (remote) openGroupMenu(row, cell.group) else fold(cell.group)
                    Cell.NewGroup -> {
                        askName(R.string.group_name, "") { moveStations(it) }
                        return@setOnItemClickListener
                    }
                    is Cell.Blank -> return@setOnItemClickListener
                    is Cell.Of -> cell.station
                }
                if (remote) {
                    trail.clear()
                    if (!isPlaying(station)) play(station)
                    showPart(Part.PLAYER)
                } else if (isPlaying(station)) {
                    controller?.pause()
                } else {
                    play(station)
                }
            }
            setOnItemLongClickListener { _, row, position, _ ->
                if (cells[position] == Cell.NewGroup) return@setOnItemLongClickListener true
                openCellMenu(row, position)
                true
            }
            Stations.last(this@MainActivity)?.let { setSelection(cellOf(it)) }
            if (!remote) requestFocus()
        }
        keep = findViewById(R.id.keep)
        keep.setOnClickListener { keepStation() }
        findViewById<View>(R.id.never)?.setOnClickListener { neverSuggest() }
        if (remote) {
            findViewById<View>(R.id.menu_hint).setOnClickListener { showPart(Part.MENU) }
            findViewById<View>(R.id.stations_hint).setOnClickListener { showPart(Part.GUIDE) }
            findViewById<View>(R.id.edit_station).setOnClickListener { openCurrentMenu(it) }
            toggle.setOnLongClickListener {
                controller?.run { if (playWhenReady) volume = if (isMuted()) 1f else 0f else tell(R.string.tv_not_playing) }
                true
            }
            toggle.requestFocus()
        }
        if (Build.VERSION.SDK_INT >= 26) {
            // A long press on a picture without words says what it is.
            for (id in intArrayOf(R.id.sleep, R.id.menu, R.id.like, R.id.discover, R.id.previous, R.id.next, R.id.history)) {
                findViewById<View>(id).run { tooltipText = contentDescription }
            }
        }
        // A shared link has its own question.
        if (state == null && intent.data == null) GuideActivity.openOnce(this)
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

    private fun next() {
        if (remote) onAir()?.let { if (it != trail.lastOrNull()) trail.addLast(it) }
        if (Settings.smartNext(this)) discover(true) else controller?.seekToNext()
    }

    /** On a television back to the station that Next left, so that a wrong press costs one press. */
    private fun previous() {
        val now = onAir()
        while (true) {
            val station = trail.removeLastOrNull() ?: break
            // Next found nothing, and it still plays.
            if (station == now) continue
            if (station in stations) return play(station)
            controller?.sendCustomCommand(PREVIEW, Bundle().apply {
                putString(PREVIEW_NAME, station.name)
                putString(PREVIEW_URL, station.url)
            })
            return
        }
        controller?.seekToPrevious()
    }

    /** Only on a television. */
    private fun showPart(to: Part) {
        val from = part
        part = to
        fun show(id: Int, on: Boolean) = findViewById<View>(id).run { visibility = if (on) View.VISIBLE else View.INVISIBLE }
        show(R.id.player, to != Part.GUIDE)
        show(R.id.guide, to == Part.GUIDE)
        show(R.id.actions, to == Part.MENU)
        show(R.id.menu_hint, to != Part.MENU)
        findViewById<TextView>(R.id.stations_hint).setText(if (to == Part.MENU) R.string.tv_open else R.string.tv_stations)
        // The menu keeps the focus to itself.
        toggle.isFocusable = to != Part.MENU
        when (to) {
            Part.PLAYER -> toggle.requestFocus()
            Part.MENU -> findViewById<ViewGroup>(R.id.actions).run {
                (0 until childCount).map(::getChildAt).firstOrNull { it.visibility == View.VISIBLE }?.requestFocus()
            }
            Part.GUIDE -> {
                val now = cellOf(onAir() ?: Stations.last(this))
                if (now >= 0) list.setSelection(now)
                list.requestFocus()
            }
        }
        if (Build.VERSION.SDK_INT < 33 || (from == Part.PLAYER) == (to == Part.PLAYER)) return
        if (to == Part.PLAYER) {
            onBackInvokedDispatcher.unregisterOnBackInvokedCallback(back)
        } else {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, back)
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (remote && remoteKey(event)) return true
        // Read before: the key may open or close the menu.
        val chosen = part == Part.MENU && event.action == KeyEvent.ACTION_UP && event.keyCode in CONFIRM
        val used = super.dispatchKeyEvent(event)
        if (chosen) showPart(Part.PLAYER)
        return used
    }

    /**
     * The arrows work the radio itself: left and right change the station, up opens the menu and down
     * the stations. Only in those two do they move a focus. A held key counts once, but for walking the stations.
     */
    @SuppressLint("GestureBackNavigation") // Where Back is no key any more, showPart() has registered for it.
    private fun remoteKey(event: KeyEvent): Boolean {
        val down = event.action == KeyEvent.ACTION_DOWN
        val pressed = down && event.repeatCount == 0
        when (event.keyCode) {
            KeyEvent.KEYCODE_BACK -> {
                if (part == Part.PLAYER) return false
                if (pressed) showPart(Part.PLAYER)
            }
            KeyEvent.KEYCODE_DPAD_UP -> {
                if (part == Part.GUIDE) return down && skipBlank(-columns)
                if (pressed) showPart(Part.MENU)
            }
            KeyEvent.KEYCODE_DPAD_DOWN -> {
                if (part == Part.GUIDE) return down && skipBlank(columns)
                if (pressed) showPart(if (part == Part.MENU) Part.PLAYER else Part.GUIDE)
            }
            KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT -> {
                val forward = event.keyCode == KeyEvent.KEYCODE_DPAD_RIGHT
                when (part) {
                    Part.MENU -> return false
                    Part.PLAYER -> if (pressed) { if (forward) next() else previous() }
                    // Runs on over the ends of the rows, which the grid itself does not.
                    Part.GUIDE -> if (down) {
                        val step = if (forward) 1 else -1
                        var to = list.selectedItemPosition + step
                        while (cells.getOrNull(to) is Cell.Blank) to += step
                        if (to in cells.indices) list.setSelection(to)
                    }
                }
            }
            else -> return false
        }
        return true
    }

    /** The grid would step onto an empty cell; then the last filled one of that row is taken. */
    private fun skipBlank(step: Int): Boolean {
        var to = minOf(list.selectedItemPosition + step, cells.lastIndex)
        if (cells.getOrNull(to) !is Cell.Blank) return false
        while (cells[to] is Cell.Blank) to--
        list.setSelection(to)
        return true
    }

    /** Remote keys that do not reach the player on their own. */
    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        when (code) {
            KeyEvent.KEYCODE_CHANNEL_UP -> if (remote) next() else controller?.seekToNext()
            KeyEvent.KEYCODE_CHANNEL_DOWN -> if (remote) previous() else controller?.seekToPrevious()
            KeyEvent.KEYCODE_MENU -> Unit // on release, below
            else -> return super.onKeyDown(code, event)
        }
        return true
    }

    override fun onKeyUp(code: Int, event: KeyEvent): Boolean {
        if (code != KeyEvent.KEYCODE_MENU) return super.onKeyUp(code, event)
        // Opened on the press, the menu would get the release itself, and it closes on that.
        val row = list.selectedView?.takeIf { list.hasFocus() }
        if (row != null) openCellMenu(row, list.selectedItemPosition) else if (remote) showPart(Part.MENU)
        return true
    }

    /** The heart was the share button while the person shared. */
    override fun onResume() {
        super.onResume()
        showLike(song())
    }

    override fun onStart() {
        super.onStart()
        if (!remote) {
            Settings.keepDevicesButton(this)
            Account.devicesChanged = ::showDevices
            watchNetworks()
            showDevices()
            MobileData.changed = ::warnOfMobileData
            warnOfMobileData()
        }
        // The search may have changed the list and its countries meanwhile.
        reload()
        rows.notifyDataSetChanged()
        info = Suggest.info(this)
        learnCountries()
        showNext()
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

    /** The Wi-Fi and cable networks there are; the other devices can only be on one of them. */
    private val nearby = HashSet<Network>()
    private var watch: ConnectivityManager.NetworkCallback? = null

    private fun showDevices() {
        val show = nearby.isNotEmpty() && Settings.on(this, Settings.SHOW_DEVICES) && Control.others(this).isNotEmpty()
        findViewById<View>(R.id.devices)?.visibility = if (show) View.VISIBLE else View.GONE
    }

    private fun watchNetworks() {
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = tell { nearby.add(network) }
            override fun onLost(network: Network) = tell { nearby.remove(network) }

            private fun tell(change: () -> Unit) = runOnUiThread {
                if (watch === this) {
                    change()
                    showDevices()
                }
            }
        }
        nearby.clear()
        watch = callback
        val request = NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
            .build()
        getSystemService(ConnectivityManager::class.java).registerNetworkCallback(request, callback)
    }

    private var warning: AlertDialog? = null

    private fun warnOfMobileData() {
        if (warning?.isShowing == true || !MobileData.mustWarn(this)) return
        warning = AlertDialog.Builder(this)
            .setMessage(getString(R.string.mobile_warned, MobileData.megabytes(this)))
            .setPositiveButton(R.string.close, null)
            // Only then: the screen may be made anew under it.
            .setOnDismissListener { MobileData.warned(this) }
            .show()
    }

    override fun onStop() {
        if (!remote) {
            Account.devicesChanged = null
            MobileData.changed = null
            watch?.let(getSystemService(ConnectivityManager::class.java)::unregisterNetworkCallback)
            watch = null
        }
        connection?.let(MediaController::releaseFuture)
        connection = null
        controller = null
        if (remote && Build.VERSION.SDK_INT >= 26) HomeRow.refresh(this)
        super.onStop()
    }

    /** The station on air that is not in the list: it was only tried out from the search. */
    private fun unlisted(): Station? {
        val item = controller?.currentMediaItem ?: return null
        if (stations.any { it.url == item.mediaId }) return null
        return item.mediaMetadata.station?.let { Station(it.toString(), item.mediaId) }
    }

    /** The station that is loaded, from the list or only tried out. */
    private fun onAir() = stations.find(::isLoaded) ?: unlisted()

    /** Where Next leads, on its own button and on the one that changes it. */
    private fun showNext() {
        val smart = Settings.smartNext(this)
        // Without a tint the icon is white, whatever the theme.
        val color = if (smart) ColorStateList.valueOf(getColor(R.color.accent)) else title.textColors
        findViewById<View>(R.id.next).run {
            contentDescription = getString(if (smart) R.string.next_pick else R.string.next)
            if (Build.VERSION.SDK_INT >= 26) tooltipText = contentDescription
            if (this is ImageButton) imageTintList = color
            if (this is TextView) setText(if (smart) R.string.tv_smart_next else R.string.tv_next)
        }
        findViewById<View>(R.id.smart).run {
            val name = getString(if (smart) R.string.smart_on else R.string.smart_off)
            contentDescription = name
            if (Build.VERSION.SDK_INT >= 26) tooltipText = name
            if (this is ImageButton) imageTintList = color
            if (this is TextView) setText(if (smart) R.string.tv_smart_on else R.string.tv_smart_off)
        }
    }

    /** Has the service play a suggestion, or with [orNext] the next station when there is none. */
    private fun discover(orNext: Boolean) {
        // Suggestions are switched on where they show.
        if (!Settings.suggests(this)) return startActivity(Intent(this, SearchActivity::class.java))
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
        if (!change { Stations.added(it, station) ?: it }) return
        Stations.saveLast(this, station.url)
        Suggest.like(this, station.url)
        // The button goes away; a remote would be left without a focus.
        list.setSelection(cellOf(station))
        if (!remote) list.requestFocus()
        show()
    }

    /** Goes on to another suggestion, and this one does not come back until the settings say so. */
    private fun neverSuggest() {
        val station = unlisted() ?: return
        Settings.setUnwanted(this, Settings.unwanted(this) + station)
        Toast.makeText(this, getString(R.string.never_again, station.name), Toast.LENGTH_LONG).show()
        show()
        discover(false)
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

    /** Only a television can be: elsewhere the volume keys do it. */
    private fun Player.isMuted() = playWhenReady && volume == 0f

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

    /** The picture on the card: the song's cover or the station's logo. */
    private fun artwork(): () -> ByteArray? {
        val now = shownPicture
        return { now }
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
        // Only where there are suggestions; a television has no room for it.
        findViewById<View>(R.id.never)?.visibility =
            if (tried == null || !Settings.suggests(this) || Settings.unwanted(this).any { it.url == tried.url }) View.GONE else View.VISIBLE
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
                player.isMuted() -> R.string.muted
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
        val (icon, word) = when {
            !playing -> R.drawable.ic_play to R.string.play
            player.isMuted() -> R.drawable.ic_muted to R.string.unmute
            else -> R.drawable.ic_stop to R.string.stop
        }
        toggle.setImageResource(icon)
        toggle.contentDescription = getString(word)
        // Only a song has an artist line; on a TV the row would be a useless stop for the remote.
        now.isClickable = song != null && !remote
        now.isLongClickable = now.isClickable
        offer(sleep, playing)
        // The two share one place.
        if (remote) findViewById<View>(R.id.edit_station).visibility = if (tried == null) View.VISIBLE else View.GONE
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
        val like = findViewById<View>(R.id.like)
        val on = song != null && History.isFavorite(this, song)
        val heart = if (on) R.drawable.ic_heart_filled else R.drawable.ic_heart
        if (like is ImageButton) like.setImageResource(heart)
        if (like is Button) like.setCompoundDrawablesRelativeWithIntrinsicBounds(0, heart, 0, 0)
        like.contentDescription = getString(if (on) R.string.unlike_song else R.string.like_song)
        offer(like, song != null)
        findViewById<View>(R.id.song_menu)?.let {
            it.visibility = if (song == null) View.GONE else View.VISIBLE
            it.contentDescription = song?.let { name -> getString(R.string.more, name) }
        }
    }

    /** On a television a button that has nothing to do turns pale but stays, so that the same presses always reach the same button. */
    private fun offer(button: View, on: Boolean) {
        button.visibility = if (on || remote) View.VISIBLE else View.GONE
        if (button !is Button) return
        val alpha = if (on) 255 else PALE
        button.setTextColor(button.textColors.withAlpha(alpha))
        button.compoundDrawablesRelative[1].mutate().alpha = alpha
    }

    private fun tell(text: Int) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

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

    private fun reload() {
        groups = Stations.grouped(Stations.text(this))
        stations = groups.flatMap { it.stations }
        val closed = closedGroups()
        cells = buildList {
            for (group in groups) {
                if (group.name.isNotEmpty()) {
                    // A title has a row of its own, after a full one. The grid takes the height of a row from its last cell.
                    while (size % columns != 0) add(Cell.Blank(false))
                    add(Cell.Title(group.name))
                    repeat(columns - 1) { add(Cell.Blank(true)) }
                }
                if (History.normalize(group.name) !in closed) group.stations.forEach { add(Cell.Of(it)) }
            }
            if (!remote && stations.isNotEmpty()) add(Cell.NewGroup)
        }
    }

    /** Writes the list anew as [make] has it. */
    private fun change(make: (String) -> String): Boolean {
        try {
            Stations.write(this, make(Stations.text(this)))
        } catch (e: IOException) {
            Toast.makeText(this, getString(R.string.write_failed, e.message), Toast.LENGTH_LONG).show()
            return false
        }
        reload()
        rows.notifyDataSetChanged()
        return true
    }

    /** A television's list has every group open. */
    private fun closedGroups() = if (remote) emptySet() else Settings.closedGroups(this)

    private fun close(group: String, on: Boolean) {
        val key = History.normalize(group)
        val closed = Settings.closedGroups(this)
        if (key in closed != on) Settings.setClosedGroups(this, if (on) closed + key else closed - key)
    }

    private fun fold(group: String) {
        close(group, History.normalize(group) !in closedGroups())
        reload()
        rows.notifyDataSetChanged()
    }

    /** Of a station in a group that is closed: the title. */
    private fun cellOf(station: Station?): Int {
        val at = cells.indexOfFirst { it is Cell.Of && it.station == station }
        if (at >= 0) return at
        val group = groups.find { station in it.stations } ?: return at
        return cells.indexOf(Cell.Title(group.name))
    }

    /** The remote stays on a station that has moved, so it can be moved on. */
    private fun select(station: Station) {
        if (!list.isInTouchMode) list.setSelection(cellOf(station))
    }

    /** Of the station that is on, or was last; one that is only tried out is added instead. */
    private fun openCurrentMenu(anchor: View) {
        if (unlisted() != null) return keepStation()
        val now = onAir() ?: Stations.last(this)
        if (now != null && now in stations) openMenu(anchor, now)
    }

    private fun openCellMenu(row: View, position: Int) = when (val cell = cells[position]) {
        is Cell.Of -> openMenu(row, cell.station)
        is Cell.Title -> openGroupMenu(row, cell.group)
        is Cell.Blank, Cell.NewGroup -> Unit
    }

    private fun openMenu(row: View, station: Station) {
        val group = groups.first { station in it.stations }
        val at = group.stations.indexOf(station)
        fun swap(up: Boolean) {
            if (change { Stations.swapped(it, station, up) }) select(station)
        }
        PopupMenu(this, row, if (remote) Gravity.NO_GRAVITY else Gravity.END).apply {
            fun item(text: Int, action: () -> Unit) = menu.add(text).setOnMenuItemClickListener {
                action()
                true
            }
            item(R.string.edit) { edit(station) }
            if (!remote) {
                val shared = Share.Item(false, station.name)
                item(R.string.share) { ShareCard.send(this@MainActivity, shared, station.name) { stationLogo(applicationContext, station) } }
                item(R.string.copy_link) { Share.copyLink(this@MainActivity, shared) }
            }
            if (Settings.on(this@MainActivity, Settings.EVEN)) item(R.string.loudness) { pickTrim(station) }
            if (at > 0) item(R.string.move_up) { swap(true) }
            if (at < group.stations.lastIndex) item(R.string.move_down) { swap(false) }
            item(R.string.move_to_group) { pickGroup(station, group.name) }
            item(R.string.delete) { delete(station) }
            show()
        }
    }

    private fun pickGroup(station: Station, now: String) {
        // Without any group the station is in the main list and has nowhere to go but a new one.
        val names = if (groups.size > 1) groups.map { it.name } else emptyList()
        val labels = names.map { it.ifEmpty { getString(R.string.main_list) } }
        val newGroup = getString(R.string.new_group)
        val choices = if (remote) labels + newGroup else listOf(newGroup) + labels
        val offset = if (remote) 0 else 1
        fun move(to: String) {
            close(to, false)
            if (change { Stations.moved(it, station, to) }) select(station)
        }
        AlertDialog.Builder(this)
            .setTitle(R.string.move_to_group)
            .setSingleChoiceItems(choices.toTypedArray(), names.indexOf(now).let { if (it < 0) it else it + offset }) { dialog, i ->
                dialog.dismiss()
                val to = names.getOrNull(i - offset)
                if (to == null) askName(R.string.group_name, "", ::move) else if (to != now) move(to)
            }
            .show()
    }

    private fun moveStations(group: String) {
        val candidates = groups.filterNot { History.normalize(it.name) == History.normalize(group) }
            .flatMap { source -> source.stations.map { it to source.name } }
        if (candidates.isEmpty()) return tell(R.string.all_in_group)
        val labels = candidates.map { (station, name) ->
            if (name.isEmpty()) station.name else "${station.name} · $name"
        }
        val selected = BooleanArray(candidates.size)
        val dialog = AlertDialog.Builder(this)
            .setTitle(getString(R.string.move_stations_to, group))
            .setMultiChoiceItems(labels.toTypedArray(), selected) { box, index, checked ->
                selected[index] = checked
                (box as AlertDialog).getButton(DialogInterface.BUTTON_POSITIVE).isEnabled = selected.any { it }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .setPositiveButton(R.string.move_chosen) { _, _ ->
                val chosen = candidates.filterIndexed { index, _ -> selected[index] }.map { it.first }
                close(group, false)
                change { Stations.movedAll(it, chosen, group) }
            }
            .show()
        dialog.getButton(DialogInterface.BUTTON_POSITIVE).isEnabled = false
    }

    private fun openGroupMenu(row: View, group: String) {
        val at = groups.indexOfFirst { it.name == group }
        val members = groups[at].stations
        fun move(up: Boolean) {
            if (change { Stations.movedGroup(it, group, up) } && !list.isInTouchMode) list.setSelection(cells.indexOf(Cell.Title(group)))
        }
        fun delete() {
            close(group, false)
            change { Stations.withoutGroup(it, group) }
        }
        PopupMenu(this, row, if (remote) Gravity.NO_GRAVITY else Gravity.END).apply {
            if (!remote && groups.any { it.name != group && it.stations.isNotEmpty() }) {
                menu.add(R.string.move_stations).setOnMenuItemClickListener {
                    moveStations(group)
                    true
                }
            }
            // The main list, the first, stays where it is.
            if (at > 1) menu.add(R.string.group_up).setOnMenuItemClickListener {
                move(true)
                true
            }
            if (at < groups.lastIndex) menu.add(R.string.group_down).setOnMenuItemClickListener {
                move(false)
                true
            }
            menu.add(R.string.rename_group).setOnMenuItemClickListener {
                askName(R.string.group_name, group) { name -> rename(group, name) }
                true
            }
            menu.add(R.string.delete_group).setOnMenuItemClickListener {
                if (remote || members.isEmpty()) {
                    delete()
                } else {
                    AlertDialog.Builder(this@MainActivity)
                        .setMessage(getString(R.string.delete_group_question, group))
                        .setNegativeButton(android.R.string.cancel, null)
                        .setPositiveButton(R.string.delete_group) { _, _ -> delete() }
                        .show()
                }
                true
            }
            show()
        }
    }

    private fun rename(old: String, new: String) {
        val name = Stations.cleanName(new) ?: return
        val isNew = groups.none { History.normalize(it.name) == History.normalize(name) }
        val closed = History.normalize(old) in closedGroups()
        if (!change { Stations.renamedGroup(it, old, name) }) return
        // One that is there already takes the stations in, and stays as it is.
        if (closed && isNew) {
            close(old, false)
            fold(name)
        }
    }

    /** The fine adjustment of one station, for when the measured loudness does not feel right. */
    private fun pickTrim(station: Station) {
        val now = Level.TRIMS.indexOf(Levels.of(this, station.url).trim)
        AlertDialog.Builder(this)
            .setTitle(R.string.loudness)
            .setSingleChoiceItems(R.array.trims, now) { dialog, i ->
                dialog.dismiss()
                Levels.change(this, station.url) { it.copy(trim = Level.TRIMS[i]) }
            }
            .show()
    }

    private fun isLoaded(station: Station) = controller?.currentMediaItem?.mediaId == station.url

    private fun delete(station: Station) {
        AlertDialog.Builder(this)
            .setMessage(getString(R.string.delete_question, station.name))
            .setPositiveButton(R.string.delete) { _, _ ->
                if (change { Stations.removed(it, station) } && isLoaded(station)) {
                    controller?.pause()
                    controller?.clearMediaItems()
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun edit(old: Station) = askStation(old) { new ->
        val saved = change { Stations.replaced(it, old, new) }
        // Goes on playing under the new name; another address is connected to at once.
        if (saved && old != new && isLoaded(old)) controller?.replaceMediaItem(0, mediaItem(new))
        saved
    }

    private fun showFold(title: TextView, group: Group) {
        val closed = History.normalize(group.name) in closedGroups()
        val name = when {
            !closed -> group.name
            group.stations.any(::isPlaying) -> getString(R.string.group_closed_playing, group.name, group.stations.size)
            else -> getString(R.string.group_closed, group.name, group.stations.size)
        }
        title.text = name
        title.setCompoundDrawablesRelativeWithIntrinsicBounds(if (closed) R.drawable.ic_group_closed else R.drawable.ic_group_open, 0, 0, 0)
        title.compoundDrawablePadding = (8 * resources.displayMetrics.density).toInt()
        title.maxLines = 2
        title.contentDescription = "$name, " + getString(if (closed) R.string.group_open_it else R.string.group_close_it)
    }

    private val rows = object : BaseAdapter() {
        override fun getCount() = cells.size
        override fun getItem(position: Int) = cells[position]
        override fun getItemId(position: Int) = position.toLong()
        override fun getViewTypeCount() = 3
        override fun getItemViewType(position: Int) = when (val cell = cells[position]) {
            is Cell.Title -> 1
            is Cell.Blank -> if (cell.ofTitle) 1 else 0
            is Cell.Of -> 0
            Cell.NewGroup -> 2
        }

        override fun getView(position: Int, old: View?, parent: ViewGroup): View {
            val layout = when (getItemViewType(position)) {
                1 -> R.layout.row_group
                2 -> R.layout.row_new_group
                else -> R.layout.row
            }
            val row = old ?: layoutInflater.inflate(layout, parent, false)
            val cell = cells[position]
            row.visibility = if (cell is Cell.Blank) View.INVISIBLE else View.VISIBLE
            if (cell is Cell.Title) {
                row.findViewById<TextView>(R.id.group_title).run {
                    text = cell.group
                    if (!remote) showFold(this, groups.first { it.name == cell.group })
                }
                if (!remote) row.findViewById<View>(R.id.group_more).run {
                    visibility = View.VISIBLE
                    contentDescription = getString(R.string.more, cell.group)
                    setOnClickListener { openGroupMenu(row, cell.group) }
                    setOnLongClickListener {
                        openGroupMenu(row, cell.group)
                        true
                    }
                }
            }
            val station = (cell as? Cell.Of)?.station ?: return row
            row.findViewById<TextView>(R.id.badge).text = badgeOf(station)
            if (remote) {
                // Four cells in a row; the name needs the room of the badge.
                row.findViewById<View>(R.id.badge).visibility = View.GONE
                row.setBackgroundResource(R.drawable.badge)
            }
            row.findViewById<TextView>(R.id.name).apply {
                text = station.name
                setTypeface(null, if (isPlaying(station)) Typeface.BOLD else Typeface.NORMAL)
                isActivated = isPlaying(station)
                contentDescription = if (isActivated) getString(R.string.row_playing, station.name) else null
            }
            row.findViewById<View>(R.id.note).visibility = if (station.url in singing) View.VISIBLE else View.GONE
            row.findViewById<View>(R.id.more).apply {
                contentDescription = getString(R.string.more, station.name)
                setOnClickListener { openMenu(it, station) }
                // A remote cannot reach it inside a row; there a long press opens the menu.
                if (remote) visibility = View.GONE
            }
            return row
        }
    }
}
