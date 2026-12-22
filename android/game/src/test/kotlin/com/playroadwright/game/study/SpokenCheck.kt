package com.playroadwright.game.study

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.towns.Camera
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.LostTimeRing

class SpokenCheck {
    private fun ring(x: Float, rank: UInt) = LostTimeRing(x, 0f, 0f, 240f, 0.4f, 0xff0000u, rank, "Worst junction", "4 cars held up")

    @Test
    fun `a screen reader finds what the map draws`() {
        val note = "Nobody has tried it yet" to Bounds.of(50.0, 60.0, 80.0, 20.0)
        val said = Spoken.of(
            listOf(ring(0f, 1u), ring(5000f, 2u)), listOf("Food in · late, 2 links", "Steel out"), listOf(note),
            Camera(0.0, 0.0, 1.0), 400.0, 800.0)
        assertEquals(
            listOf(
                "Freight of the selected building. Food in · late, 2 links. Steel out",
                "1. Worst junction, 4 cars held up", "2. Worst junction, 4 cars held up", "Nobody has tried it yet"),
            said.map { it.words })
        assertEquals(Point(5000.0, 0.0), said[2].place)
        assertNull(said[3].place)
        // Each is large enough to find, and one off the screen waits at its edge.
        val screen = Bounds.of(0.0, 0.0, 400.0, 800.0)
        assertTrue(said.take(3).all { it.box.width >= 48 && it.box.height >= 48 && screen.contains(it.box) })
        assertEquals(400.0, said[2].box.maxX)
    }

    @Test
    fun `a quiet map says nothing`() =
        assertTrue(Spoken.of(emptyList(), emptyList(), emptyList(), Camera(0.0, 0.0, 1.0), 400.0, 800.0).isEmpty())
}
