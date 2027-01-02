package io.github.kalkanozgur.radiolet

fun deviceName(peer: Peer, peers: List<Peer>) =
    if (peers.count { it.name == peer.name } > 1) peer.name + " · " + peer.id.take(4) else peer.name

class DeviceQueue {
    data class Request(val what: String, val value: String, val number: Long)

    private val waiting = mutableListOf<Request>()
    private var number = 0L
    private var running: Request? = null
    private var failures = 0
    val silent get() = failures >= 2
    val changingVolume get() = running?.what == "volume" || waiting.any { it.what == "volume" }
    val changingPlay get() = running?.what in PLAYS || waiting.any { it.what in PLAYS }

    fun add(what: String, value: String = "") {
        if (what == "volume") waiting.removeAll { it.what == "volume" }
        waiting.add(Request(what, value, ++number))
    }

    fun next(poll: Boolean): Request? {
        if (running != null) return null
        running = when {
            waiting.isNotEmpty() -> waiting.removeAt(0)
            poll -> Request("status", "", number)
            else -> null
        }
        return running
    }

    fun answer(request: Request, success: Boolean): Boolean {
        running = null
        if (request.what == "status" && request.number != number) return false
        if (success) failures = 0 else if (request.what == "status") failures++
        return true
    }

    private companion object {
        /** After these it may play or not, so the button waits for the answer. */
        val PLAYS = listOf("play", "stop", "station")
    }
}
