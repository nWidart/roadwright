package com.playroadwright

import com.playroadwright.game.Session
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.Camera
import java.time.Duration
import kotlinx.coroutines.delay
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Robolectric
import org.robolectric.RuntimeEnvironment
import uniffi.roadwright_native.Status

// The rules the pictures depend on. These take no pictures.
class PicturesTest : Pictures() {
    // A camera move asks for a sharper picture a frame later, painted on
    // another thread. A picture taken before it shows a blurred map.
    @Test
    fun `settle waits for the picture of a moved camera`() = app {
        open(playtest("level-100"))
        val town = session.map!!.openingFrame
        session.camera = Camera(town.midX, town.midY, 0.4)
        settle()
        Picture.frames(Duration.ofMillis(100))
        assertTrue("The map was still being painted", overview.settled(session.map))
    }

    // An action waits in the session's queue and runs on the worker.
    @Test
    fun `settle waits for what the session has queued`() = app {
        val start = session.status!!.tick
        session.step(500)
        settle()
        assertEquals(start + 500u, session.status!!.tick)
    }

    // On a busy machine the next step is due before the last one is done.
    @Test
    fun `a tap reaches a slow town while it plays`() = app {
        session.watch(object : Session.Watcher {
            override suspend fun stepping(from: Status, to: Status) = delay(60)
        })
        session.play(Playback.Speed.FASTEST)
        click("Pause")
        assertFalse(session.playing)
    }

    // The shipped app keeps its town through a turn of the phone.
    @Test
    fun `a turned phone keeps the model`() {
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup()
        val model = activity.get().model
        RuntimeEnvironment.setQualifiers("+land")
        activity.recreate()
        assertSame(model, activity.get().model)
        activity.pause().stop().destroy()
        Picture.run("the town to save") { PlayModel.closing?.isActive != true }
    }
}
