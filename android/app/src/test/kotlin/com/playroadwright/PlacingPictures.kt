package com.playroadwright

import com.playroadwright.game.Source
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.BuildingTool.Mode
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.buildings.copyWithUnlimitedBuildings
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.towns.Camera
import java.time.Duration
import kotlin.math.hypot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.FieldMode

// A new building: what it would mean where the finger holds it, in a town
// with the field of noise and air and in one with the old rules, and a row
// along a road.
class PlacingPictures : Pictures() {
    private val Picture.tool get() = session.tool as BuildingTool
    private val Picture.dp get() = activity.resources.displayMetrics.density

    // A free place beside a street in the middle of the screen, for the
    // building of this name.
    private fun Picture.placing(name: String, town: String = "level-5"): Pair<Float, Float> {
        open(playtest(town))
        step(50)
        // A copy with every card plays by the old rules.
        if (town == "level-5") session.copyWithUnlimitedBuildings()
        settle()
        val model = session.deck.choices.first { it.name == name }.model
        val spot = checkNotNull(free(model)) { "No room for a $name" }
        session.camera = Camera(spot.x, spot.y, 1.0)
        settle()
        return map.width / 2f / dp to map.height / 2f / dp
    }

    private fun Picture.free(model: UInt): Point? {
        session.buildings(Mode.Place(model))
        return session.map!!.roads.firstNotNullOfOrNull { road ->
            val line = road.line
            val dx = (line[2] - line[0]).toDouble()
            val dy = (line[3] - line[1]).toDouble()
            val length = hypot(dx, dy)
            val at = Point(line[0] + dx / 2 - dy / length * 30, line[1] + dy / 2 + dx / length * 30)
            session.touch(Stroke(at, 1.0), ended = false)
            settle()
            at.takeIf { tool.site?.allowed == true }
        }.also { session.cancelTouch() }
    }

    @Test fun factory() = app {
        val (x, y) = placing("Copper factory", "level-25")
        hold(x, y) {
            Picture.run("the field") { model.study.field.shown?.subject?.proposal != null }
            assertEquals(FieldMode.BOTH, model.study.field.shown!!.subject.mode)
            assertEquals(2, tool.site!!.placing!!.reach.size)
            take("placing-factory")
        }
        settle()
        assertNull(model.study.field.shown)
    }

    // An open noise layer keeps its field and its circle, and no other.
    @Test fun noise() = app {
        val (x, y) = placing("Copper factory", "level-25")
        model.progress.layers.showLayer(MapLayer.NOISE)
        settle()
        hold(x, y) {
            Picture.run("the field") { model.study.field.shown?.subject?.proposal != null }
            assertEquals(FieldMode.NOISE, model.study.field.shown!!.subject.mode)
            take("placing-factory-noise")
        }
    }

    @Config(fontScale = 2f)
    @Test fun largest() = app {
        val (x, y) = placing("Copper factory")
        hold(x, y) { take("placing-factory-large") }
    }

    @Config(qualifiers = "+land")
    @Test fun landscape() = app {
        val (x, y) = placing("Small residential")
        hold(x, y) { take("placing-home-landscape") }
    }

    // A finger that slides at once puts up a row, without the magnifier.
    @Test fun row() = app {
        session.load(Source.Sandbox)
        settle()
        val home = session.deck.choices.first { it.kind == 0u }.model
        val street = session.map!!.roads.maxBy { it.bounds.width + it.bounds.height }.line
        session.camera = Camera((street[0] + street[street.size - 2]) / 2.0, (street[1] + street[street.size - 1]) / 2.0, 1.3)
        session.buildings(Mode.Place(home))
        settle()
        val lots = session.map!!.lots.size
        // From one end of the street to the other, beside it.
        val dx = (street[street.size - 2] - street[0]) / 260.0
        val dy = (street[street.size - 1] - street[1]) / 260.0
        fun beside(along: Int) = Point(street[0] + dx * along + dy * 14, street[1] + dy * along - dx * 14)
        var stroke = Stroke(beside(20), 1.3)
        session.touch(stroke, ended = false)
        for (along in 32..240 step 12) {
            stroke = stroke.moved(beside(along))
            session.touch(stroke, ended = false)
        }
        settle()
        assertNotNull(tool.row)
        assertNull(model.partners.of(tool).lensRoom)
        assertTrue(session.map!!.lots.size > lots + 1)
        take("placing-row")
        session.touch(stroke, ended = true)
        settle()
        take("placing-row-built")
    }

    // The same from the finger: a slide on the map shows no magnifier.
    @Test fun `a slide has no magnifier and a rest has one`() = app {
        val (x, y) = placing("Small residential")
        hold(x, y) {
            Picture.frames(Duration.ofMillis(400))
            settle()
            assertNotNull(scene.finger)
            assertNotNull(tool.site)
        }
        val lots = session.map!!.lots.size
        assertNotNull(model.partners.of(tool).lensRoom)
        // The free place was to the left of a street that goes this way.
        drag(x, y, x + 1, y + 7)
        settle()
        assertTrue(session.map!!.lots.size > lots)
        assertNotNull(tool.built)
        assertNull(tool.row)
    }
}
