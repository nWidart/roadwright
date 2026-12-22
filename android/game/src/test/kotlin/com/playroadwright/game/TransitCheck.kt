package com.playroadwright.game

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.transit.BusColumn
import com.playroadwright.game.transit.BusDraft
import com.playroadwright.game.transit.BusLine
import com.playroadwright.game.transit.BusOrder
import com.playroadwright.game.transit.BusStop
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit
import com.playroadwright.game.transit.buses
import java.io.File
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.yield
import kotlinx.serialization.json.Json
import uniffi.roadwright_native.BusEdit
import uniffi.roadwright_native.Status

// Ports ios/TransitCheck.swift. A Swift draft changes in place; a Kotlin
// one answers a new draft, so `add`, `remove`, `undo`, `redo` and
// `matchDemand` are `added`, `removed`, `undone`, `redone` and `matched`.
// The bus tool holds what the Swift session keeps in `transit`.
class TransitCheck {
    // The web game's River crossing with one line, River shuttle, that
    // scripts/android.sh writes beside the town.
    private val shuttle: File get() = File(System.getProperty("roadwright.town") + ".shuttle")

    @Test
    fun checkTransit() {
        check(shuttle.exists()) { "Run scripts/android.sh first. It writes $shuttle." }
        val town = Town.open(UUID.randomUUID(), shuttle.readBytes())
        val game = town.game
        val buses = Transit()
        buses.refresh(game)
        val line = buses.lines[0]
        assertTrue(line.name == "River shuttle" && line.colour == 3)
        assertTrue(buses.paths.isEmpty() && buses.stops.size == 2)
        buses.route(line.id, game)
        assertEquals(2, buses.paths[line.id]?.size)
        var draft = BusDraft(line)
        val original = draft.stops
        draft = draft.copy(insertAt = 1).added(Point(130.0, 410.0))
        assertTrue(draft.stops[1].y == 410.0 && draft.stops.last() == original.last())
        draft = draft.undone()
        assertTrue(draft.stops == original && draft.canRedo)
        draft = draft.redone()
        assertTrue(draft.stops[1].y == 410.0 && !draft.canRedo)
        draft = draft.undone().removed(0)
        assertFalse(draft.canRedo)
        draft = draft.undone().redone()
        assertEquals(original.drop(1), draft.stops)
        draft = draft.undone().added(Point(130.0, 500.0))
        assertFalse(draft.canRedo)
        draft = draft.copy(periods = listOf(listOf(0, 0), listOf(6, 2), listOf(19, 1)))
        assertTrue(draft.peak == 2)
        val plan = draft.plan(game)
        assertTrue(plan.problem == null && plan.paths.size == 4)
        val projections = listOf(0.0, plan.times.last()).map { draft.departures(plan, it) }
        output(".trips").writeText(Json.encodeToString(projections))
        var rush = draft.copy(periods = listOf(listOf(6, 2), listOf(12, 2), listOf(19, 2)))
        val demand = MutableList(24) { 0 }
        demand[2] = 8
        rush = rush.matched(demand, seconds = 100.0)
        assertEquals(listOf(listOf(6, 1), listOf(12, 1), listOf(19, 2)), rush.periods)
        assertTrue(game.saveBusLine(draft.proposal, draft.name!!, draft.colour.toUByte()).problem.isEmpty())
        buses.refresh(game)
        assertEquals(draft.periods, buses.lines[0].periods)
        assertEquals(3, buses.stops.size)
        buses.details(Transit.Page.Stop(buses.stops[0].id), game)
        buses.details(Transit.Page.Line(line.id), game)
        assertTrue(buses.report == null && buses.about != null)
        buses.details(Transit.Page.Performance(line.id), game)
        assertEquals(6, buses.report?.days?.last()?.figures?.size)
        output(".shuttle").writeBytes(town.export())
    }

    @Test
    fun checkBusSession() = checking {
        val store = store("Bus")
        val slot = store.add(river)
        val session = session(store)
        session.load(Source.Open(slot.id))
        session.settle()
        session.play(Playback.Speed.FAST)
        session.buses()
        session.settle()
        // Opening again keeps the same tool, as iOS keeps its bar.
        val bus = session.tool as BusTool
        assertTrue(bus.transit.page == Transit.Page.Manager && session.playing)
        bus.placeStop()
        assertFalse(session.playing)
        session.buses()
        session.settle()
        assertTrue(session.playing)
        session.playing = false
        bus.startLine()
        session.settle()
        session.buses()
        session.settle()
        assertTrue(!session.playing && bus.transit.page == Transit.Page.Manager)
        session.play(Playback.Speed.FAST)
        val cash = session.status!!.budget
        bus.startLine()
        session.settle()
        assertFalse(session.playing)
        suspend fun tap(y: Double) {
            session.touch(Stroke(Point(130.0, y), 1.0), ended = true)
            session.settle()
        }
        tap(360.0)
        tap(370.0)
        assertTrue(bus.transit.problem != null && bus.transit.draft?.stops?.size == 1)
        tap(460.0)
        assertTrue(bus.transit.plan?.paths?.size == 2 && bus.transit.stops.isEmpty())
        bus.schedule(bus.transit.draft!!.copy(fleet = 6))
        session.buses(Transit.Request.Save)
        session.settle()
        assertTrue(bus.transit.problem != null && session.status?.budget == cash)
        assertTrue(bus.transit.stops.isEmpty() && bus.transit.draft != null)
        bus.schedule(bus.transit.draft!!.copy(fleet = 1))
        session.buses(Transit.Request.Save)
        session.settle()
        assertTrue(session.status!!.budget == cash - 800 && session.saved)
        assertTrue(bus.transit.lines.size == 1 && bus.transit.draft == null)
        // A refused edit leaves the town as it was, and says why.
        val town = session.ask { it.save() }!!
        session.buses(Transit.Request.Change(BusEdit.RemoveStop(bus.transit.stops[0].id)))
        session.settle()
        assertEquals("Remove this stop from its lines first.", bus.transit.problem)
        assertContentEquals(town, session.ask { it.save() })
        val reopened = store.open(slot.id)
        val saved = Transit()
        saved.refresh(reopened.game)
        assertTrue(saved.stops.size == 2 && saved.lines.size == 1)
        session.buses(Transit.Request.Tap(Stroke(Point(130.0, 360.0), 1.0)))
        session.settle()
        assertEquals(1u, bus.transit.board?.arrivals?.firstOrNull()?.line)
        assertTrue(session.playing && session.speed == Playback.Speed.FAST)
        session.buses(Transit.Request.Inspect(Transit.Page.Line(1u)))
        session.settle()
        assertTrue(session.playing && bus.transit.page == Transit.Page.Line(1u))
        // The same page opens from the line on the map, a finger beside it.
        session.buses()
        session.settle()
        session.tap(Stroke(Point(138.0, 410.0), 1.0))
        session.settle()
        assertTrue(bus.transit.page == Transit.Page.Line(1u) && bus.transit.focus == 1u)
        bus.closePage()
        session.tap(Stroke(Point(700.0, 410.0), 1.0))
        session.settle()
        assertTrue(bus.transit.page == null && bus.transit.focus == null)
        // The statistics lead to the days of a line, also from another tool.
        session.stopDrawing()
        session.buses(Transit.Request.Performance)
        session.settle()
        val again = session.tool as BusTool
        assertTrue(again.transit.page == Transit.Page.Performance(1u) && again.transit.report != null)
        session.buses(Transit.Request.Inspect(Transit.Page.Stop(again.transit.stops[0].id)))
        session.settle()
        session.play { deadline ->
            if (session.status!!.tick >= 10uL) session.playing = false
            deadline
        }
        session.settle()
        // The Swift check shows the usage layer here and finds line 1 on it.
        session.play(Playback.Speed.FAST)
        val afterDispatch = session.status!!.budget
        session.buses(Transit.Request.Change(BusEdit.Pause(1u, true)))
        session.settle()
        assertTrue(session.playing && again.transit.budget?.available == 1)
        session.buses(Transit.Request.Change(BusEdit.Pause(1u, false)))
        session.settle()
        assertEquals(afterDispatch, session.status!!.budget)
        session.stopDrawing()
        assertTrue(session.tool == null && session.playing)
    }

    // Not in the Swift check: the live page, Back and Undo, which iOS
    // leaves to its bar and its play loop.
    @Test
    fun `the bus tool follows the town and takes Back and Undo`() = checking {
        val session = session(store("Bus tool"))
        session.load(Source.Import(river))
        session.settle()
        session.buses()
        session.settle()
        val bus = session.tool as BusTool
        // Steps that change nothing on the page leave the tool as it was.
        val shown = bus.transit
        session.step(30)
        session.settle()
        assertSame(shown, bus.transit)
        bus.startLine()
        session.settle()
        // A tap waits for the one before it, as on iOS.
        for (y in listOf(360.0, 460.0)) {
            session.touch(Stroke(Point(130.0, y), 1.0), ended = true)
            session.settle()
        }
        assertEquals(2, bus.transit.draft?.stops?.size)
        // Back asks first, and keeps the draft.
        assertTrue(session.back())
        assertTrue(bus.discarding && bus.transit.draft != null && session.tool === bus)
        session.buses(Transit.Request.Save)
        session.settle()
        assertNull(bus.transit.draft)
        assertFalse(bus.discarding)

        // While a stop's page shows, its arrivals keep up with the town.
        session.buses(Transit.Request.Inspect(Transit.Page.Stop(bus.transit.stops[0].id)))
        session.settle()
        val before = bus.transit.lines
        session.step(30)
        session.settle()
        assertNotNull(bus.transit.page)
        assertTrue(bus.transit.lines !== before)

        // A page the player closed while Rust answered keeps what it had.
        // The watcher hears the steps just before the tool asks Rust.
        val asking = CompletableDeferred<Unit>()
        session.watch(object : Session.Watcher {
            override suspend fun stepping(from: Status, to: Status) {
                asking.complete(Unit)
            }
        })
        val kept = bus.transit.lines
        session.step(30)
        asking.await()
        bus.closePage()
        session.settle()
        assertSame(kept, bus.transit.lines)

        // Schedule opens a draft of the line on its service page.
        // In the app the preview starts at once, so the page changes while
        // Rust plans the route. The preview keeps the page.
        val line = bus.transit.lines[0]
        bus.startLine(line)
        yield()
        assertTrue(bus.busy && bus.transit.page == null)
        bus.review()
        session.settle()
        assertEquals(Transit.Page.Service, bus.transit.page)
        assertEquals(line.stops, bus.transit.draft?.stops)
        assertNotNull(bus.transit.plan)
        session.buses()
        session.settle()

        // Placing stops ends with Back. Back then closes the tool.
        bus.placeStop()
        assertTrue(session.drawing && bus.canGoBack)
        assertTrue(session.back())
        session.settle()
        assertTrue(!bus.transit.placing && bus.transit.page == Transit.Page.Manager)
        assertTrue(session.back())
        assertNull(session.tool)
    }

    // A new line starts with a name, a colour and buses of its own. The words
    // beside it follow each change.
    @Test
    fun `a draft has a name and words, and saves only what changed`() = checking {
        val session = session(store("Bus draft"))
        session.load(Source.Import(river))
        session.settle()
        session.buses()
        session.settle()
        val bus = session.tool as BusTool
        bus.startLine()
        session.settle()
        assertEquals("Line 1", bus.transit.draft?.name)
        assertEquals(2, bus.transit.draft?.fleet)
        assertNotNull(bus.transit.notes)
        for (y in listOf(360.0, 460.0)) {
            session.touch(Stroke(Point(130.0, y), 1.0), ended = true)
            session.settle()
        }
        assertEquals(2, bus.transit.notes?.stops?.size)
        assertEquals("Peak 2 buses · \$120/day", bus.transit.notes?.peak)
        bus.schedule(bus.transit.draft!!.running(0, 3))
        bus.schedule(bus.transit.draft!!.copy(name = "Harbour", colour = 5))
        session.settle()
        assertEquals("Peak 3 buses · \$180/day", bus.transit.notes?.peak)
        assertEquals(listOf("All day"), bus.transit.schedule?.periods?.map { it.label })
        session.buses(Transit.Request.Save)
        session.settle()
        val line = bus.transit.lines.single()
        assertEquals(Triple("Harbour", 5, 3), Triple(line.name, line.colour, line.buses.size))
        assertTrue(bus.transit.draft == null && bus.transit.notes == null && bus.transit.page == null)
        assertEquals(1u, bus.transit.focus)

        // A new name alone keeps the buses where they are.
        session.step(50)
        session.settle()
        session.buses(Transit.Request.Inspect(Transit.Page.Line(1u)))
        session.settle()
        val places = bus.transit.lines[0].buses.map { it.pos }
        bus.startLine(bus.transit.lines[0])
        session.settle()
        bus.schedule(bus.transit.draft!!.copy(name = "Harbour loop"))
        session.buses(Transit.Request.Save)
        session.settle()
        assertEquals("Harbour loop", bus.transit.lines[0].name)
        assertEquals(places, bus.transit.lines[0].buses.map { it.pos })

        // A copy has the stops and the buses, and the next free colour.
        bus.copyLine(bus.transit.lines[0])
        session.settle()
        val copy = bus.transit.draft!!
        assertEquals(Triple(0u, "Copy of Harbour loop", 0), Triple(copy.id, copy.name, copy.colour))
        assertEquals(bus.transit.lines[0].stops to 3, copy.stops to copy.fleet)

        session.enqueue {
            session.change {
                it.setFreeBuild(true)
                true
            }
        }
        session.buses(Transit.Request.Save)
        session.settle()
        assertEquals(2, bus.transit.lines.size)

        // The view of the lines stays when the manager opens again.
        bus.showAlone(true)
        bus.sort(BusColumn.WAITING)
        session.buses()
        session.settle()
        assertTrue(bus.transit.solo && bus.transit.order == BusOrder(BusColumn.WAITING, up = false))
        assertEquals("0 waiting", bus.transit.stations.first().status)
        val frame = bus.transit.frame(1u)!!
        assertTrue(frame.minY <= 360.0 && frame.maxY >= 460.0)
        // It ends when one line is left, which has no switch for it.
        session.buses(Transit.Request.Change(BusEdit.RemoveLine(2u)))
        session.settle()
        assertTrue(!bus.transit.solo && bus.transit.lines.size == 1)
    }

    // What the player types or presses while Rust answers a request stays.
    @Test
    fun `a request keeps what the player changed while it ran`() = checking {
        val session = session(store("Bus typing"))
        session.load(Source.Import(river))
        session.settle()
        session.buses()
        session.settle()
        val bus = session.tool as BusTool
        suspend fun during(request: () -> Unit, change: () -> Unit) {
            request()
            yield()
            assertTrue(bus.busy)
            change()
            session.settle()
        }
        fun tap(y: Double): () -> Unit = { session.touch(Stroke(Point(130.0, y), 1.0), ended = true) }
        fun type(change: (BusDraft) -> BusDraft): () -> Unit = { bus.schedule(change(bus.transit.draft!!)) }

        during(bus::startLine, type { it.copy(name = "Harbour") })
        // The line still gets the buses that Rust gives a new one.
        assertEquals("Harbour" to 2, bus.transit.draft!!.let { it.name to it.fleet })
        during(tap(360.0), type { it.copy(colour = 5, interval = 20u) })
        during(tap(460.0), type { it.running(0, 3) })
        val draft = bus.transit.draft!!
        assertEquals(listOf(360.0, 460.0), draft.stops.map { it.y })
        assertEquals(listOf(5, 20, 3), listOf(draft.colour, draft.interval.toInt(), draft.fleet))
        assertEquals("Peak 3 buses · \$180/day", bus.transit.notes?.peak)
        during(tap(410.0)) {
            bus.insert(1)
            bus.sort(BusColumn.WAITING)
        }
        assertEquals(1, bus.transit.draft!!.insertAt)
        assertEquals(BusOrder().by(BusColumn.WAITING), bus.transit.order)
        bus.undoStop()
        session.settle()

        // A name typed while the line starts goes on as a change to the line.
        bus.review()
        during({ session.buses(Transit.Request.Save) }, type { it.copy(name = "Harbour loop") })
        assertEquals("Harbour", bus.transit.lines.single().name)
        assertEquals(1u to "Harbour loop", bus.transit.draft?.let { it.id to it.name })
        assertEquals(Transit.Page.Service, bus.transit.page)
        assertTrue(bus.transit.plan != null && bus.transit.notes != null)
        session.buses(Transit.Request.Save)
        session.settle()
        assertEquals("Harbour loop", bus.transit.lines.single().name)
        assertNull(bus.transit.draft)
    }

    // A line page plans its route again, which takes long in a large town.
    @Test
    fun `an open line page follows the town once a second`() = checking {
        val session = session(store("Bus pace"))
        session.load(Source.Import(shuttle.readBytes()))
        session.settle()
        session.play(Playback.Speed.FAST)
        session.playing = false
        session.buses()
        session.settle()
        val bus = session.tool as BusTool
        val second = 10 * Playback.Speed.FAST.rate
        session.step(second - (session.status!!.tick % second.toULong()).toInt())
        session.buses(Transit.Request.Inspect(Transit.Page.Line(1u)))
        session.settle()
        val shown = bus.transit
        assertNotNull(shown.about)
        session.step(second / 2)
        session.settle()
        assertSame(shown, bus.transit)
        session.step(second / 2)
        session.settle()
        assertNotSame(shown.lines, bus.transit.lines)
        assertEquals(session.ask { it.busLineNotes(1u) }, bus.transit.about)
    }

    // Rust plans the route of a line for its path. In a large town with many
    // lines that takes long, so the town can step between two of them.
    @Test
    fun `the paths of the lines come one at a time`() = checking {
        val session = session(store("Bus paths"))
        session.load(Source.Import(shuttle.readBytes()))
        session.settle()
        session.enqueue { session.change { game -> game.setFreeBuild(true).let { true } } }
        session.buses()
        session.settle()
        val bus = session.tool as BusTool
        repeat(2) {
            bus.copyLine(bus.transit.lines[0])
            session.settle()
            session.buses(Transit.Request.Save)
            session.settle()
        }
        // The new line shows its path at once, and the others keep theirs.
        assertEquals(setOf(1u, 2u, 3u), bus.transit.paths.keys)
        val seen = mutableSetOf<Int>()
        session.buses()
        while (bus.busy || bus.transit.paths.size < 3) {
            if (bus.transit.lines.isNotEmpty()) seen += bus.transit.paths.size
            yield()
        }
        assertEquals(setOf(0, 1, 2), seen)
        assertTrue(bus.transit.paths.values.all { it.isNotEmpty() })
        session.settle()
        // A page of one line needs its path at once, to show it on the map.
        session.buses()
        session.buses(Transit.Request.Inspect(Transit.Page.Line(3u)))
        session.settle()
        assertEquals(setOf(1u, 2u, 3u), bus.transit.paths.keys)
    }

    // A town with twelve lines and the bus tool open.
    private suspend fun Checking.busy(store: TownStore, scope: CoroutineScope = this): Pair<Session, BusTool> {
        val session = Session(store, scope)
        session.load(Source.Import(shuttle.readBytes()))
        session.settle()
        session.enqueue {
            session.change { game ->
                game.setFreeBuild(true)
                val line = Transit().apply { refresh(game) }.lines[0]
                repeat(11) { assertEquals("", game.saveBusLine(BusDraft(line).proposal.copy(id = 0u), "", 0u).problem) }
                true
            }
        }
        session.buses()
        session.settle()
        return session to session.tool as BusTool
    }

    // Open the list again, and come back when it shows the lines but not yet
    // their paths.
    private suspend fun Session.planning(bus: BusTool) {
        buses()
        while (bus.transit.lines.size < 12) yield()
        assertTrue(bus.transit.paths.size < 2)
    }

    @Test
    fun `the town plays while the lines get their paths`() = checking {
        val (session, bus) = busy(store("Bus play"))
        session.play(Playback.Speed.FASTEST)
        // Each step is due at once.
        val playing = launch { session.play { it } }
        session.planning(bus)
        val from = session.status!!.tick
        while (bus.transit.paths.size < 12) yield()
        val steps = session.status!!.tick - from
        session.playing = false
        playing.join()
        assertTrue(steps >= 10u, "The town took $steps steps while 12 lines got their paths")
        session.settle()
    }

    // The next town waits for `flush` when the app closes, so it waits for
    // the edits and their save, and not for what only the map shows.
    @Test
    fun `closing the app does not wait for the paths`() = checking {
        val store = store("Bus flush")
        val scope = CoroutineScope(coroutineContext + Job())
        val (session, bus) = busy(store, scope)
        session.planning(bus)
        session.enqueue { session.change { it.changeBus(BusEdit.RenameStop(bus.transit.stops[0].id, "Harbour")).problem.isEmpty() } }
        assertTrue(session.flush())
        assertTrue(bus.transit.paths.size < 6, "${bus.transit.paths.size} lines got their paths first")
        val saved = Transit().apply { refresh(store.resume()!!.game) }
        assertTrue(saved.stops.any { it.name == "Harbour" })
        // Nothing is planned for a session that is gone.
        scope.cancel()
        val left = bus.transit.paths.size
        delay(100.milliseconds)
        assertEquals(left, bus.transit.paths.size)
    }

    @Test
    fun `no more paths come once the tool or the town is gone`() = checking {
        val (session, bus) = busy(store("Bus close"))
        session.planning(bus)
        session.stopDrawing()
        session.settle()
        delay(100.milliseconds)
        assertTrue(bus.transit.paths.size < 3)
        session.buses()
        session.settle()
        val next = session.tool as BusTool
        assertEquals(12, next.transit.paths.size)
        session.planning(next)
        session.load(Source.Import(river))
        session.settle()
        delay(100.milliseconds)
        assertTrue(session.tool == null && next.transit.paths.size < 3)
    }

    // As on the web, the switch lasts while the player goes from line to
    // line. It has nothing to hide once fewer than two are left.
    @Test
    fun `a line alone stays so through the list, a draft, Undo and Redo`() = checking {
        val session = session(store("Bus alone"))
        session.load(Source.Import(shuttle.readBytes()))
        session.settle()
        session.enqueue { session.change { game -> game.setFreeBuild(true).let { true } } }
        session.buses()
        session.settle()
        val bus = session.tool as BusTool
        bus.copyLine(bus.transit.lines[0])
        session.settle()
        session.buses(Transit.Request.Save)
        session.settle()
        suspend fun alone(line: UInt) {
            session.buses(Transit.Request.Inspect(Transit.Page.Line(line)))
            session.settle()
            assertTrue(bus.transit.alone && bus.transit.focus == line)
        }
        session.buses(Transit.Request.Inspect(Transit.Page.Line(1u)))
        session.settle()
        bus.showAlone(true)
        alone(2u)
        session.buses(Transit.Request.Inspect(Transit.Page.Manager))
        session.settle()
        alone(1u)
        bus.startLine(bus.transit.lines[0])
        session.settle()
        assertTrue(bus.back() && bus.discarding)
        bus.discard()
        session.settle()
        alone(2u)
        // Undo brings back a road that the lines need.
        session.enqueue {
            session.change { game -> game.roadRemoval(130f, 410f, 6f)!!.let { game.removeRoad(it.road, it.revision) } }
        }
        session.settle()
        session.undo()
        session.settle()
        assertTrue(session.status!!.canRedo && bus.transit.page == Transit.Page.Manager)
        alone(2u)
        session.redo()
        session.settle()
        assertTrue(session.status!!.canUndo && bus.transit.page == Transit.Page.Manager)
        alone(1u)
        session.buses(Transit.Request.Change(BusEdit.RemoveLine(2u)))
        session.settle()
        assertFalse(bus.transit.solo)
    }

    // The words say "Set 0 buses for no service", so it must be possible.
    @Test
    fun `a line that runs all day can go to no buses`() {
        val town = Town.open(UUID.randomUUID(), shuttle.readBytes())
        val transit = Transit().apply { refresh(town.game) }
        val draft = BusDraft(transit.lines[0]).copy(fleet = 1)
        assertTrue(draft.periods.isEmpty())
        assertEquals(0u, town.game.busSchedule(draft.proposal)!!.periods.single().fewer)
        val off = draft.running(0, 0)
        val notes = town.game.busDraftNotes(off.proposal)!!
        assertTrue(off.fleet == 0 && !notes.canSave && notes.noService.isNotEmpty())
        assertTrue("Set 0 buses" in notes.schedule)
    }

    // Showing one line hides the others, and the stops that only they use.
    @Test
    fun `a line alone on the map keeps its stops and those of no line`() {
        val at = List(4) { Point(it * 100.0, 0.0) }
        val transit = Transit().apply {
            lines = listOf(line(1, stops = at.take(2)), line(2, stops = at.subList(1, 3)))
            stops = at.mapIndexed { i, pos -> BusStop(i.toUInt(), "Stop $i", pos) }
            focus = 1u
        }
        fun shown() = transit.stops.filter(transit::shows).map { it.id.toInt() }
        assertEquals(listOf(0, 1, 2, 3), shown())
        transit.solo = true
        assertEquals(listOf(0, 1, 3), shown())
        transit.focus = null
        assertEquals(listOf(0, 1, 2, 3), shown())
    }

    @Test
    fun `the line list sorts by name and by figure`() {
        val lines = listOf(
            line(1, "Line 10", 2, 1, 4), line(2, "line 9", 3, 0, 4), line(3, "Airport", 6, 0, 0, paused = true))
        fun ids(order: BusOrder) = order.sorted(lines).map { it.id.toInt() }
        assertEquals(listOf(1, 2, 3), ids(BusOrder()))
        val name = BusOrder().by(BusColumn.NAME)
        assertEquals(listOf(3, 2, 1), ids(name))
        assertEquals(listOf(1, 2, 3), ids(name.by(BusColumn.NAME)))
        // The most first. A paused line has no buses on the road.
        assertEquals(listOf(2, 1, 3), ids(BusOrder().by(BusColumn.FLEET)))
        assertEquals(listOf(3, 1, 2), ids(BusOrder().by(BusColumn.FLEET).by(BusColumn.FLEET)))
        assertEquals(listOf(1, 2, 3), ids(BusOrder().by(BusColumn.ON_BOARD)))
        assertEquals(listOf(1, 2, 3), ids(BusOrder().by(BusColumn.WAITING)))
    }

    // Undo, Back and Discard start again from the manager. One that comes
    // while a tap is on its way runs after the tap.
    @Test
    fun `the bus tool keeps a refresh that comes while it is busy`() = checking {
        val session = session(store("Bus refresh"))
        session.load(Source.Import(river))
        session.settle()
        session.enqueue { session.commit { it.buildBridge() } }
        session.settle()
        session.buses()
        session.settle()
        val bus = session.tool as BusTool

        // Undo, then a tap on a stop before Undo has run.
        bus.placeStop()
        session.touch(Stroke(Point(130.0, 360.0), 1.0), ended = true)
        session.settle()
        val stop = bus.transit.stops.single()
        assertEquals(Transit.Page.Stop(stop.id), bus.transit.page)
        assertTrue(session.canUndo)
        session.undo()
        session.tap(Stroke(stop.pos, 1.0))
        session.settle()
        assertEquals(Transit.Page.Manager, bus.transit.page)

        // Back while a stop is being placed.
        bus.placeStop()
        session.touch(Stroke(Point(130.0, 460.0), 1.0), ended = true)
        assertTrue(session.back())
        session.settle()
        assertTrue(!bus.transit.placing && bus.transit.page == Transit.Page.Manager)

        // Discard while a tap adds a stop to the draft. The dialog closes
        // at once, and Back cannot open it again, so the player cannot keep
        // a draft that is about to go.
        bus.startLine()
        session.settle()
        session.touch(Stroke(Point(130.0, 360.0), 1.0), ended = true)
        bus.discarding = true
        bus.discard()
        assertFalse(bus.discarding)
        assertTrue(session.back())
        assertFalse(bus.discarding)
        session.settle()
        assertTrue(bus.transit.draft == null && !bus.discarding)
    }

    // A line with buses that all carry `load`.
    private fun line(
        id: Int, name: String = "Line $id", buses: Int = 0, load: Int = 0, waiting: Int = 0, paused: Boolean = false,
        stops: List<Point> = emptyList(),
    ) = BusLine(
        id.toUInt(), name, null, paused, broken = false, stops = stops,
        buses = List(buses) { BusLine.Vehicle(load, Point(0.0, 0.0)) }, waiting = listOf(waiting, 1),
        seats = 12, periods = emptyList(), interval = 10u, completed = 0)
}
