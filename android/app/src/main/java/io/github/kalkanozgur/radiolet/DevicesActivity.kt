package io.github.kalkanozgur.radiolet

import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.widget.ImageButton
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import kotlin.concurrent.thread

class DevicesActivity : Page() {
    private val backCallback by lazy { OnBackInvokedCallback { back() } }
    private val handler = Handler(Looper.getMainLooper())
    private val peers by lazy { Control.others(this) }
    private val found = mutableMapOf<String, Control.Found>()
    private val rows by lazy { findViewById<LinearLayout>(R.id.device_rows) }
    private val play by lazy { findViewById<ImageButton>(R.id.device_play) }
    private val volume by lazy { findViewById<SeekBar>(R.id.device_volume) }
    private var target: Peer? = null
    private var items = emptyList<Pair<String, String>>()
    private var queue = DeviceQueue()
    private var searched = false
    private var looking = false
    private var started = false
    private var held = false
    private var adjusting = false
    private var denied = false
    private var asking = false
    @Volatile private var generation = 0
    @Volatile private var search = 0

    private val sendVolume = Runnable {
        adjusting = false
        command("volume", volume.progress.toString())
    }
    private val poll = object : Runnable {
        override fun run() {
            send(true)
            handler.postDelayed(this, 5_000)
        }
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val page = findViewById<ViewGroup>(R.id.page)
        layoutInflater.inflate(R.layout.devices, page)
        // What is controlled stays in sight while the stations scroll.
        val controls = findViewById<View>(R.id.device_controls)
        (controls.parent as ViewGroup).removeView(controls)
        findViewById<ViewGroup>(android.R.id.content).getChildAt(0).let { (it as ViewGroup).addView(controls, 1) }
        findViewById<View>(R.id.device_retry).setOnClickListener {
            Account.sync(this)
            look()
        }
        play.setOnClickListener {
            command(if (target?.let { found[it.id]?.now?.on } == true) "stop" else "play")
        }
        volume.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onStartTrackingTouch(bar: SeekBar) {
                held = true
                handler.removeCallbacks(sendVolume)
            }

            override fun onStopTrackingTouch(bar: SeekBar) {
                held = false
                if (adjusting) sendVolume.run()
            }

            override fun onProgressChanged(bar: SeekBar, progress: Int, byUser: Boolean) {
                text(R.id.device_level, getString(R.string.device_percent, progress))
                if (!byUser) return
                adjusting = true
                handler.removeCallbacks(sendVolume)
                if (!held) handler.postDelayed(sendVolume, 250)
            }
        })
        val id = state?.getString("device")
        select(peers.firstOrNull { it.id == id } ?: peers.singleOrNull())
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("device", target?.id)
    }

    override fun onStart() {
        super.onStart()
        started = true
        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, backCallback)
        }
        if (!Control.isAllowed(this)) {
            if (!denied) askPermission()
            draw()
        } else if (target?.id?.let { it in found } == true) {
            denied = false
            poll.run()
            draw()
        } else if (!searched) {
            look()
        } else {
            draw()
        }
    }

    override fun onResume() {
        super.onResume()
        Account.changed = { 
            val now = Control.others(this)
            if (now.isEmpty()) finish() else if (now != peers) recreate()
        }
        Account.sync(this)
    }

    override fun onPause() {
        Account.changed = null
        super.onPause()
    }

    override fun onStop() {
        if (Build.VERSION.SDK_INT >= 33) onBackInvokedDispatcher.unregisterOnBackInvokedCallback(backCallback)
        started = false
        cancel()
        super.onStop()
    }

    private fun cancel() {
        // Not finished, so it starts again with the page.
        if (looking) searched = false
        search++
        looking = false
        forget()
    }

    /** What was asked of the device on the page; the search for the others goes on. */
    private fun forget() {
        generation++
        handler.removeCallbacksAndMessages(null)
        queue = DeviceQueue()
        held = false
        adjusting = false
    }

    private fun askPermission() {
        if (asking) return
        asking = true
        requestPermissions(arrayOf(Control.PERMISSION), 1)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        asking = false
        denied = !Control.isAllowed(this)
        if (!denied) searched = false
        if (started && !denied) look() else draw()
    }

    /** Before Android 13; later ones call [backCallback]. */
    @android.annotation.SuppressLint("GestureBackNavigation")
    @Deprecated("Deprecated in Java")
    override fun onBackPressed() = back()

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode != KeyEvent.KEYCODE_ESCAPE) return super.onKeyUp(keyCode, event)
        back()
        return true
    }

    private fun back() {
        if (target == null || peers.size == 1) {
            started = false
            cancel()
            finish()
        } else {
            select(null)
        }
    }

    private fun select(peer: Peer?) {
        if (queue.silent) target?.let { found.remove(it.id) }
        forget()
        target = peer
        rows.removeAllViews()
        items = emptyList()
        text(R.id.title, peer?.let { deviceName(it, peers) } ?: getString(R.string.devices))
        show(R.id.device_controls, peer != null)
        if (peer == null) {
            for (other in peers) {
                addRow(R.layout.row_device, deviceName(other, peers)) {
                    if (other.id in found) select(other)
                }
            }
        } else if (started) {
            poll.run()
        }
        draw()
    }

    private fun addRow(layout: Int, name: String, click: () -> Unit) {
        val row = layoutInflater.inflate(layout, rows, false)
        row.findViewById<TextView>(R.id.name).text = name
        row.setOnClickListener { click() }
        rows.addView(row)
    }

    private fun look(again: Boolean = false) {
        if (!started || looking && !again) return
        if (!Control.isAllowed(this)) {
            askPermission()
            return
        }
        denied = false
        val ids = target?.let { setOf(it.id) } ?: peers.map { it.id }.toSet()
        if (!again && queue.silent) {
            search++
        } else if (!again) {
            cancel()
            found.keys.removeAll(ids)
        }
        searched = true
        looking = ids.isNotEmpty()
        draw()
        if (!looking) return
        val token = ++search
        thread {
            try {
                Control.find(this, ids, { token == search }) { answer ->
                    runOnUiThread {
                        if (token != search || isFinishing) return@runOnUiThread
                        found[answer.peer.id] = answer
                        if (answer.peer.id == target?.id) {
                            generation++
                            queue = DeviceQueue()
                            handler.removeCallbacks(poll)
                            handler.postDelayed(poll, 5_000)
                        }
                        draw()
                    }
                }
            } catch (e: RuntimeException) {
                TestLog.add("control: $e")
            } finally {
                runOnUiThread {
                    if (token == search) {
                        looking = false
                        draw()
                    }
                }
            }
        }
    }

    private fun command(what: String, value: String = "") {
        if (!started || queue.silent || denied || target?.id?.let { it in found } != true) return
        queue.add(what, value)
        send(false)
        draw()
    }

    private fun send(status: Boolean) {
        val id = target?.id ?: return
        val device = found[id] ?: return
        val request = queue.next(status) ?: return
        val token = generation
        thread {
            if (token != generation) return@thread
            val answer = Control.tell(this, device.at, device.peer, request.what, request.value)
            runOnUiThread {
                if (token != generation || isFinishing) return@runOnUiThread
                val silent = queue.silent
                if (queue.answer(request, answer != null)) {
                    if (answer != null) {
                        found[device.peer.id] = answer
                        if (silent) {
                            search++
                            looking = false
                        }
                    } else if (request.what != "status") {
                        Toast.makeText(this, getString(R.string.device_silent, deviceName(device.peer, peers)), Toast.LENGTH_LONG).show()
                    } else if (!silent && queue.silent) {
                        look(true)
                    }
                }
                send(false)
                draw()
            }
        }
    }

    private fun show(id: Int, visible: Boolean) {
        findViewById<View>(id).visibility = if (visible) View.VISIBLE else View.GONE
    }

    private fun text(id: Int, value: String) {
        val view = findViewById<TextView>(id)
        if (view.text != value) view.text = value
    }

    private fun draw() {
        val peer = target
        val now = peer?.let { found[it.id]?.now }
        val missing = if (peer == null) peers.isEmpty() || peers.any { it.id !in found } else now == null
        val unavailable = queue.silent || missing && !looking
        show(R.id.device_hint, denied || unavailable)
        text(R.id.device_hint, getString(if (denied) R.string.network_not_allowed else R.string.device_note))
        show(R.id.device_retry, !looking && (queue.silent || peer == null || missing))
        if (peer == null) {
            for ((index, other) in peers.withIndex()) {
                val row = rows.getChildAt(index)
                val state = found[other.id]?.now
                row.isEnabled = state != null && !denied
                row.alpha = if (state == null && !looking) 0.5f else 1f
                row.findViewById<TextView>(R.id.value).text = when {
                    state == null -> getString(if (looking) R.string.looking else R.string.unreachable)
                    state.on -> getString(R.string.playing) + " · " + state.name
                    else -> getString(R.string.stopped)
                }
            }
            return
        }
        val enabled = now != null && !queue.silent && !denied
        findViewById<View>(R.id.device_card).alpha = if (queue.silent) 0.5f else 1f
        text(R.id.device_station, now?.name.orEmpty())
        text(R.id.device_song, now?.song.orEmpty())
        text(R.id.device_status, when {
            queue.silent -> getString(R.string.device_silent, deviceName(peer, peers))
            now == null -> getString(if (looking) R.string.looking else R.string.unreachable)
            now.on -> getString(R.string.playing)
            else -> getString(R.string.stopped)
        })
        play.isEnabled = enabled && !queue.changingPlay
        val on = now?.on == true
        val action = getString(if (on) R.string.stop else R.string.play)
        if (play.contentDescription != action) {
            play.contentDescription = action
            play.setImageResource(if (on) R.drawable.ic_stop else R.drawable.ic_play)
        }
        show(R.id.device_sound, now?.volume != null)
        volume.isEnabled = enabled
        if (!held && !adjusting && !queue.changingVolume) {
            now?.volume?.let {
                volume.progress = it
                text(R.id.device_level, getString(R.string.device_percent, it))
            }
        }
        val stations = now?.items.orEmpty()
        if (items != stations) {
            rows.removeAllViews()
            items = stations
            for ((hash, name) in items) addRow(R.layout.setting_row, name) { command("station", hash) }
        }
        for ((index, item) in items.withIndex()) {
            val row = rows.getChildAt(index)
            row.isEnabled = enabled
            val mark = row.findViewById<TextView>(R.id.value)
            val value = if (on && item.first == now?.station) getString(R.string.playing) else ""
            if (mark.text != value) mark.text = value
        }
    }
}
