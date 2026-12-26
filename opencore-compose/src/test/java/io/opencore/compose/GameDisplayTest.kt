package io.opencore.compose

import org.junit.Assert.assertEquals
import org.junit.Test

class GameDisplayTest {
    @Test fun highestMatchingModeKeepsTheCurrentResolutionAndFractionalRate() {
        val rates = listOf(
            Mode(1080, 2400, 60f), Mode(1080, 2400, 119.88f),
            Mode(720, 1600, 240f), Mode(1080, 2300, 165f),
        )
        assertEquals(119.88f, preferredRate(1080, 2400, 60f, rates), 0f)
        assertEquals(240f, preferredRate(720, 1600, 90f, rates), 0f)
        assertEquals(144f, preferredRate(1080, 2400, 144f, rates), 0f)
    }

    @Test fun invalidOrAbsentModesDoNotInventARefreshRate() {
        val invalid = listOf(Float.NaN, Float.POSITIVE_INFINITY, -1f, 0f, 1001f)
            .map { Mode(1920, 1080, it) }
        assertEquals(59.94f, preferredRate(1920, 1080, 59.94f, invalid), 0f)
        assertEquals(0f, preferredRate(1920, 1080, Float.NaN, invalid), 0f)
        assertEquals(120f, preferredRate(1920, 1080, 120f, emptyList()), 0f)
    }
}
