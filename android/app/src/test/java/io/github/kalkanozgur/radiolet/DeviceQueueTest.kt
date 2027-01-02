package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DeviceQueueTest {
    @Test fun commandsTakePriority() {
        val queue = DeviceQueue()
        val poll = queue.next(true)!!
        queue.add("volume", "20")
        queue.add("play")
        queue.add("volume", "30")
        assertNull(queue.next(true))
        assertFalse(queue.answer(poll, true))
        val play = queue.next(true)!!
        assertEquals("play", play.what)
        assertTrue(queue.changingPlay)
        assertNull(queue.next(true))
        queue.answer(play, false)
        assertFalse(queue.changingPlay)
        assertEquals("30", queue.next(false)!!.value)
    }

    @Test fun silenceAndRecovery() {
        val queue = DeviceQueue()
        queue.answer(queue.next(true)!!, false)
        assertFalse(queue.silent)
        queue.answer(queue.next(true)!!, false)
        assertTrue(queue.silent)
        queue.answer(queue.next(true)!!, true)
        assertFalse(queue.silent)
    }

    @Test fun duplicateNames() {
        val peer = Peer("3fa912", "TV", "")
        assertEquals("TV", deviceName(peer, listOf(peer)))
        assertEquals("TV · 3fa9", deviceName(peer, listOf(peer, peer.copy(id = "abcd12"))))
    }
}
