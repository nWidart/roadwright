package com.playroadwright.game

import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.TownStore
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.launch

// Ports ios/PlaybackCheck.swift.
class PlaybackCheck {
    // A window over the game holds the clock and keeps the player's choice.
    @Test
    fun `a window holds the clock and gives it back`() = checking {
        val session = session(store("covered"))
        session.playing = true
        session.covered = true
        assertFalse(session.playing)
        session.covered = false
        assertTrue(session.playing)
        // A town paused before or under the window stays paused.
        session.covered = true
        session.playing = false
        session.covered = false
        assertFalse(session.playing)
        session.covered = true
        session.covered = false
        assertFalse(session.playing)
    }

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
        val session = openBeforeAutosave(store, reference)
        session.playing = true
        var wakes = 0
        session.play { deadline ->
            wakes += 1
            when (wakes) {
                1 -> deadline + 125.milliseconds
                2 -> {
                    // The batch must stop at 100 and save before taking the other two steps.
                    // The file is written beside the next steps, so wait for it here.
                    session.waitForInput()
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
                    assertContentEquals(frame.positions, session.status?.positions)
                    assertEquals(frame.clock, session.status?.clock)
                    assertEquals(deadline, session.trafficDeadline)
                    assertContentEquals(frame.motion, session.status?.motion)
                    assertEquals(frame.positions.size, frame.motion.size)
                    assertEquals(previous.positions.take(2), frame.motion.take(2))
                    // At 60 Hz the display samples the last 50 ms step three times.
                    // The two in-between positions must advance toward the current one.
                    val positions = frame.positions
                    val motion = frame.motion
                    var remaining = hypot(positions[0] - motion[0], positions[1] - motion[1])
                    for (ms in listOf(33, 17)) {
                        val blend = Playback.blend(deadline - ms.milliseconds, session.trafficDeadline)
                        val pose = VehiclePose().place(positions, motion, 0, blend)
                        val distance = hypot(positions[0] - pose.x, positions[1] - pose.y)
                        assertTrue(distance > 0 && distance < remaining)
                        remaining = distance
                    }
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
                session.street()
                deadline
            }
        }
        session.waitForInput()
        assertTrue(restarted && session.drawing && session.status?.tick == 102uL)
        session.stopDrawing()
        session.waitForInput()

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

        // The second row turns through the seam at ±π. Include acceleration on both axes.
        val positions = floatArrayOf(1f, 2f, 0f, 0f, 0f, 14f, 8f, -3f, 1f, 3f)
        val motion = floatArrayOf(1f, 2f, 0f, 0f, 0f, 10f, 4f, 3f, 2f, -1f)
        fun pose(t: Float) = VehiclePose().place(positions, motion, VehiclePose.STRIDE, t)
        assertTrue(pose(0f).x == 10f && pose(0f).y == 4f)
        assertTrue(pose(0.5f).x == 12.5f && pose(0.5f).y == 5.75f)
        assertTrue(abs(pose(0.5f).heading - PI.toFloat()) < 0.00001f && pose(0.5f).kind == 3)
        assertTrue(pose(1f).x == 14f && pose(1f).y == 8f)
        val stopped = VehiclePose().place(positions, motion, 0, 0.5f)
        assertTrue(stopped.x == 1f && stopped.y == 2f && stopped.kind == 0)
    }
}
