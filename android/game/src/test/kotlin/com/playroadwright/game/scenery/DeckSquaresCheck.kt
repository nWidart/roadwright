package com.playroadwright.game.scenery

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MapImageRegion
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import uniffi.roadwright_native.Coat
import uniffi.roadwright_native.CoatKind

class DeckSquaresCheck {
    private fun coat(kind: CoatKind, width: Float, vararg shapes: Float) =
        Coat(kind, shapes, 0u, null, 0f, 1f, width, false)

    // 1,000 by 600 pixels of a map at two pixels for each metre.
    private val region = MapImageRegion(Bounds(100.0, 200.0, 600.0, 500.0), 1000, 600)

    private fun squares(vararg coats: Coat) = deckSquares(coats.toList(), region, 128)
    private fun List<DeckSquare>.places() = map { it.x / 128 to it.y / 128 }.toSet()

    @Test
    fun `a slanted road needs only the squares along it`() {
        // From the top left to the bottom right, through 8 by 5 squares.
        val found = squares(coat(CoatKind.LINE, 6f, 2f, 100f, 200f, 600f, 500f))
        assertTrue(found.size in 11..22, "${found.size} squares")
        assertTrue(0 to 0 in found.places() && 7 to 4 in found.places())
        assertTrue(7 to 0 !in found.places() && 0 to 4 !in found.places())
        // Every point of the road, and of its kerbs, is in one of them.
        for (i in 0..1000) {
            for (side in listOf(-3.0, 3.0)) {
                val x = 100 + i * 0.5 - 0.5145 * side
                val y = 200 + i * 0.3 + 0.8575 * side
                if (x < 100 || y < 200 || x >= 600 || y >= 500) continue
                assertTrue(found.any { x >= it.world.minX && x <= it.world.maxX && y >= it.world.minY && y <= it.world.maxY })
            }
        }
    }

    @Test
    fun `each kind of coat has its squares`() {
        // A dot in one square, one on the line between two, and a pillar.
        assertEquals(setOf(1 to 1), squares(coat(CoatKind.DOTS, 0f, 200f, 300f, 4f)).places())
        assertEquals(setOf(0 to 0, 1 to 0), squares(coat(CoatKind.DOTS, 0f, 164f, 220f, 4f)).places())
        assertEquals(setOf(2 to 2), squares(coat(CoatKind.FILL, 0f, 3f, 240f, 340f, 250f, 340f, 240f, 350f)).places())
        // A line of two pieces, and what lies off the picture.
        val line = coat(CoatKind.LINE, 2f, 3f, 110f, 210f, 280f, 210f, 280f, 300f, 2f, 700f, 200f, 700f, 500f)
        assertEquals(setOf(0 to 0, 1 to 0, 2 to 0, 2 to 1), squares(line).places())
        assertEquals(emptyList(), squares())
    }

    // A square that reaches past the picture would lie over the shadows of
    // the next picture, and make them darker.
    @Test
    fun `the squares end where the picture ends`() {
        val all = squares(coat(CoatKind.DOTS, 0f, 350f, 350f, 1000f))
        assertEquals(8 * 5, all.size)
        assertEquals(region.width * region.height, all.sumOf { it.width * it.height })
        assertEquals(600.0, all.maxOf { it.world.maxX }, 1e-9)
        assertEquals(500.0, all.maxOf { it.world.maxY }, 1e-9)
        for (square in all) assertEquals(square.width / 2.0, square.world.width, 1e-9)
    }
}
