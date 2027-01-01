package io.github.kalkanozgur.radiolet

import androidx.media3.common.C
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The cases of software/src/net.rs and web/app/net.test.mjs. */
class NetTest {
    @Test
    fun aStationBeginsOnceEnoughIsReady() {
        assertFalse(isEnough(2_999_000, 3000, C.TIME_UNSET))
        assertTrue(isEnough(3_000_000, 3000, C.TIME_UNSET))
        // Eight seconds are never ready ten seconds behind live.
        assertTrue(isEnough(5_000_000, 8000, 10_000_000))
    }

    @Test
    fun privateAddressesStayHere() {
        val asked = listOf(
            "https://radio.example.com/live",
            "http://46.20.3.204:80/",
            "http://172.40.1.1/a",
            "https://home.example.com/x",
        )
        for (url in asked) assertTrue(url, mayAsk(url))
        val kept = listOf(
            "https://radio.example.com/live?token=abc",
            "https://user:pass@radio.example.com/live",
            "https://radio.example.com/live#key",
            "http://192.168.1.20:8000/radio",
            "http://10.0.0.5/a",
            "http://127.0.0.1/a",
            "http://172.16.0.9/a",
            "http://172.31.0.9/a",
            "http://nas:8000/radio",
            "http://nas.LOCAL/radio",
            "http://[fe80::1]:8000/a",
            "not an address",
        )
        for (url in kept) assertFalse(url, mayAsk(url))
    }
}
