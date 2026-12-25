package com.playroadwright.game

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.TownStore
import java.lang.ref.WeakReference
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.test.fail
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.withTimeout
import uniffi.roadwright_native.Status

// How a session ends. The Swift session has no scope to cancel, so these
// have no Swift check.
class SessionTest {
    @Test
    fun `a closed session lets go of everyone who waits`() = checking {
        val closing = CoroutineScope(coroutineContext + Job())
        val session = Session(store("Closed"), closing, example = { river })
        session.load(Source.Resume)
        session.settle()
        // Queued, but not yet run when the scope goes.
        session.save()
        closing.cancel()
        withTimeout(5.seconds) { session.waitForInput() }
        // Nothing runs any more. Nothing may hang or stay busy either.
        session.load(Source.Resume)
        session.save()
        withTimeout(5.seconds) { session.waitForInput() }
        assertFalse(session.loading)

        // The same for a town that was still on its way in.
        val early = CoroutineScope(coroutineContext + Job())
        val opening = Session(store("Opening"), early, example = { river })
        opening.load(Source.Resume)
        early.cancel()
        withTimeout(5.seconds) { opening.waitForInput() }
        assertFalse(opening.loading)
        assertNull(opening.map)
    }

    @Test
    fun `a closed session stops stepping the town`() = checking {
        val closing = CoroutineScope(coroutineContext + Job())
        val session = Session(store("Stopped"), closing, example = { river })
        session.load(Source.Resume)
        session.settle()
        session.play(Playback.Speed.NORMAL)
        closing.cancel()
        // The screen runs this loop in a scope of its own. It must end, and
        // not spin on a queue that drops every step.
        var wakes = 0
        withTimeout(5.seconds) {
            session.play {
                wakes += 1
                it
            }
        }
        assertTrue(wakes <= 1)
    }

    // The road memory of a session lives in a weak map. It must not hold
    // its session, or no closed session would ever be let go.
    @Test
    fun `a closed session with road memory is let go`() = checking {
        val closing = CoroutineScope(coroutineContext + Job())
        val gone = sessionIn(closing, store("Dropped"))
        closing.cancel()
        closing.coroutineContext[Job]!!.join()
        repeat(50) {
            if (gone.get() == null) return@checking
            System.gc()
            Thread.sleep(20)
        }
        fail("A closed session stays in memory: something still holds it.")
    }

    // System Back goes one step back in the open tool, then closes it.
    // With no tool open, it is the app's.
    @Test
    fun `Back drops the pin, then closes the tool`() = checking {
        val session = session(store("Back"))
        session.load(Source.Import(river))
        session.settle()
        assertFalse(session.back())
        session.street()
        session.touch(Stroke(Point(137.0, 400.0), 1.05), ended = true)
        session.settle()
        assertTrue(session.start != null && session.tool?.canGoBack == true)
        assertTrue(session.back())
        session.settle()
        assertTrue(session.drawing && session.start == null && session.tool?.canGoBack == false)
        assertTrue(session.back())
        assertFalse(session.drawing)
    }

    @Test
    fun `flush runs what is queued and saves the town`() = checking {
        val store = store("Flush")
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        session.street()
        session.touch(Stroke(Point(137.0, 400.0), 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        assertTrue(session.flush())
        assertEquals(2760, store.resume()?.game?.advance(0u)?.budget)
        // A moved camera waits a while to be saved. A flush does not.
        val view = Camera(70.0, 80.0, 2.0)
        session.camera = view
        session.saveCamera()
        session.flush()
        assertEquals(view, store.resume()?.camera)
        assertTrue(session.saved && session.cameraSave == null)
        assertNull(session.error)
    }

    @Test
    fun `step moves a paused town by exactly the steps asked`() = checking {
        val session = session(store("Step"))
        session.load(Source.Import(river))
        session.settle()
        val start = session.status!!.tick
        session.step(250)
        session.settle()
        assertEquals(start + 250u, session.status!!.tick)
        assertFalse(session.playing || session.saved)
    }

    // Opening a tool can add a watcher while the others still read for a
    // new status. The action finishes, and the new one sees the next status.
    @Test
    fun `a watcher can join while a status is about to show`() = checking {
        val session = session(store("Joining"))
        session.load(Source.Import(river))
        session.settle()
        var shown = 0
        var joined = false
        session.watch(object : Session.Watcher {
            override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
                if (joined) return
                joined = true
                session.watch(object : Session.Watcher {
                    override fun shown(previous: Status?, status: Status) {
                        shown += 1
                    }
                })
            }
        })
        val start = session.status!!.tick
        session.step(1)
        session.waitForInput()
        assertNull(session.error)
        assertEquals(start + 1u, session.status!!.tick)
        session.step(1)
        session.waitForInput()
        assertTrue(joined && shown > 0)
    }

    // A watcher that fails while it reads for a new status cannot leave
    // the action half done, nor keep the next watcher from reading.
    @Test
    fun `a watcher that fails before a status shows lets the action finish`() = checking {
        val store = store("Showing")
        val session = session(store)
        var read = 0
        session.watch(object : Session.Watcher {
            override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) =
                error("watcher failed")
        })
        session.watch(object : Session.Watcher {
            override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
                read += 1
            }
        })
        session.load(Source.Import(river))
        session.waitForInput()
        assertEquals("watcher failed", session.error)
        assertTrue(session.camera != null && session.slots.isNotEmpty())
        session.error = null

        // An edit is noted and saved.
        session.enqueue { session.commit("bridge") { it.buildBridge() } }
        session.waitForInput()
        assertEquals(listOf<Any?>("bridge"), session.notes)
        assertEquals(2760, store.resume()?.game?.advance(0u)?.budget)
        assertEquals("watcher failed", session.error)
        session.error = null

        // Undo takes the note back and saves the town as it was.
        session.undo()
        session.waitForInput()
        assertTrue(session.notes.isEmpty())
        assertEquals(3000, store.resume()?.game?.advance(0u)?.budget)
        session.error = null

        // A step still marks the town as not saved.
        session.step(1)
        session.waitForInput()
        assertFalse(session.saved)
        assertEquals(4, read)
    }
}

// A session that read its road memory, held only weakly.
private fun sessionIn(scope: CoroutineScope, store: TownStore): WeakReference<Session> {
    val session = Session(store, scope, example = { river })
    session.roadMemory.group = 1
    return WeakReference(session)
}
