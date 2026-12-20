package com.playroadwright

import com.github.takahirom.roborazzi.RobolectricDeviceQualifiers
import com.playroadwright.game.Point
import com.playroadwright.game.Stroke
import com.playroadwright.game.street
import java.time.Duration
import org.junit.Assert.assertEquals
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
        ShadowChoreographer.setPaused(true)
        ShadowChoreographer.setFrameDelay(Duration.ofMillis(16))
        val app = Robolectric.buildActivity(MainActivity::class.java).setup()
        val unlock = { text: String -> text.startsWith("Unlock ") }
        try {
            Picture(app.get()).use {
                it.settle()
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
                it.click("Expand map")
                it.click("Tile B4")
                it.waitFor("Unlock …", unlock)
            }
            // Robolectric makes the new screen only with frames running.
            ShadowChoreographer.setPaused(false)
            app.recreate()
            ShadowChoreographer.setPaused(true)
            Picture(app.get()).use {
                it.settle()
                it.waitFor("Unlock …", unlock)
            }
        } finally {
            app.pause().stop().destroy()
            Picture.run("the town to save") { PlayModel.closing?.isActive != true }
            Picture.frames(Duration.ofMillis(16))
        }
    }
}
