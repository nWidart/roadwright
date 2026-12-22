package com.playroadwright.game

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.progression.DailyNotice
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.averages
import com.playroadwright.game.progression.words
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.DayLink
import uniffi.roadwright_native.DayNote
import uniffi.roadwright_native.JunctionDelay
import uniffi.roadwright_native.NextStep

// Ports ios/DailyCheck.swift. Android has no play menu yet, so the cases
// that open it are left out.
class DailyCheck {
    @Test
    fun checkDaily() = checking {
        val store = store("daily")
        val town = store.add(river)
        town.game.advance(1798u)
        store.save(town)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        session.waitForInput()
        assertNull(progress.daily)
        session.play(Playback.Speed.FASTEST)
        session.play { deadline ->
            if (session.status!!.tick > 1804u) session.playing = false
            deadline + 100.milliseconds
        }
        val notice = progress.daily!!
        assertEquals(15.seconds, notice.remaining)
        // Deliveries and buses are part of the result, as on the web.
        assertEquals("Day 1 is done", notice.report.title)
        assertEquals("0 of 12 workers got in on time.", notice.report.attendance)
        assertEquals("Operating result +$101. Includes deliveries +$12.", notice.report.paid)
        assertNotNull(progress.visibleDay)
        assertFalse(progress.commutes.needsSample(57u, 59u))
        assertTrue(progress.commutes.needsSample(59u, 63u))
        progress.daily = null
        val slower = CommuteSample(count = 3u, before = 31f, after = 42f, faster = 1u)
        progress.commutes = progress.commutes.receive(CommuteSample(count = 2u, before = 31f, after = 42f, faster = 1u), 1u)
        assertNull(progress.visibleCommutes)
        progress.daily = notice
        progress.commutes = progress.commutes.receive(slower, 1u)
        assertNull(progress.visibleCommutes)
        progress.reached(town.game.nextLevelUp())
        assertNull(progress.visibleDay)
        assertNull(progress.visibleCommutes)
        // The day waits under the window of the level.
        progress.closeLevelUp()
        assertEquals(notice, progress.visibleDay)
        progress.daily = null
        assertEquals(slower, progress.visibleCommutes)
        assertTrue(slower.averages.startsWith("Average 31") && slower.averages.contains("before · 42"))
        progress.commutes = progress.commutes.close()
        assertFalse(progress.commutes.needsSample(59u, 63u))
        assertTrue(progress.commutes.needsSample(63u, 63u))
        progress.commutes = progress.commutes.receive(slower, 1u)
        assertNull(progress.visibleCommutes)
        // Without matches too: the people it matched may be gone.
        progress.commutes = progress.commutes.receive(null, 1u)
        progress.commutes = progress.commutes.receive(slower, 1u)
        assertNull(progress.visibleCommutes)
        progress.commutes = progress.commutes.receive(null, 2u)
        val quicker = CommuteSample(count = 4u, before = 42f, after = 31f, faster = 3u)
        progress.commutes = progress.commutes.receive(quicker, 2u)
        assertEquals(quicker, progress.visibleCommutes)
        // The banner hides under a map layer.
        progress.layers.showLayer(MapLayer.FLOW)
        session.waitForInput()
        assertNull(progress.visibleCommutes)
        progress.layers.showLayer(null)
        session.waitForInput()
        assertEquals(quicker, progress.visibleCommutes)
        progress.daily = notice
        assertEquals(notice.id, progress.visibleDay?.id)
        // TalkBack reads a report once, even when its banner comes back
        // after a sheet or a tool.
        assertFalse(notice.announced)
        progress.announced(notice)
        assertTrue(progress.daily!!.announced)
        progress.passDay(3.seconds, notice.id)
        assertEquals(12.seconds, progress.daily?.remaining)
        assertTrue(progress.daily!!.announced)
        progress.passDay(12.seconds, UUID.randomUUID())
        assertEquals(12.seconds, progress.daily?.remaining)
        progress.passDay(12.seconds, notice.id)
        assertNull(progress.daily)
        session.play(Playback.Speed.FASTEST)
        session.play { deadline ->
            if (session.status!!.tick > 1810u) session.playing = false
            deadline + 100.milliseconds
        }
        assertNull(progress.daily)
        session.load(Source.Resume)
        session.waitForInput()
        assertNull(progress.visibleCommutes)
        val opened = progress.townProgress()!!
        assertTrue(opened.lastDay?.day == 1u && progress.daily == null)
        val oldMap = session.map!!
        progress.daily = notice
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Another town"))
        session.waitForInput()
        assertTrue(progress.daily == null && session.camera == null)
        val delay = JunctionDelay(x = 20f, y = 30f, level = 0f, lost = 90f)
        assertEquals("2 cars held up", delay.words)
        assertFalse(progress.guide(NextStep.Locate(delay.x, delay.y), oldMap))
        assertNull(session.camera)
        val map = session.map!!
        assertTrue(progress.guide(NextStep.Locate(delay.x, delay.y), map))
        assertTrue(!session.playing && session.camera == Camera(20.0, 30.0, 1.5))
        val report = notice.report.copy(
            note = DayNote("Worst junction: 2 cars held up", DayLink.Junction(delay.x, delay.y)))
        val card = DailyNotice(report, map.snapshot.revision)
        progress.daily = card
        session.camera = null
        progress.locateWorst(card)
        assertTrue(session.camera?.x == 20.0 && progress.daily == null)
        // The button and the banners hide while a tool is open.
        progress.commutes = CommuteFeedback.Showing(quicker)
        assertEquals(quicker, progress.visibleCommutes)
        progress.reached(town.game.nextLevelUp())
        assertNotNull(progress.visibleLevelUp)
        progress.closeLevelUp()
        progress.daily = card
        assertTrue(progress.visibleLevel != null && progress.visibleDay != null)
        session.street()
        assertTrue(progress.visibleLevel == null && progress.visibleDay == null)
        progress.daily = null
        assertNull(progress.visibleCommutes)
        progress.reached(town.game.nextLevelUp())
        assertNull(progress.visibleLevelUp)
        progress.closeLevelUp()
        progress.daily = card
        session.touch(Stroke(Point(400.0, 500.0), 1.0), ended = true)
        session.touch(Stroke(Point(560.0, 500.0), 1.0), ended = true)
        session.waitForInput()
        assertTrue(session.canUndo)
        assertNotSame(map, session.map)
        session.stopDrawing()
        session.camera = null
        progress.locateWorst(card)
        assertNull(session.camera)
        assertFalse(progress.guide(NextStep.Locate(40f, 50f), map))
        assertTrue(session.camera == null && session.canUndo)
        assertNull(session.error)
    }
}
