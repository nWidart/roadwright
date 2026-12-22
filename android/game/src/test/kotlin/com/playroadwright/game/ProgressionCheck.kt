package com.playroadwright.game

import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.buildingMode
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.land.roomForSecondTown
import com.playroadwright.game.land.townPinCount
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.progression.MissionGoal
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.mapHint
import com.playroadwright.game.progression.step
import com.playroadwright.game.progression.trafficBlocked
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownStore
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CompletableDeferred
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.JunctionDelay
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.QueueAdvice
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.StreetShape

// Ports ios/ProgressionCheck.swift. Android has no map layers yet, so the
// cases that open them are left out. Where a goal leads to one, the check
// makes sure Android does not take the step yet. The play menu belongs to
// the app here, not to the session, so the cases that open it are left
// out too.
class ProgressionCheck {
    @Test
    fun checkProgression() = checking {
        val store = store("progression")
        val town = store.add(river)
        val game = town.game
        val opening = game.progression()
        assertTrue(opening.level == 1u && opening.scenario == "river")
        assertTrue(opening.lastDay == null && opening.happiness == null)
        assertEquals("Bridge the river", opening.mapHint)
        val mission = opening.mission!!
        assertTrue(mission.challenge?.tally == "0/6" && mission.flow == null)
        assertTrue(mission.waiting.any { it.reason == "No route" && it.count == mission.total })
        assertTrue(mission.penalties.isNotEmpty() && mission.satisfaction != null)
        assertTrue("Avenue" in mission.next.unlocks && mission.next.money > 0)

        checkGoalNavigation(store)
        assertTrue(game.buildBridge())
        assertEquals("Route open · 0/6 arrived", game.progression().mapHint)
        game.advance(60u)
        assertTrue(game.progression().mapHint?.startsWith("Leaves ") == true)
        game.advance(40u)
        assertEquals("Worker en route · 0/6 arrived", game.progression().mapHint)
        assertNotNull(game.progression().step(MissionGoal.Challenge))
        game.advance(740u)
        assertEquals("1/6", game.progression().mission?.challenge?.tally)
        game.advance(961u)
        store.save(town)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        session.waitForInput()
        val reading = progress.townProgress()!!
        assertTrue(reading.budget == session.status?.budget && reading.people == session.status?.people)
        assertTrue(reading.happiness != null && reading.mission?.flow != null)
        assertEquals("3/6", reading.mission?.challenge?.tally)
        assertEquals(1u, progress.visibleLevel)
        assertEquals("Worker en route · 3/6 arrived", reading.mapHint)
        val finished = reading.copy(
            mission = reading.mission!!.copy(
                challenge = reading.mission!!.challenge!!.copy(done = true), completed = 8u),
            objective = reading.objective!!.copy(hint = "Trip underway"))
        assertEquals("Trip underway · 8/9 buildings", finished.mapHint)
        val day = reading.lastDay!!
        assertTrue(day.day == 1u && day.onTime == 3u && day.workers == 3u)
        assertTrue(day.earned == 101u && day.upkeep == 5u)
        assertNull(progress.reward)

        // Cross the level boundary in normal playback without waiting for wall time.
        session.playing = true
        session.play { deadline ->
            if (session.status!!.level > 1u || session.status!!.tick > 6000u) session.playing = false
            deadline + 250.milliseconds
        }
        val upgraded = progress.townProgress()!!
        assertTrue(upgraded.level == 2u && progress.reward == mission.next)
        assertTrue(progress.visibleReward == mission.next && progress.daily == null)
        assertEquals(mission.next.buildings, session.deck.choices.mapNotNull { it.remaining }.sum())
        assertEquals(mission.next.buildings, upgraded.mission?.unplaced)
        assertEquals(listOf("Country road", "Expressway"), upgraded.mission?.next?.unlocks)
        assertNull(upgraded.mission?.flow)
        // The shifts of yesterday count at once, as on the web.
        val shifts = upgraded.mission!!.challenge!!
        assertTrue(shifts.done)
        assertEquals("3/3 yesterday", shifts.tally)
        assertNull(progress.visibleLevel)
        progress.reward = null
        assertEquals(2u, progress.visibleLevel)
        assertTrue(upgraded.mapHint?.endsWith("0/${mission.next.buildings} placed") == true)
        val later = upgraded.copy(level = 3u)
        assertEquals(upgraded.mapHint, later.mapHint)
        assertNull(later.copy(mission = null).mapHint)
        val step = upgraded.objective!!.action
        assertTrue(step is NextStep.Place, "Expected a new building")
        session.play(Playback.Speed.FAST)
        assertEquals(step, upgraded.step(MissionGoal.Placement))
        val selected = progress.guide(MissionGoal.Placement, upgraded.level, session.map!!)
        assertTrue(selected)
        assertTrue(session.buildingMode == BuildingTool.Mode.Place((step as NextStep.Place).model) && progress.visibleLevel == null)
        session.stopDrawing()
        assertTrue(session.playing)
        progress.setFreeBuild(true)
        session.waitForInput()
        assertTrue(session.status?.freeBuild == true && session.playing)
        progress.setFreeBuild(false)
        session.waitForInput()
        assertTrue(session.status?.freeBuild == false && session.playing)
        // The level award must reach the map even when no buildings changed.
        val survey = session.map!!
        assertTrue(survey.snapshot.tiles[5] == 1f && survey.snapshot.unlockable.size == 16)
        val budget = session.status!!.budget
        progress.unlockTile(-1, 1, survey)
        progress.unlockTile(0, 1, survey)
        session.waitForInput()
        assertTrue(session.saved && session.error == null && session.status!!.budget == budget)
        assertTrue(session.map!!.snapshot.tiles[5] == 0f && session.map!!.snapshot.unlocked == listOf(0, 0, -1, 1))
        val expanded = store.resume()!!
        assertEquals(listOf(0, 0, -1, 1), expanded.game.map().unlocked)
        // A load drops the reward, the day report and the commutes of the
        // town before.
        progress.reward = mission.next
        progress.commutes = CommuteFeedback.Showing(CommuteSample(count = 3u, before = 30f, after = 20f, faster = 2u))
        session.load(Source.Resume)
        session.waitForInput()
        assertTrue(session.status?.level == 2u && progress.reward == null && progress.daily == null)
        assertEquals(CommuteFeedback.Waiting, progress.commutes)
        assertEquals(2u, progress.visibleLevel)
        // A second town is suggested on the map tiles once this one has grown.
        val pins = session.map!!.townPinCount
        assertTrue(session.status!!.roomForSecondTown(pins))
        assertFalse(session.status!!.copy(level = 1u).roomForSecondTown(pins))
        assertFalse(session.status!!.roomForSecondTown(2))
        assertEquals(listOf(0, 0, -1, 1), session.map!!.snapshot.unlocked)
        checkCommuterGoal(store)
    }

    private suspend fun Checking.checkCommuterGoal(store: TownStore) {
        val town = Town.create(StartMap.Classic(ClassicMap.HAMLET), "Two blocks")
        val game = town.game
        for ((x, y) in listOf(210f to 500f, 560f to 500f, 380f to 640f)) {
            val street = game.previewStreet(380f, 500f, x, y, 6f, StreetShape.Straight)!!
            assertTrue(game.buildStreet(street.id))
        }
        assertTrue(game.buildingSite(290f, 520f, 0u, null, true).allowed)
        assertEquals(NextStep.Place(3u), game.progression().step(MissionGoal.Placement))
        assertTrue(game.buildingSite(515f, 520f, 3u, null, true).allowed)
        for (i in 0 until 180) {
            game.advance(10u)
            if (game.progression().step(MissionGoal.Challenge) != null) break
        }
        val session = session(store)
        val inspection = Inspection(session)
        val progress = Progress(session, inspection)
        session.load(Source.Import(town.export()))
        session.waitForInput()
        val map = session.map!!
        val waiting = progress.townProgress()!!.mission!!.waiting
        val people = waiting.first { MissionGoal.Waiting(it.reason).showPeople }
        // A goal about the people at a building opens its card on its people.
        val building = people.action as NextStep.Inspect
        assertTrue(progress.guide(MissionGoal.Waiting(people.reason), 1u, map))
        assertTrue(inspection.inspector.request != null && inspection.inspector.expanded && inspection.inspector.people)
        val zoom = session.camera!!.zoom
        assertEquals(Camera(building.x.toDouble(), building.y + 150 / zoom, zoom), session.camera)
        assertNull(progress.visibleLevel)
        // The commuter goal opens the commuter's card and shows them,
        // clear of the card.
        val resident = progress.townProgress()!!.step(MissionGoal.Challenge) as NextStep.Resident
        session.camera = null
        assertTrue(progress.guide(MissionGoal.Challenge, 1u, map, compactHeight = true))
        session.waitForInput()
        val detail = inspection.inspector.detail!!
        val point = detail.position(session.status!!, 1f)!!
        assertEquals(Camera(point.x + 160 / 1.5, point.y, 1.5), session.camera)
        assertTrue(resident.id.isNotEmpty() && !inspection.inspector.following)
        inspection.dismiss()

        // The buildings left to place follow an edit, and Undo.
        val left = session.deck.choices.sumOf { it.remaining?.toInt() ?: 0 }
        val model = session.deck.choices.first { (it.remaining ?: 0u) > 0u }.model
        val site = (300..700 step 20).flatMap { x -> listOf(460, 540, 600).map { x.toFloat() to it.toFloat() } }
            .first { (x, y) -> session.ask { it.buildingSite(x, y, model, null, false).allowed } == true }
        session.enqueue { session.commit { it.buildingSite(site.first, site.second, model, null, true).allowed } }
        session.waitForInput()
        assertEquals(left - 1, session.deck.choices.sumOf { it.remaining?.toInt() ?: 0 })
        session.undo()
        session.waitForInput()
        assertEquals(left, session.deck.choices.sumOf { it.remaining?.toInt() ?: 0 })
        game.advance(3600u)
        val after = game.progression()
        assertTrue(after.mission?.challenge?.done == true && after.step(MissionGoal.Challenge) == null)
    }

    private suspend fun Checking.checkGoalNavigation(store: TownStore) {
        val session = session(store)
        val inspection = Inspection(session)
        val progress = Progress(session, inspection)
        session.load(Source.Resume)
        session.waitForInput()
        val map = session.map!!
        val town = progress.townProgress()!!
        val mission = town.mission!!
        assertTrue(town.step(MissionGoal.Placement) == null && town.step(MissionGoal.Challenge) == null)
        assertEquals(town.step(MissionGoal.Waiting("No route")), town.step(MissionGoal.Trips))
        assertEquals(mission.penalties.firstOrNull()?.action, town.step(MissionGoal.Satisfaction))
        assertNotNull(town.step(MissionGoal.Penalty(mission.penalties[0].reason)))

        session.play(Playback.Speed.FAST)
        // A building with no route opens its card.
        assertTrue(progress.guide(MissionGoal.Waiting("No route"), town.level, map))
        assertTrue(inspection.inspector.request != null && inspection.inspector.expanded)
        assertFalse(inspection.inspector.people)
        val gone = progress.guide(MissionGoal.Waiting("Trip underway"), town.level, map)
        val stale = progress.guide(MissionGoal.Trips, town.level + 1u, map)
        assertTrue(!gone && !stale && session.tool == null && session.playing)
        inspection.dismiss()
        // The clock goal runs the clock.
        session.playing = false
        assertTrue(progress.guide(NextStep.Run, map))
        assertTrue(session.playing)

        // A step never runs on the map of a town that has since closed.
        session.load(Source.Resume)
        session.waitForInput()
        assertFalse(progress.guide(NextStep.Road, map))
        assertTrue(progress.guide(NextStep.Road, session.map!!))
        assertTrue(session.tool is StreetTool)
        session.stopDrawing()

        town.delays = listOf(JunctionDelay(x = 4f, y = 7f, level = 0f, lost = 160f))
        assertTrue(!town.trafficBlocked && town.step(MissionGoal.Flow) == null)
        town.mission!!.flow = mission.targetFlow - 0.01f
        assertTrue(town.trafficBlocked && town.step(MissionGoal.Flow) == NextStep.Locate(4f, 7f))
        town.mission!!.flow = mission.targetFlow
        town.mission!!.satisfaction = mission.targetSatisfaction
        assertTrue(town.step(MissionGoal.Flow) == null && town.step(MissionGoal.Satisfaction) == null)
        assertNotNull(town.step(MissionGoal.Penalty(mission.penalties[0].reason)))
        assertFalse(town.trafficBlocked)
        val delayGoal = town.copy(
            level = 4u, mission = town.mission!!.copy(challenge = town.mission!!.challenge!!.copy(done = false)))
        assertTrue(delayGoal.trafficBlocked)
        delayGoal.mission!!.challenge!!.done = true
        assertFalse(delayGoal.trafficBlocked)
        town.delays = emptyList()
        town.mission!!.flow = 0f
        assertNull(town.step(MissionGoal.Flow))

        assertTrue(progress.showCongestion(session.map!!))
        session.waitForInput()
        assertTrue(progress.layers.overlay?.layer == MapLayer.CONGESTION && progress.visibleLevel == town.level)
        assertFalse(progress.showCongestion(map))
        assertTrue(progress.guide(NextStep.Logistics, session.map!!))
        session.waitForInput()
        assertTrue(progress.layers.overlay?.layer == MapLayer.LOGISTICS && progress.visibleLevel == town.level)
        // The Access step opens the trip access layer, and the level guide
        // offers it a button.
        assertTrue(Progress.guides(NextStep.Access))
        assertTrue(progress.guide(NextStep.Access, session.map!!))
        session.waitForInput()
        assertEquals(MapLayer.ACCESS, progress.layers.overlay?.layer)
        // The queue's Lane delay shows the traffic flow, on the map the
        // overview read.
        val queue = QueueAdvice("08:00", 0u, 4f, 7f, "", "")
        assertFalse(progress.showLaneDelay(queue, map))
        assertTrue(progress.showLaneDelay(queue, session.map!!))
        session.waitForInput()
        assertEquals(MapLayer.FLOW, progress.layers.overlay?.layer)
        assertContentEquals(listOf(0, 0), session.map!!.snapshot.unlocked)
        session.playing = false
        session.waitForInput()
    }

    // A read for a sheet or for display that fails leaves the town as it
    // was: it plays on, with no error and no sound. A sheet hears of it.
    @Test
    fun checkFailedReads() = checking {
        val store = store("failed-reads")
        store.add(river)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        session.waitForInput()
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        session.playing = true
        assertFailsWith<IllegalStateException> { progress.read { error("Damaged report") } }
        assertTrue(session.playing && session.error == null && cues.isEmpty())
        progress.later { error("Damaged sample") }
        session.waitForInput()
        assertTrue(session.playing && session.error == null && cues.isEmpty())
        session.playing = false
        session.waitForInput()
    }

    // A reward that Rust has handed over shows, even when a later read of
    // the same step fails.
    @Test
    fun checkRewardAfterFailedRead() = checking {
        val store = store("reward-failed-read")
        val town = store.add(river)
        val game = town.game
        assertTrue(game.buildBridge())
        game.advance(1801u)
        val next = game.progression().mission!!.next
        store.save(town)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        session.waitForInput()
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        session.deck.read = { error("Buildings unreadable") }
        session.playing = true
        session.play { deadline ->
            if (session.status!!.tick > 6000u) session.playing = false
            deadline + 250.milliseconds
        }
        session.waitForInput()
        // The step still showed, as the session promises.
        assertEquals(2u, session.status?.level)
        assertTrue(progress.reward == next && Cue.UNLOCK in cues)
    }

    // Not in the Swift checks: a step that was under way when a load began
    // still brings its reward when the load fails, since the town it
    // belongs to stays open.
    @Test
    fun `a failed load keeps the reward of the step under way`() = checking {
        val store = store("reward-failed-load")
        val town = store.add(river)
        assertTrue(town.game.buildBridge())
        town.game.advance(1801u)
        val next = town.game.progression().mission!!.next
        store.save(town)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        session.waitForInput()
        // Hold the step in the queue until the load has begun.
        val stepping = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        session.watch(object : Session.Watcher {
            override suspend fun stepping(from: Status, to: Status) {
                stepping.complete(Unit)
                release.await()
            }
        })
        session.step(4300)
        stepping.await()
        session.load(Source.Open(UUID.randomUUID()))
        release.complete(Unit)
        session.waitForInput()
        assertNotNull(session.error)
        assertEquals(2u, session.status?.level)
        assertEquals(next, progress.reward)
    }
}
