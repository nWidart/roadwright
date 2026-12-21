package com.playroadwright.game.inspection

import com.playroadwright.game.map.Point
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

// The first cases of ios/InspectionCheck.swift. The rest of that check
// comes with the inspector.
class IdleTapTest {
    @Test
    fun `a finger that strays is a pan and not a tap`() {
        val start = Point(25.0, 40.0)
        var tap = IdleTap(start)
        assertTrue(tap.accepts(Point(29.0, 42.0)))
        assertFalse(tap.accepts(Point(32.0, 40.0)))
        assertFalse(tap.accepts(start)) // A pan returned to its starting point.
        tap = IdleTap(start)
        tap.cancel()
        assertFalse(tap.accepts(start)) // The second finger already lifted.
    }
}
