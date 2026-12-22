package com.playroadwright.game.scenery

import com.playroadwright.game.roads.StreetTool
import java.io.File
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Plot
import uniffi.roadwright_native.lotLook

class MapArtTest {
    // The files scripts/android.sh bakes from the web game's drawing code.
    private val folder = File(System.getProperty("roadwright.assets"), "MapArt")
    private val map = readMapArt(File(folder, "art.json").readText())
    private val plots = readPlotArt(File(folder, "lots.json").readText())

    @Test
    fun `every ground has its pictures`() {
        with(map.ground) {
            for (ground in listOf(grass, field, water, asphalt)) {
                assertTrue(ground.layers.isNotEmpty())
                for (layer in ground.layers) {
                    for (file in listOfNotNull(layer.file, layer.far)) assertTrue(File(folder, file).exists(), file)
                    assertTrue(layer.metres > 0)
                }
            }
        }
    }

    @Test
    fun `a texture fades in between its two zooms`() {
        val layer = GroundLayer("grass.png", metres = 1600f, low = 0.4f, fade = listOf(0.5f, 2.5f))
        assertEquals(0.4f, layer.alpha(0.03f))
        assertEquals(0.7f, layer.alpha(1.5f), 1e-6f)
        assertEquals(1f, layer.alpha(8f))
    }

    @Test
    fun `the far outline takes over as the kerb gets thin`() {
        val far = FarKerb(width = 1.65f, none = 0.9f, full = 0.3f)
        assertEquals(listOf(1f, 1f, 0.5f, 0f, 0f), listOf(0.03f, 0.3f, 0.6f, 0.9f, 3f).map { Math.round(far.alpha(it) * 1e4f) / 1e4f })
    }

    @Test
    fun `every road the game sells has a surface and lines`() {
        val roads = map.roads
        for (road in StreetTool.roads) assertEquals(road.speed.toInt(), roads.surface(road.speed.toInt() / 3.6f).kmh, road.name)
        // An old town can have a speed that no road is sold with. It looks
        // as the web game has it, which is not always the nearest road.
        for ((old, road) in listOf(100 to 50, 80 to 50, 60 to 50, 40 to 30)) {
            assertEquals(roads.surface(road / 3.6f).colour, roads.surface(old / 3.6f).colour, "$old km/h")
        }
        for (surface in roads.surfaces) {
            assertEquals(surface.colour, surface.at(0))
            assertEquals(surface.raised, listOf(surface.at(1), surface.at(2)))
        }
        for (light in listOf(false, true)) assertNotNull(roads.markings.find { it.kind == 0 && it.light == light })
    }

    @Test
    fun `every kind of vehicle has looks`() {
        assertEquals(4, map.vehicles.kinds.size)
        for (kind in map.vehicles.kinds) assertTrue(kind.looks.isNotEmpty() && kind.length > kind.width)
    }

    @Test
    fun `the give-way sign comes from the web's own drawing`() {
        // Its white face and its red edge.
        val (face, edge) = map.signs.giveWay
        assertEquals(0xffffff, face.fill)
        assertTrue(edge.stroke != null && edge.width > 0)
        for (coat in listOf(face, edge)) assertEquals(6, coat.shapes.single().poly!!.size)
    }

    @Test
    fun `every building in the catalogue has art`() {
        val game = Game(37u)
        assertEquals(plots.indices.toList(), game.buildingCatalogue().map { it.model.toInt() })
        for (model in plots) {
            for (size in model.plots) {
                assertTrue(size.width > 0 && size.depth > 0)
                assertTrue(size.seeds.all { it in size.looks.indices })
                for (look in size.looks) {
                    for (fill in look.fills) {
                        assertTrue(fill.polygons.all { shape -> shape.size == 3 || (shape.size >= 6 && shape.size % 2 == 0) })
                        assertTrue(fill.size > 0)
                    }
                }
            }
        }
    }

    private fun plot(design: Int = 5, facing: Float = 0.5f, model: UInt = 0u, wider: Float = 0f): Plot {
        val size = plots[model.toInt()].plots.first()
        return Plot(design = design, x = 100f, y = 200f, facing = facing, width = size.width + wider, depth = size.depth, model = model)
    }

    @Test
    fun `a building shows the design it was saved with`() {
        val one = plots.art(plot(design = 5))!!
        assertSame(one.look, plots.art(plot(design = 5, facing = 2f))!!.look)
        assertTrue((0..40).map { plots.art(plot(design = it))!!.look }.toSet().size > 1)
        // Art for a size that is not in the file stretches to fit.
        assertEquals(1f, one.scaleX)
        val size = plots[0].plots.first()
        assertEquals((size.width + 0.1f) / size.width, plots.art(plot(wider = 0.1f))!!.scaleX)
        assertNull(plots.art(plot(model = 0u).copy(model = 99u)))
    }

    // The map leaves a building out once this much room around its middle
    // is off the picture.
    @Test
    fun `no art lies further from its plot than it says`() {
        for (model in plots) {
            for (size in model.plots) {
                for (look in size.looks) {
                    for ((x, y) in listOf(1f to 1f, 1.1f to 0.9f)) {
                        val reach = PlottedArt(look, lotLook(0, 0f), x, y).reach
                        for (fill in look.fills) {
                            val fall = fill.fall?.let { hypot(it[0], it[1]) } ?: 0f
                            for (shape in fill.polygons) {
                                val round = if (shape.size == 3) shape[2] * maxOf(x, y) else 0f
                                for (i in 0 until (if (shape.size == 3) 2 else shape.size) step 2) {
                                    assertTrue(hypot(shape[i] * x, shape[i + 1] * y) + round + fall <= reach + 1e-3f)
                                }
                            }
                        }
                        assertTrue(reach < hypot(size.width, size.depth))
                    }
                }
            }
        }
    }

    @Test
    fun `cars park inside the plot of their building`() {
        for (model in plots.indices) {
            for (facing in listOf(0f, 1f, PI.toFloat())) {
                val plot = plot(facing = facing, model = model.toUInt())
                val art = plots.art(plot)!!
                val lot = art.parking(plot, 7u)
                assertEquals(7u, lot.plot)
                assertEquals(art.look.bays.size * 2, lot.bays.size)
                val reach = hypot(plot.width, plot.depth) / 2
                for (i in lot.bays.indices step 2) assertTrue(hypot(lot.bays[i] - 100, lot.bays[i + 1] - 200) <= reach)
                assertEquals(art.look.loading != null, lot.loading != null)
            }
        }
        // A plot that faces down the map stands as it is in the file.
        val plot = plot(facing = (PI / 2).toFloat())
        val art = plots.art(plot)!!
        val lot = art.parking(plot, 0u)
        assertTrue(abs(lot.heading - art.look.heading) < 1e-5f)
        assertEquals(100 + art.look.bays[0][0], lot.bays[0], 1e-3f)
        assertEquals(200 + art.look.bays[0][1], lot.bays[1], 1e-3f)
    }
}
