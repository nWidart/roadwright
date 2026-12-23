package com.playroadwright.game.study

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ReadingPlaceCheck {
    private val room = Bounds.of(8.0, 60.0, 374.0, 700.0)

    private fun card(finger: Point, target: Bounds? = null, clear: Bounds = room, whole: Bounds = clear) =
        ReadingPlace.frame(200.0, 80.0, finger, target, clear, whole)

    @Test
    fun `the card goes above the finger, towards the middle`() {
        for (x in 0..390 step 13) for (y in 60..760 step 14) {
            val finger = Point(x.toDouble(), y.toDouble())
            val card = card(finger)
            assertTrue(room.contains(card) && !card.inset(-8.0, -8.0).contains(finger), "$finger")
            if (y > 200) assertTrue(card.maxY <= y - 44, "$finger")
        }
    }

    @Test
    fun `it is clear of a building, and by the finger on a long road`() {
        assertEquals(290.0, card(Point(100.0, 400.0), Bounds.of(80.0, 300.0, 60.0, 120.0)).maxY)
        assertEquals(356.0, card(Point(200.0, 400.0), Bounds.of(190.0, -400.0, 20.0, 1800.0)).maxY)
    }

    @Test
    fun `it goes under the key of a layer, or over it with no room at all`() {
        val whole = Bounds.of(8.0, 60.0, 374.0, 750.0)
        val finger = Point(160.0, 460.0)
        assertEquals(504.0, card(finger, clear = Bounds.of(8.0, 380.0, 374.0, 330.0), whole = whole).minY)
        assertEquals(416.0, card(finger, clear = Bounds.of(8.0, 420.0, 374.0, 100.0), whole = whole).maxY)
    }

    @Test
    fun `on a phone on its side it goes beside the finger`() {
        val screen = Bounds.of(0.0, 0.0, 866.0, 381.0)
        val bars = listOf(
            Bounds.of(230.0, 6.0, 120.0, 50.0), Bounds.of(240.0, 62.0, 382.0, 139.0), Bounds.of(90.0, 313.0, 680.0, 62.0))
        val clear = ReadingPlace.room(screen, bars)
        assertEquals(Bounds.of(0.0, 201.0, 866.0, 112.0), clear)
        for (x in 20..840 step 20) {
            val card = card(Point(x.toDouble(), 290.0), clear = clear, whole = Bounds.of(8.0, 8.0, 850.0, 380.0))
            assertTrue(clear.contains(card) && abs(x - card.midX) >= 144, "$x")
        }
        assertEquals(screen, ReadingPlace.room(screen, emptyList()))
    }
}
