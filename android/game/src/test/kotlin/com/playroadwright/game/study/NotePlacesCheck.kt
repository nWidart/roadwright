package com.playroadwright.game.study

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import kotlin.test.Test
import kotlin.test.assertEquals

class NotePlacesCheck {
    private val screen = Bounds.of(0.0, 0.0, 390.0, 800.0)
    private val box = NotePlaces.box(Point(100.0, 200.0), 80.0, 20.0)
    private val boxes = listOf(box, box.offset(30.0, 5.0), box.offset(0.0, 200.0), box.offset(-80.0, 300.0))

    private fun shown(most: Int? = null, taken: List<Bounds> = emptyList(), plot: Bounds = Bounds.EMPTY) =
        NotePlaces.shown(boxes, screen, taken, most) { !plot.isEmpty && it.intersects(plot) }

    @Test
    fun `a label stands over its road`() = assertEquals(Bounds.of(60.0, 171.0, 80.0, 20.0), box)

    @Test
    fun `the newest label comes first, and one that covers a plot goes`() {
        assertEquals(listOf(false, true, true, true), shown())
        assertEquals(listOf(true, false, true, true), shown(plot = Bounds.of(150.0, 180.0, 10.0, 10.0)))
        assertEquals(listOf(false, true, false, true), shown(taken = listOf(boxes[2])))
    }

    @Test
    fun `far out only a few show, and none across the edge`() {
        assertEquals(listOf(false, false, true, false), shown(most = 1))
        assertEquals(listOf(false, false, false, false), shown(most = 0))
    }
}
