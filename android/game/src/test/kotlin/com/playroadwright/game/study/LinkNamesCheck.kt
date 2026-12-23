package com.playroadwright.game.study

import com.playroadwright.game.map.Point
import kotlin.test.Test
import kotlin.test.assertEquals

class LinkNamesCheck {
    // The last of six finds no room.
    @Test
    fun `names of links along a row of shops move apart`() {
        val row = (0 until 6).map { Point(100.0 + 20 * it, 300.0) }
        assertEquals(listOf(300.0, 281.0, 338.0, 262.0, 357.0, null), LinkNames.places(row).map { it?.y })
        assertEquals(listOf(null, row[0]), LinkNames.places(listOf(null, row[0])))
    }

    @Test
    fun `names that repeat are read once`() {
        assertEquals(
            listOf("Food in · late, 2 links", "Steel out · just now"),
            LinkNames.spoken(listOf("Food in · late", null, "Steel out · just now", "Food in · late")))
    }
}
