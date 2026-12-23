package com.playroadwright

import android.graphics.Bitmap
import android.graphics.Canvas
import com.playroadwright.buildings.LotArt
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint
import com.playroadwright.plans.PlanPainter
import com.playroadwright.plans.PlanShapes
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import uniffi.roadwright_native.AffectedBuilding
import uniffi.roadwright_native.BuildingEffect
import uniffi.roadwright_native.FinishedPlan
import uniffi.roadwright_native.PlannedRoad

// A road preview looks as the road will when built, and a refused one
// never does. The same checks as in ios/PlanCheck.swift.
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class PlanDrawingCheck {
    private val lots = LotArt { File(System.getProperty("roadwright.assets"), "MapArt/$it").readBytes() }
    private val art = lots.map

    private fun plan(
        speed: Float = 50 / 3.6f, heights: List<Float> = listOf(0f, 0f), outline: Int = PlanShapes.PLAN,
        buildings: List<AffectedBuilding> = emptyList(),
    ) = FinishedPlan(
        roads = listOf(
            PlannedRoad(
                points = listOf(10f, 20f, 90f, 20f), heights = heights, width = 14f, speed = speed, shift = 0f,
                backward = 2u, shoulder = false, sidewalk = false, strip = false, outline = outline.toUInt())),
        sidewalkWidth = 2f, bridges = emptyList(), slips = emptyList(), turns = emptyList(), busLanes = emptyList(),
        ruler = emptyList(), marks = emptyList(), widthBar = null, buildings = buildings, pass = "", chips = emptyList(), level = 0u)

    // The colour at a place in metres, with two pixels for a metre.
    private fun drawn(plan: FinishedPlan, refused: Boolean = false): (Double, Double) -> Int {
        val picture = Bitmap.createBitmap(200, 80, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(picture)
        canvas.scale(2f, 2f)
        PlanPainter().draw(canvas, MapArtwork(lots), PlanShapes(plan, art, 3.5f, refused), 2f)
        return { x, y -> picture.getPixel((x * 2).toInt(), (y * 2).toInt()) }
    }

    @Test
    fun `a planned road has the surface of the finished one`() {
        val surface = art.roads.surface(50 / 3.6f)
        val built = drawn(plan())
        assertEquals(paint(surface.at(0)), built(50.0, 18.2))
        assertEquals("a road on the ground has no shadow", 0, built(50.0, 39.0))
        val raised = drawn(plan(heights = listOf(1f, 1f)))
        assertEquals(paint(surface.at(1)), raised(50.0, 18.2))
        assertNotEquals(built(50.0, 18.2), raised(50.0, 18.2))
    }

    @Test
    fun `a refused road is one flat colour at any speed and height`() {
        for (heights in listOf(listOf(0f, 0f), listOf(1f, 2f))) {
            for (said in listOf(true, false)) {
                // Rust refuses it, or only the tool does.
                val outline = if (said) art.colours.refused else PlanShapes.PLAN
                val road = drawn(plan(120 / 3.6f, heights, outline), refused = !said)
                for (y in listOf(14.0, 18.2, 20.0, 25.0)) assertEquals(PlanShapes.FLAT, road(50.0, y))
            }
        }
    }

    @Test
    fun `a building in the way shows over the road`() {
        val home = AffectedBuilding(50f, 20f, 0f, 8f, 8f, BuildingEffect.REMOVED, art.colours.refused.toUInt())
        val built = drawn(plan())
        val blocked = drawn(plan(buildings = listOf(home)))
        assertNotEquals(built(50.0, 18.0), blocked(50.0, 18.0))
        assertEquals(built(40.0, 18.2), blocked(40.0, 18.2))
    }
}
