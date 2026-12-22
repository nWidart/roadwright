package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MapImageRegion
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Ports ios/MapDetailCheck.swift.
class MapDetailCheck {
    @Test
    fun checkMapDetail() {
        // The first step past the phone's full-town bitmap used to redraw all
        // of Alderhaven synchronously. A crop can cover it at screen resolution.
        val world = Bounds.of(-2608.0, -2608.0, 5216.0, 5216.0)
        val base = MapImageRegion(world, 2560, 2560)
        val screen = 1290.0 to 2796.0
        for ((width, height) in listOf(screen, screen.second to screen.first, 2064.0 to 2752.0)) {
            for (zoom in listOf(0.17963, 0.26, 0.43, 0.64)) {
                val scale = zoom * 3
                val visible = Bounds.of(-width / scale / 2, -height / scale / 2, width / scale, height / scale)
                val detail = MapImageRegion.detail(world, visible, scale)!!
                assertTrue(detail.covers(visible, scale))
                assertTrue(world.contains(detail.world))
                assertTrue(detail.width.toLong() * detail.height <= 2560 * 2560)
                assertFalse(base.covers(visible, scale))
                assertFalse(detail.covers(visible.offset(1200.0, 0.0), scale))
            }
        }
        assertTrue(base.covers(world, 0.15785 * 3))
        // A small pan or pinch can finish using the crop already in flight.
        val center = Bounds.of(-600.0, -1200.0, 1200.0, 2400.0)
        val detail = MapImageRegion.detail(world, center, 1.0)!!
        assertTrue(detail.covers(center.offset(65.0, 80.0), 1.05))
        assertFalse(detail.covers(center, 1.4))
        val edge = Bounds.of(-3000.0, 2000.0, 1900.0, 3000.0)
        val crop = MapImageRegion.detail(world, edge, 1.0)!!
        assertTrue(crop.covers(edge.intersection(world)!!, 1.0))
        assertTrue(world.contains(crop.world))
        assertNull(MapImageRegion.detail(world, edge.offset(8000.0, 0.0), 1.0))
        assertNull(MapImageRegion.detail(world, world, 2.0))
    }

    // Phones with sharp screens, a big tablet turned both ways, and a small
    // phone: pixels across and down, and pixels for each point.
    private val screens = listOf(
        Triple(1440.0, 3120.0, 3.5), Triple(3840.0, 2160.0, 2.0), Triple(2160.0, 3840.0, 2.0), Triple(1080.0, 2400.0, 2.625),
        Triple(720.0, 1600.0, 2.0))

    @Test fun `every screen gets a sharp image with room to pan`() {
        val world = Bounds.of(-2608.0, -2608.0, 5216.0, 5216.0)
        for ((width, height, density) in screens) {
            for (zoom in listOf(0.9, 2.0, 6.0)) {
                val scale = zoom * density
                for (middle in listOf(0.0, 2500.0)) {
                    val visible = Bounds.around(middle, 100.0, 0.0).inset(-width / scale / 2, -height / scale / 2)
                    val what = "$width × $height at $zoom from $middle"
                    val detail = assertNotNull(MapImageRegion.detail(world, visible, scale), what)
                    val here = visible.intersection(world)!!
                    assertTrue(detail.covers(here, scale), what)
                    // The next image is asked for near the edge of this one,
                    // but never as soon as this one is there.
                    val ahead = MapImageRegion.ahead(world, visible, scale)!!
                    assertTrue(ahead.contains(here), what)
                    assertTrue(detail.covers(ahead, scale), what)
                    val moved = visible.offset(-0.015 * here.width, 0.015 * here.height)
                    assertTrue(detail.covers(MapImageRegion.ahead(world, moved, scale)!!, scale), "$what, moved")
                }
            }
        }
    }

    @Test fun `one image that is sharp on the whole screen goes before a newer one on part of it`() {
        val visible = Bounds.of(0.0, 0.0, 100.0, 200.0)
        val whole = MapImageRegion(Bounds.of(-10.0, -10.0, 120.0, 220.0), 240, 440)
        val part = MapImageRegion(Bounds.of(20.0, 20.0, 40.0, 80.0), 400, 800)
        val coarse = MapImageRegion(Bounds.of(-500.0, -500.0, 1000.0, 1000.0), 500, 500)
        val best = listOf(coarse, part, whole).sortedWith(MapImageRegion.sharpest(visible, 2.0))
        assertEquals(listOf(whole, part, coarse), best)
    }
}
