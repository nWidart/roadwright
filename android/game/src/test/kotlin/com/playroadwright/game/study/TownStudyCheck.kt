package com.playroadwright.game.study

import com.playroadwright.game.Checking
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.buildings.available
import com.playroadwright.game.buildings.limits
import com.playroadwright.game.checking
import com.playroadwright.game.grown
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.river
import com.playroadwright.game.roads.street
import com.playroadwright.game.settle
import java.io.File
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlin.time.TestTimeSource
import uniffi.roadwright_native.FieldMode
import uniffi.roadwright_native.InspectionRequest

// The layers and marks of the map in grown towns, as in the iOS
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

    private suspend fun Checking.town(name: String, steps: Int = 100): Playing {
        val playing = Playing(session(store("Study")))
        val file = File(System.getProperty("roadwright.playtests"), "$name.json").readBytes()
        playing.session.load(Source.Import(file))
        playing.session.settle()
        playing.session.step(steps)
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
        // The mark goes with the town, and not to a building picked next.
        town.session.step(20)
        town.session.settle()
        assertEquals(own.groups[0], layers.overlay!!.selected?.let { layers.overlay!!.groups[it] })
        val twin = own.freight!!.links.let { links ->
            town.session.map!!.lots.first { lot -> lot.plot.x != trader.x && links.any { it.caption.isNotEmpty() && (it.toX == lot.plot.x || it.fromX == lot.plot.x) } }
        }.plot
        town.inspection.inspect(InspectionRequest.Building(twin.x, twin.y))
        town.session.settle()
        assertTrue(layers.overlay!!.freight!!.focused && layers.overlay!!.selected == null)
        town.inspection.dismiss()
        town.session.settle()
        assertTrue(!layers.overlay!!.freight!!.focused && layers.overlay!!.selected == null)
        assertEquals(own.groups[0], layers.overlay!!.filter)
    }

    @Test
    fun `noise and air lay a field over the ground in sight`() = checking {
        val town = town("level-25")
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
    // Also with no layer open. The field goes with the finger, and a
    // building that went up is not counted twice.
    @Test
    fun `a building that is placed shows its noise and air`() = checking {
        val town = town("level-25", steps = 20)
        val session = town.session
        val field = town.study.field
        val model = session.deck.choices.first { it.available && it.name == "Copper factory" }.model
        session.buildings(BuildingTool.Mode.Place(model))
        val tool = session.tool as BuildingTool
        val spot = session.map!!.roads.firstNotNullOf { road ->
            val line = road.line
            val dx = (line[2] - line[0]).toDouble()
            val dy = (line[3] - line[1]).toDouble()
            val length = hypot(dx, dy)
            Point(line[0] + dx / 2 - dy / length * 30, line[1] + dy / 2 + dx / length * 30).takeIf { at ->
                session.ask { it.buildingSite(at.x.toFloat(), at.y.toFloat(), model, null, false).allowed } == true
            }
        }
        val view = Bounds.around(spot.x, spot.y, 300.0)
        session.touch(Stroke(spot, 1.0), ended = false)
        session.settle()
        town.look(view)
        val both = assertNotNull(field.shown)
        assertEquals(FieldMode.BOTH, both.subject.mode)
        assertEquals(tool.site!!.plot!!.x, both.subject.proposal!!.x)
        assertEquals(listOf(false, true), tool.site!!.limits(null).map { it.noise })
        assertEquals(listOf(true), tool.site!!.limits(MapLayer.NOISE).map { it.noise })

        town.show(MapLayer.AIR)
        town.look(view)
        assertEquals(FieldMode.AIR, field.shown!!.subject.mode)
        assertNotNull(field.shown!!.subject.proposal)

        session.touch(Stroke(spot, 1.0), ended = true)
        session.settle()
        assertNull(field.shown!!.subject.proposal)
        town.show(null)
        town.look(view)
        assertNull(field.shown)
    }

    @Test
    fun `an edit brings its new field with its map`() = checking {
        val town = town("level-25")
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

    // While it plays they are read now and then. A clock that stands still
    // never gets that far, so only the pause brings them up to date.
    @Test
    fun `the worst junctions keep up with the town`() = checking {
        val town = town("level-18", steps = 240)
        val session = town.session
        val marks = RoadMarks(session, TestTimeSource())
        suspend fun now() = session.ask { it.lostTimeRings() }
        session.step(10)
        session.settle()
        val first = marks.rings
        assertEquals(listOf(1u), first.map { it.rank })
        assertEquals(now(), first)
        val stop = session.status!!.tick + 15u
        session.playing = true
        session.play { deadline ->
            if (session.status!!.tick >= stop) session.playing = false
            deadline
        }
        session.settle()
        assertEquals(first, marks.rings)
        marks.look()
        session.waitForScreen()
        assertTrue(marks.rings != first && marks.rings == now())
    }

    @Test
    fun `a new road says how drivers took to it`() = checking {
        val town = Playing(session(store("Notes")))
        val session = town.session
        val marks = town.study.marks
        session.load(Source.Import(grown("level-3")))
        session.settle()
        val before = marks.notes(1.0)
        session.street()
        val road = session.map!!.roads.first().line
        for ((x, y) in listOf(0 to 0, -60 to 60)) {
            session.touch(Stroke(Point(road[0].toDouble() + x, road[1].toDouble() + y), 1.0), ended = true)
        }
        session.settle()
        // They hide while a tool draws, and come back with the map.
        assertTrue(session.canUndo && marks.notes(1.0).isEmpty())
        session.stopDrawing()
        session.settle()
        val notes = marks.notes(1.0)
        assertTrue(notes.last() !in before && notes.last().opacity == 1f && notes.last().text.isNotEmpty())
        // Far out there are few, and further out none.
        assertTrue(marks.most(1.0) == null && marks.most(0.3) == 2)
        assertTrue(marks.notes(0.3).isNotEmpty() && marks.notes(0.2).isEmpty())
    }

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
