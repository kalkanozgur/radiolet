package io.github.kalkanozgur.radiolet

import org.junit.Assert.assertEquals
import org.junit.Test

class MobileDataTest {
    @Test
    fun aNewMonthBeginsAtZero() {
        assertEquals(150L, MobileData.total(100, 202700, 202700, 50))
        assertEquals(50L, MobileData.total(100, 202611, 202700, 50))
        assertEquals(0L, MobileData.total(100, 202611, 202700, 0))
    }
}
