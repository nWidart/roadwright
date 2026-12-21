package com.playroadwright.game.buildings

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import uniffi.roadwright_native.Game

class LotsTest {
    // The file scripts/android.sh bakes from the web game's drawing code.
    private val lots = readLots(File(System.getProperty("roadwright.assets"), "lots.json").readText())

    @Test
    fun `every building in the catalogue has art`() {
        val models = Game(37u).buildingCatalogue().map { it.model.toInt() }
        assertEquals(lots.indices.toList(), models)
    }

    @Test
    fun `every fill has a polygon that can be drawn`() {
        for (lot in lots) {
            assertTrue(lot.width > 0 && lot.depth > 0)
            assertTrue(lot.fills.isNotEmpty())
            for (fill in lot.fills) {
                assertTrue(fill.color in 0..0xFFFFFF)
                assertTrue(fill.alpha > 0 && fill.alpha <= 1)
                assertTrue(fill.polygons.isNotEmpty())
                for (points in fill.polygons) {
                    assertTrue(points.size >= 6 && points.size % 2 == 0)
                    assertTrue(points.all { it.isFinite() })
                }
            }
        }
    }
}
