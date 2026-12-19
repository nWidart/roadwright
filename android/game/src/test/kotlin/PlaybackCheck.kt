package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.launch

// Ports ios/PlaybackCheck.swift. Drawing a vehicle between two steps comes
// with the map.
class PlaybackCheck {
    @Test
    fun checkPlayback() = checking {
        val start = Playback.now()
        val playback = Playback(start)
        assertEquals(0, playback.steps(start + 49.milliseconds, 0u))
        assertEquals(1, playback.steps(start + 62.milliseconds, 0u))
        assertEquals(start + 100.milliseconds, playback.deadline)
        assertEquals(2, playback.steps(start + 175.milliseconds, 1u))
        assertEquals(start + 200.milliseconds, playback.deadline)
        val late = start + 30.seconds
        assertEquals(3, playback.steps(late, 3u))
        assertEquals(0, playback.steps(late, 6u))
        assertEquals(late + 50.milliseconds, playback.deadline)
        val normal = Playback(start)
        for (tick in 1..20) {
            val time = start + (tick * 50).milliseconds
            assertEquals(1, normal.steps(time, (tick - 1).toULong()))
        }
        checkMotion()

        // Start just before an autosave, with traffic on the new bridge.
        val store = TownStore(root)
        val reference = store.add(river)
        assertTrue(reference.game.buildBridge())
        reference.game.advance(99u)
        store.save(reference)
        val session = session(store)
        session.load(Source.Resume)
        session.waitForInput()
        assertEquals(99uL, session.status?.tick)
        session.playing = true
        var wakes = 0
        session.play { deadline ->
            wakes += 1
            when (wakes) {
                1 -> deadline + 125.milliseconds
                2 -> {
                    // The batch must stop at 100 and save before taking the other two steps.
                    assertTrue(session.status?.tick == 100uL && session.saved)
                    reference.game.advance(1u)
                    assertContentEquals(reference.game.save(), store.resume()?.game?.save())
                    deadline + 75.milliseconds
                }
                else -> {
                    assertTrue(session.status?.tick == 102uL && !session.saved)
                    val previous = reference.game.advance(1u)
                    val frame = reference.game.advance(1u)
                    assertTrue(frame.vehicles > 0u)
                    assertEquals(frame.positions, session.status?.positions)
                    assertEquals(frame.clock, session.status?.clock)
                    assertEquals(deadline, session.trafficDeadline)
                    assertEquals(frame.motion, session.status?.motion)
                    assertEquals(frame.positions.size, frame.motion.size)
                    assertEquals(previous.positions.take(2), frame.motion.take(2))
                    // At 60 Hz the display samples the last 50 ms step three times.
                    // Each sample must be further along than the one before.
                    val blends = listOf(33, 17, 0).map {
                        Playback.blend(deadline - it.milliseconds, session.trafficDeadline)
                    }
                    assertTrue(0 < blends[0] && blends[0] < blends[1] && blends[1] < blends[2] && blends[2] == 1f)
                    // The app going to the background stops play and queues a final save.
                    session.playing = false
                    assertNull(session.trafficDeadline)
                    session.save()
                    deadline + 60.seconds
                }
            }
        }
        session.waitForInput()
        val resumed = store.resume()!!
        assertTrue(wakes == 3 && session.saved && session.status?.tick == 102uL)
        assertContentEquals(reference.game.save(), resumed.game.save())

        // The screen can see two taps as one update. A wake from before the
        // pause must not advance the new run, even if it arrives late.
        session.playing = true
        assertNull(session.trafficDeadline)
        var restarted = false
        session.play { deadline ->
            if (!restarted) {
                session.playing = false
                session.playing = true
                restarted = true
                deadline + 60.seconds
            } else {
                assertEquals(102uL, session.status?.tick)
                session.playing = false
                deadline
            }
        }
        session.waitForInput()
        assertTrue(restarted && !session.playing && session.status?.tick == 102uL)

        // A cancelled view task must not advance the town after waking.
        session.playing = true
        launch {
            session.play { deadline ->
                currentCoroutineContext().cancel()
                deadline
            }
        }.join()
        assertEquals(102uL, session.status?.tick)
        assertNull(session.error)
    }

    private fun checkMotion() {
        val end = Playback.now()
        assertEquals(0f, Playback.blend(end - 80.milliseconds, end))
        assertEquals(0.5f, Playback.blend(end - 25.milliseconds, end))
        assertEquals(1f, Playback.blend(end + 1.seconds, end))
        assertEquals(1f, Playback.blend(end - 25.milliseconds, null))
    }
}
