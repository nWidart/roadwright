package com.playroadwright

import com.github.takahirom.roborazzi.RobolectricDeviceQualifiers
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.street
import java.time.Duration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowChoreographer

// Android makes the screen again when the phone turns, folds or unfolds,
// or its window changes size. What the player chose must outlast it.
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], qualifiers = RobolectricDeviceQualifiers.Pixel7)
class TurnCheck {
    @Test
    fun `A chosen land tile outlasts a new screen`() {
        val unlock = { text: String -> text.startsWith("Unlock ") }
        turned({
            // Bridge the river and play on to level 2, which earns a
            // tile token.
            it.session.street()
            it.settle()
            it.session.touch(Stroke(Point(130.0, 400.0), 1.0), ended = true)
            it.session.touch(Stroke(Point(370.0, 400.0), 1.0), ended = true)
            it.settle()
            it.session.stopDrawing()
            it.step(6000)
            assertEquals(2u, it.session.status?.level)
            it.clickStart("Expand map")
            it.click("Tile B4")
            it.waitFor("Unlock …", unlock)
        }) { it.waitFor("Unlock …", unlock) }
    }

    @Test
    fun `A question before deleting a town outlasts a new screen`() = turned({
        it.session.saveCopy("Old plan")
        it.click("Menu")
        it.click("Saved games")
        it.click("Delete Old plan from this device")
        it.find("Delete local save")
    }) {
        // The question shows in a window of its own.
        Picture.run("the question") { runCatching { it.find("Delete local save") }.isSuccess }
    }

    // The lights stay open over a turn, so the figures from before the last
    // change stay too.
    @Test
    fun `The lights keep what they compare with on a new screen`() {
        fun Picture.before() = (session.tool as JunctionTool).lights?.phases?.first()?.before
        turned({
            it.measureLights()
            assertTrue(it.before()!!.isNotEmpty())
        }) {
            assertTrue("The new screen", !it.before().isNullOrEmpty())
            it.step(100)
            assertTrue("The town goes on", it.before()!!.isNotEmpty())
            it.click("Signs")
            it.click("Lights")
            assertEquals("The tab opens again", "", it.before())
        }
    }

    // Run `before`, make the screen again and run `after` on the new one.
    private fun turned(before: (Picture) -> Unit, after: (Picture) -> Unit) {
        ShadowChoreographer.setPaused(true)
        ShadowChoreographer.setFrameDelay(Duration.ofMillis(16))
        val app = Robolectric.buildActivity(MainActivity::class.java).setup()
        try {
            Picture(app.get()).use {
                it.settle()
                before(it)
            }
            // Robolectric makes the new screen only with frames running.
            ShadowChoreographer.setPaused(false)
            app.recreate()
            ShadowChoreographer.setPaused(true)
            Picture(app.get()).use {
                it.settle()
                after(it)
            }
        } finally {
            app.pause().stop().destroy()
            Picture.run("the town to save") { PlayModel.closing?.isActive != true }
            Picture.frames(Duration.ofMillis(16))
        }
    }
}
