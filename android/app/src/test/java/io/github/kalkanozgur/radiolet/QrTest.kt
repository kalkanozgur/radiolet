package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class QrTest {
    /** Made by the Python package qrcode 8 (version 5, L, mask 0, bytes): each row as a number in base 16. */
    @Test
    fun sameAsAnotherMaker() {
        val rows = Qr.of("https://kalkanozgur.github.io/radiolet/feedback#tv/0.3.1/MiTV-AYFR0")
        val expected = """
            1fc444f67f 1048886f41 175222255d 174998365d 1749992e5d 104776aa41 1fd555557f 001222bc00
            1df110c8c4 008bb8114d 1553758871 0935dc8dc9 115a64db61 12a267c0c5 04c889c0ab 1a0e21c9ca
            024d11fbc1 0113bb19c5 00437480cb 0029de8e72 0d5266dbe3 01a267ddcd 07e888412b 003a22e912
            0dc911dfc3 041bbb1049 156f7499cf 0909dfcc92 105e6719f0 0016641b17 1fd0891b57 105a21f911
            175d1099f1 174bbb183e 175b75433b 1051dffdc2 1fd2641b53
        """.trim().split(Regex("\\s+"))
        assertEquals(expected, rows.map { row -> row.joinToString("") { if (it) "1" else "0" }.toLong(2).toString(16).padStart(10, '0') })
    }

    @Test
    fun aLongNameStillFits() {
        val link = Share.feedbackLink("phone", "10.20.30", "Çok uzun bir cihaz adı ".repeat(9))
        assertTrue(link, link.length <= Qr.MOST)
        Qr.of(link)
    }
}
