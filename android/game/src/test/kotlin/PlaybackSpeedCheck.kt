package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.microseconds
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

// Ports ios/PlaybackSpeedCheck.swift. The menu, the buildings and the
// district planner come later, so their cases wait for them.
class PlaybackSpeedCheck {
    @Test
    fun checkPlaybackSpeeds() = checking {
        val start = Playback.now()
        for ((speed, ticks) in listOf(Playback.Speed.NORMAL to 20, Playback.Speed.FAST to 40, Playback.Speed.FASTEST to 80)) {
            val clock = Playback(start, speed)
            val step = 1.seconds / ticks
            for (index in 1..ticks) {
                val due = start + step * index
                assertEquals(due, clock.deadline)
                assertEquals(1, clock.steps(due, (index - 1).toULong()))
            }
            assertEquals(0.5f, Playback.blend(start + step / 2, start + step, speed))
            val late = start + 60.seconds
            assertEquals(3, clock.steps(late, 0u))
            assertEquals(late + step, clock.deadline)
        }

        // Halfway through a normal tick, half a fast tick remains.
        val clock = Playback(start)
        clock.changeSpeed(Playback.Speed.FAST, start + 25.milliseconds)
        assertEquals(start + 37_500.microseconds, clock.deadline)
        clock.changeSpeed(Playback.Speed.NORMAL, start + 25.milliseconds)
        assertEquals(start + 50.milliseconds, clock.deadline)

        val store = store("Speeds")
        val town = store.add(river)
        town.game.advance(99u)
        store.save(town)
        val session = session(store)
        session.load(Source.Resume)
        session.waitForInput()
        assertTrue(!session.playing && session.speed == Playback.Speed.NORMAL)
        // Tapping the speed while paused starts play. Each tap advances one speed.
        for (expected in listOf(Playback.Speed.FAST, Playback.Speed.FASTEST, Playback.Speed.NORMAL)) {
            session.play(session.speed.next)
            assertTrue(session.playing && session.speed == expected)
        }

        var wakes = 0
        var firstFastest = start
        session.play { deadline ->
            wakes += 1
            when (wakes) {
                1 -> {
                    // A late wake for the old speed must not run a batch.
                    session.play(Playback.Speed.FASTEST)
                    deadline + 1.seconds
                }
                2 -> {
                    assertTrue(session.status?.tick == 99uL && session.speed == Playback.Speed.FASTEST)
                    firstFastest = deadline
                    deadline + 25.milliseconds
                }
                3 -> {
                    // The autosave writes its file beside the next steps.
                    session.waitForInput()
                    assertTrue(session.status?.tick == 100uL && session.saved)
                    assertEquals(100uL, store.resume()?.game?.advance(0u)?.tick)
                    assertEquals(firstFastest + 12_500.microseconds, deadline)
                    firstFastest + 25.milliseconds
                }
                else -> {
                    assertTrue(session.status?.tick == 102uL && !session.saved)
                    assertEquals(deadline, session.trafficDeadline)
                    assertEquals(0.5f, session.trafficBlend(deadline - 6_250.microseconds))
                    session.playing = false
                    session.save()
                    deadline + 60.seconds
                }
            }
        }
        session.waitForInput()
        assertTrue(wakes == 4 && session.saved && session.trafficDeadline == null)
        town.game.advance(3u)
        assertContentEquals(town.game.save(), store.resume()!!.game.save())

        // Pausing keeps the chosen speed. Check real ticks as well as the button.
        assertTrue(!session.playing)
        session.play(Playback.Speed.FAST)
        assertTrue(session.playing)
        session.play(Playback.Speed.FASTEST)
        assertEquals(Playback.Speed.FASTEST, session.speed)
        session.play { deadline ->
            if (session.status?.tick != 102uL) {
                assertEquals(103uL, session.status?.tick)
                assertTrue(session.playing)
                session.street()
            }
            deadline
        }
        // A tool stops the clock and starts it again when it closes.
        assertTrue(session.drawing && !session.playing && session.trafficDeadline == null)
        session.stopDrawing()
        assertTrue(session.playing && session.speed == Playback.Speed.FASTEST)
        session.street()
        session.playing = false // Leaving the app during an edit cancels the resume.
        session.stopDrawing()
        assertFalse(session.playing)
        session.street()
        session.stopDrawing()
        assertFalse(session.playing)

        // Resume at the selected speed without counting the time away.
        session.playing = true
        assertEquals(Playback.Speed.FASTEST, session.speed)
        session.play { deadline ->
            if (session.status?.tick == 103uL) {
                deadline + 12_500.microseconds
            } else {
                assertEquals(105uL, session.status?.tick)
                session.street()
                deadline
            }
        }
        session.play(Playback.Speed.FAST)
        assertTrue(!session.playing && session.drawing)
        session.waitForInput()
        assertNull(session.error)
    }
}
