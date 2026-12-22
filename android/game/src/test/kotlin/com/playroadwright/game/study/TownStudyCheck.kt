package com.playroadwright.game.study

import com.playroadwright.game.Checking
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.river
import com.playroadwright.game.settle
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue
import uniffi.roadwright_native.FieldMode
import uniffi.roadwright_native.InspectionRequest

// The layers and marks of the map in the largest town, as in the iOS
// MapStudyCheck.
class TownStudyCheck {
    private class Playing(val session: Session) {
        val layers = MapLayers(session)
        val inspection = Inspection(session).also { it.picked = layers::picked }
        val study = MapStudy(session, layers)

        suspend fun show(layer: MapLayer?) {
            layers.showLayer(layer)
            session.settle()
        }

        // As the map does whenever something shows that it draws.
        suspend fun look(view: Bounds) {
            study.field.look(view)
            session.waitForScreen()
        }
    }

    private suspend fun Checking.town(name: String): Playing {
        val playing = Playing(session(store("Study")))
        val file = File(System.getProperty("roadwright.playtests"), "$name.json").readBytes()
        playing.session.load(Source.Import(file))
        playing.session.settle()
        playing.session.step(600)
        playing.session.settle()
        return playing
    }

    @Test
    fun `freight shows seven states and the links of the picked building`() = checking {
        val town = town("level-100")
        val layers = town.layers
        town.show(MapLayer.LOGISTICS)
        val all = layers.overlay!!
        val freight = all.freight!!
        assertEquals(freight.states.map { it.name }, all.layer.scale.bands.map { it.label })
        assertEquals(freight.states.map { it.colour.toInt() }, all.layer.scale.bands.map { it.rgb })
        assertEquals(freight.states.map { it.count.toInt() }, all.counts)
        assertEquals(all.groups.size, all.counts.sum())
        assertTrue(!freight.focused && all.captions.isEmpty())

        val trader = town.session.ask { game ->
            town.session.map!!.lots.first { lot ->
                game.inspect(InspectionRequest.Building(lot.plot.x, lot.plot.y))
                game.freightLinks().links.any { it.caption.isNotEmpty() }
            }.plot.also { game.inspect(InspectionRequest.Clear) }
        }!!
        town.inspection.inspect(InspectionRequest.Building(trader.x, trader.y))
        town.session.settle()
        val own = layers.overlay!!
        assertTrue(own.freight!!.focused && own.groups.size <= 24, "The card picks the links at once")
        assertTrue(own.captions.any { it != null })
        layers.filterLayer(own.groups[0])
        town.session.settle()
        layers.findNext(350.0, 600.0)
        town.session.settle()
        assertEquals(own.groups[0], layers.overlay!!.selected?.let { layers.overlay!!.groups[it] })
        town.inspection.dismiss()
        town.session.settle()
        assertTrue(!layers.overlay!!.freight!!.focused && layers.overlay!!.selected == null)
        assertEquals(own.groups[0], layers.overlay!!.filter)
    }

    @Test
    fun `noise and air lay a field over the ground in sight`() = checking {
        val town = town("level-100")
        val field = town.study.field
        val lot = town.session.map!!.lots[0].bounds
        val view = Bounds.of(lot.midX - 200, lot.midY - 400, 400.0, 800.0)
        town.look(view)
        assertNull(field.shown)

        town.show(MapLayer.NOISE)
        town.look(view)
        val noise = assertNotNull(field.shown)
        assertTrue(noise.subject.mode == FieldMode.NOISE && noise.covers(view) && town.layers.overlay!!.showsField)
        assertTrue(field.hint.startsWith("Purple"), field.hint)
        // The same picture serves until the view leaves it.
        town.look(view.offset(5.0, 5.0))
        assertSame(noise, field.shown)
        val far = view.offset(3000.0, 0.0)
        town.look(far)
        assertTrue(field.shown !== noise && field.shown!!.covers(far))

        // One band alone shows its plots, and the field goes.
        town.layers.filterLayer(1)
        town.session.settle()
        town.look(view)
        assertTrue(field.shown == null && !town.layers.overlay!!.showsField)

        town.show(MapLayer.AIR)
        town.look(view)
        assertEquals(FieldMode.AIR, field.shown?.subject?.mode)
        assertTrue(field.hint.startsWith("Amber"), field.hint)
        town.show(null)
        town.look(view)
        assertNull(field.shown)
    }

    // The field of a factory goes with the factory.
    @Test
    fun `an edit brings its new field with its map`() = checking {
        val town = town("level-100")
        val session = town.session
        val loud = session.ask { game ->
            session.map!!.lots.first { game.emissionsNow(it.plot.x, it.plot.y)?.contains("Noise") == true }.plot
        }!!
        town.show(MapLayer.NOISE)
        town.look(Bounds.of(loud.x - 200.0, loud.y - 200.0, 400.0, 400.0))
        val before = field(town)
        session.enqueue { session.commit { it.removeBuilding(it.buildingTarget(loud.x, loud.y)!!) } }
        session.settle()
        val after = field(town)
        assertNotSame(before, after)
        assertFalse(before.picture.rgba.contentEquals(after.picture.rgba))
    }

    private fun field(town: Playing) = assertNotNull(town.study.field.shown)

    @Test
    fun `the pixels of a field become plain colours`() {
        val pixels = listOf(0, 0, 0, 0, 128, 64, 0, 128, 10, 20, 30, 255).map { it.toByte() }.toByteArray()
        assertContentEquals(intArrayOf(0, 0x80ff8000.toInt(), 0xff0a141e.toInt()), GroundField.colours(pixels))
    }

    // It colours the plots, as before.
    @Test
    fun `a town with the old rules has no field`() = checking {
        val town = Playing(session(store("Old")))
        town.session.load(Source.Import(river))
        town.session.settle()
        town.show(MapLayer.NOISE)
        town.look(Bounds.of(0.0, 0.0, 400.0, 800.0))
        assertTrue(town.study.field.shown == null && !town.layers.overlay!!.showsField)
    }
}
