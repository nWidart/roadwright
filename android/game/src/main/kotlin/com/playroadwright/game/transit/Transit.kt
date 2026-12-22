package com.playroadwright.game.transit

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.towns.TownError
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import uniffi.roadwright_native.BusDraftNotes
import uniffi.roadwright_native.BusEdit
import uniffi.roadwright_native.BusLineNotes
import uniffi.roadwright_native.BusMove
import uniffi.roadwright_native.BusProposal
import uniffi.roadwright_native.BusReport
import uniffi.roadwright_native.BusSchedule
import uniffi.roadwright_native.BusStopBoard
import uniffi.roadwright_native.BusStopNotes
import uniffi.roadwright_native.Game

// Buses: lines, stops, the draft of a line and what Rust says about them.
// Rust answers in JSON, as it does to the web game, and words the notes
// that the pages show.

private val transitJson = Json { ignoreUnknownKeys = true }

private inline fun <reified T> decodeTransit(text: String): T = transitJson.decodeFromString(text)

// Rust writes a point as [x, y].
internal object BusPointSerializer : KSerializer<Point> {
    private val pair = ListSerializer(Double.serializer())
    override val descriptor = pair.descriptor

    override fun deserialize(decoder: Decoder): Point = pair.deserialize(decoder).let { Point(it[0], it[1]) }

    override fun serialize(encoder: Encoder, value: Point) = pair.serialize(encoder, listOf(value.x, value.y))
}

private typealias BusPoint = @Serializable(BusPointSerializer::class) Point

// The legs of a route, each a line of points.
private val routes = ListSerializer(ListSerializer(BusPointSerializer))

@Serializable
data class BusLine(
    val id: UInt,
    val name: String,
    val colour: Int? = null,
    val paused: Boolean,
    val broken: Boolean,
    val stops: List<BusPoint>,
    val buses: List<Vehicle>,
    val waiting: List<Int>,
    val seats: Int,
    val periods: List<List<Int>>,
    val interval: UInt,
    val completed: Int,
) {
    @Serializable
    data class Vehicle(val load: Int, val pos: BusPoint)

    // How many ride on it now.
    val aboard: Int get() = buses.sumOf { it.load }

    // Why it does not run, or null.
    val halt: String? get() = if (paused) "Paused" else if (broken) "No route" else null
}

@Serializable
data class BusStop(val id: UInt, val name: String, val pos: BusPoint)

// How many colours a line can take.
const val BUS_COLOURS = 8

// A line without a colour of its own takes one by its number.
val BusLine.tint: Int get() = (colour ?: (id.toInt() - 1)).mod(BUS_COLOURS)

@Serializable
data class BusBudget(
    val cash: Int,
    val available: Int,
    val running: Int,
    val free: Boolean,
)

@Serializable
data class BusPlan(
    val problem: String? = null,
    val paths: List<List<BusPoint>>,
    val seconds: Double,
    val reach: Double,
    val legs: List<Double>,
    val times: List<Double>,
)

// Seconds of the simulation as time on the town clock: a second is six
// minutes.
fun busDuration(seconds: Double): String {
    val minutes = (seconds * 6).roundToInt()
    if (minutes < 60) return "$minutes min"
    return "${minutes / 60} h" + if (minutes % 60 == 0) "" else " ${minutes % 60} min"
}

// The line being drawn or changed: its stops and its service. A draft
// never changes. Each edit answers a new one, as Swift copies a struct.
// `insertAt` is where the next stop goes, or null for the end. Undo and
// Redo take back one stop edit at a time.
data class BusDraft(
    val id: UInt = 0u,
    // Null until Rust has named a new line and given it a colour and buses.
    val name: String? = null,
    val colour: Int = 0,
    // The line that this one is a copy of, or 0.
    private val copied: UInt = 0u,
    val stops: List<Point> = emptyList(),
    val insertAt: Int? = null,
    val fleet: Int = 1,
    val interval: UInt = 10u,
    // Each period is [start hour, buses] and runs until the next starts.
    // None means one fleet all day.
    val periods: List<List<Int>> = emptyList(),
    private val past: List<List<Point>> = emptyList(),
    private val future: List<List<Point>> = emptyList(),
) {
    constructor(line: BusLine?) : this(
        id = line?.id ?: 0u,
        name = line?.name,
        colour = line?.tint ?: 0,
        stops = line?.stops.orEmpty(),
        fleet = line?.buses?.size ?: 1,
        interval = line?.interval ?: 10u,
        periods = line?.periods.orEmpty(),
    )

    // A new line with the stops and the service of this one.
    fun copied(): BusDraft = copy(id = 0u, name = null, copied = id)

    // A new line with the name, the colour and the buses it starts with.
    fun named(game: Game): BusDraft {
        if (name != null) return this
        val label = game.newBusLine(copied)
        return copy(
            name = label.name, colour = label.colour.toInt(),
            fleet = if (copied == 0u) game.defaultBusFleet().toInt() else fleet)
    }

    // The most buses the line runs at once.
    val peak: Int get() = periods.maxOfOrNull { it[1] } ?: fleet

    val canUndo: Boolean get() = past.isNotEmpty()
    val canRedo: Boolean get() = future.isNotEmpty()

    fun added(point: Point): BusDraft = copy(
        stops = stops.toMutableList().apply { add(insertAt ?: size, point) },
        insertAt = null, past = past + listOf(stops), future = emptyList())

    fun removed(index: Int): BusDraft = copy(
        stops = stops.filterIndexed { i, _ -> i != index }, insertAt = null, past = past + listOf(stops),
        future = emptyList())

    fun undone(): BusDraft {
        val old = past.lastOrNull() ?: return this
        return copy(stops = old, insertAt = null, past = past.dropLast(1), future = future + listOf(stops))
    }

    fun redone(): BusDraft {
        val next = future.lastOrNull() ?: return this
        return copy(stops = next, insertAt = null, past = past + listOf(stops), future = future.dropLast(1))
    }

    private val coordinates: List<Float> get() = stops.flatMap { listOf(it.x.toFloat(), it.y.toFloat()) }

    // The periods, or one fleet all day.
    val hours: List<List<Int>> = periods.ifEmpty { listOf(listOf(0, fleet)) }

    private val schedule: ByteArray get() = hours.flatten().map { it.toByte() }.toByteArray()

    // What Rust words the notes from.
    val proposal: BusProposal get() = BusProposal(id, coordinates, schedule, interval)

    // Whether both have the same stops and service.
    fun runsAs(other: BusDraft): Boolean = stops == other.stops && interval == other.interval && hours == other.hours

    // The name, the colour, the service and the place of the next stop that
    // `new` has and `old` had not. The rest stays as it is here.
    fun keeping(old: BusDraft, new: BusDraft): BusDraft = copy(
        name = if (new.name != old.name) new.name else name,
        colour = if (new.colour != old.colour) new.colour else colour,
        fleet = if (new.fleet != old.fleet) new.fleet else fleet,
        interval = if (new.interval != old.interval) new.interval else interval,
        periods = if (new.periods != old.periods) new.periods else periods,
        insertAt = if (new.insertAt != old.insertAt) new.insertAt else insertAt,
    )

    // The same line all day, or in three to five periods. Each new period
    // keeps the buses of the period it starts in.
    fun divided(count: Int): BusDraft {
        if (count == periods.size) return this
        val starts = mapOf(3 to listOf(6, 16, 20), 4 to listOf(6, 10, 16, 20), 5 to listOf(6, 10, 16, 20, 23))
        val most = maxOf(1, peak)
        return copy(fleet = most, periods = starts[count].orEmpty().map { hour ->
            val previous = periods.lastOrNull { it[0] <= hour } ?: periods.lastOrNull()
            listOf(hour, previous?.get(1) ?: most)
        })
    }

    // The hours at which period `i` can start, between the periods beside it.
    fun startRange(i: Int): IntRange {
        val first = if (i == 0) 0 else periods[i - 1][0] + 1
        return first..(if (i + 1 == periods.size) 23 else periods[i + 1][0] - 1)
    }

    fun starting(i: Int, hour: Int): BusDraft =
        copy(periods = periods.mapIndexed { k, period -> if (k == i) listOf(hour, period[1]) else period })

    // Set the buses of period `i`, or of the whole day.
    fun running(i: Int, buses: Int): BusDraft {
        if (periods.isEmpty()) return copy(fleet = buses)
        val next = periods.mapIndexed { k, period -> if (k == i) listOf(period[0], buses) else period }
        return copy(periods = next, fleet = next.maxOf { it[1] })
    }

    fun plan(game: Game): BusPlan =
        decodeTransit(game.busPlan(coordinates, id) ?: throw TownError(TownError.Reason.DAMAGED))

    // When a bus leaves the first stop, or the last with `offset`, in
    // minutes on the town clock. It matches the web timetable.
    fun departures(plan: BusPlan, offset: Double): List<Double> {
        val ready = DoubleArray(peak)
        var last = Double.NEGATIVE_INFINITY
        val trips = mutableListOf<Double>()
        for ((index, period) in hours.withIndex()) {
            val count = period[1]
            if (count <= 0) continue
            val gap = maxOf(plan.seconds / count, interval.toDouble()) * 6
            val end = if (index + 1 < hours.size) hours[index + 1][0] else hours[0][0] + 24
            while (true) {
                val first = ready.take(count).minOrNull() ?: break
                val t = maxOf(period[0] * 60.0, last + gap, first)
                if (t >= end * 60.0) break
                val bus = ready.indexOfFirst { it <= t }
                if (bus < 0) break
                ready[bus] = t + plan.seconds * 6
                last = t
                val turn = t + offset * 6
                // A bus withdrawn before the turnaround skips the return trip.
                val serves = hours.all { row ->
                    val boundary = row[0] * 60.0
                    val next = boundary + 1440 * (1 + floor((t - boundary) / 1440))
                    bus < row[1] || turn < next
                }
                if (serves) trips += turn
            }
        }
        return trips
    }

    // Share the peak fleet out by the busiest hour of each period.
    fun matched(demand: List<Int>, seconds: Double): BusDraft {
        val high = demand.maxOrNull() ?: return this
        if (high <= 0 || periods.isEmpty()) return this
        val limit = minOf(maxOf(1, peak), ceil(seconds / interval.toDouble()).toInt())
        val weights = IntArray(periods.size)
        for ((hour, value) in demand.withIndex()) {
            val i = periods.indexOfLast { it[0] <= hour }.takeIf { it >= 0 } ?: (periods.size - 1)
            weights[i] = maxOf(weights[i], value)
        }
        return copy(periods = periods.mapIndexed { i, period -> listOf(period[0], maxOf(1, (weights[i] * limit + high - 1) / high)) })
    }
}

// What the bus tool shows: the lines, stops and budget Rust reports, the
// draft, and the page of the manager. Swift keeps it as a struct that the
// worker changes on a copy. Here it is the same: `copy` it, change the
// copy and hand it back. Only the game module changes it. The app asks
// the bus tool.
class Transit {
    sealed interface Page {
        data object Manager : Page
        data class Line(val id: UInt) : Page
        data class Stop(val id: UInt) : Page
        // How a line did, day by day.
        data class Performance(val id: UInt) : Page
        // The review of the draft: its label, route, service and timetable.
        data object Service : Page
    }

    sealed interface Request {
        // Opens the tool, or starts the open one afresh.
        val opens: Boolean get() = this == Open || this == Performance

        data object Open : Request
        // How the first line did. Without a line the list says what to do.
        data object Performance : Request
        data class Inspect(val page: Page) : Request
        class Tap(val stroke: Stroke) : Request
        data object Preview : Request
        class Change(val edit: BusEdit) : Request
        // Start the line of the draft, or save what changed.
        data object Save : Request
    }

    var lines = emptyList<BusLine>()
        internal set
    var stops = emptyList<BusStop>()
        internal set
    var paths = emptyMap<UInt, List<List<Point>>>()
        internal set
    var budget: BusBudget? = null
        internal set
    // What the manager says about each stop.
    var stations = emptyList<BusStopNotes>()
        internal set
    // The words of the open page.
    var about: BusLineNotes? = null
        internal set
    // Where the last bus of the open line can go. Null for nowhere.
    var move: BusMove? = null
        internal set
    var report: BusReport? = null
        internal set
    var board: BusStopBoard? = null
        internal set
    var draft: BusDraft? = null
        internal set
    var plan: BusPlan? = null
        internal set
    // The words beside the draft, and its periods with the demand of each
    // hour. They follow the draft a moment later.
    var notes: BusDraftNotes? = null
        internal set
    var schedule: BusSchedule? = null
        internal set
    // The player places a lone stop with the next tap.
    var placing = false
        internal set
    val editing: Boolean get() = placing || draft != null
    var page: Page? = null
        internal set
    // The line the map shows above the others.
    var focus: UInt? = null
        internal set
    // The map hides the lines beside it.
    var solo = false
        internal set
    val alone: Boolean get() = solo && draft == null && focus != null
    var order = BusOrder()
        internal set
    var problem: String? = null
        internal set

    fun copy(): Transit = Transit().also {
        it.lines = lines
        it.stops = stops
        it.paths = paths
        it.budget = budget
        it.stations = stations
        it.about = about
        it.move = move
        it.report = report
        it.board = board
        it.draft = draft
        it.plan = plan
        it.notes = notes
        it.schedule = schedule
        it.placing = placing
        it.page = page
        it.focus = focus
        it.solo = solo
        it.order = order
        it.problem = problem
    }

    fun line(id: UInt): BusLine? = lines.firstOrNull { it.id == id }

    fun stop(point: Point): BusStop? = stops.firstOrNull { it.pos == point }

    fun stop(id: UInt): BusStop? = stops.firstOrNull { it.id == id }

    // The lines that call at a stop.
    fun users(stop: BusStop): List<BusLine> = lines.filter { stop.pos in it.stops }

    // Whether the map shows a stop. A line alone hides those that only other
    // lines use.
    fun shows(stop: BusStop): Boolean {
        if (!alone) return true
        val users = users(stop)
        return users.isEmpty() || users.any { it.id == focus }
    }

    // The box around the route of a line, for the camera.
    fun frame(id: UInt): Bounds? {
        val line = line(id) ?: return null
        val points = line.stops + paths[id].orEmpty().flatten()
        return Bounds(points.minOf { it.x }, points.minOf { it.y }, points.maxOf { it.x }, points.maxOf { it.y })
    }

    // One line has no others to hide.
    private fun refreshService(game: Game, text: String = game.busLines()) {
        lines = decodeTransit(text)
        budget = decodeTransit<BusBudget>(game.busFinances())
        if (lines.size < 2) solo = false
    }

    // A line keeps its path while its stops stay the same. The tool asks for
    // the others with `route`.
    internal fun refresh(game: Game) {
        val before = lines
        refreshService(game)
        stops = decodeTransit(game.busStops())
        val same = lines.filter { line -> before.any { it.id == line.id && it.stops == line.stops } }
        paths = paths.filterKeys { id -> same.any { it.id == id } }
    }

    // A line whose path is still to come: the chosen one first.
    internal val unrouted: UInt?
        get() = focus?.takeIf { it !in paths && line(it) != null } ?: lines.firstOrNull { it.id !in paths }?.id

    // Read the path of a line. Rust plans its route again for that, which
    // takes long in a large town, so this is for one line at a time.
    internal fun route(id: UInt, game: Game) {
        if (id !in paths && line(id) != null) paths = paths + (id to path(id, game))
    }

    // Show a page with what the town says now.
    internal fun inspect(next: Page, game: Game) {
        // The page of a line comes with all the lines.
        if (next !is Page.Line) refreshService(game)
        details(next, game)
    }

    internal fun details(next: Page, game: Game) {
        page = next
        when (next) {
            is Page.Line -> {
                focus = next.id
                val read = game.busLinePage(next.id)
                refreshService(game, read.lines)
                about = read.notes
                move = read.step
                route(next.id, game)
            }
            is Page.Performance -> {
                focus = next.id
                report = game.busReport(next.id)
            }
            is Page.Stop -> board = game.busStopBoard(next.id)
            Page.Manager -> {
                focus = null
                stations = game.busStopNotes()
            }
            Page.Service -> {}
        }
    }

    // Plan the route of the draft again.
    private fun preview(next: BusDraft?, game: Game) {
        draft = next
        plan = next?.plan(game)
        study(game)
    }

    // Word the draft again. Its route stays.
    internal fun study(game: Game) {
        notes = draft?.let { game.busDraftNotes(it.proposal) }
        schedule = draft?.let { game.busSchedule(it.proposal) }
    }

    // This is the answer to a request that began at `before`. Keep what the
    // player changed since then, which `now` shows. Answers whether the draft
    // was saved but stays open, as the player changed it since.
    internal fun keep(before: Transit, now: Transit): Boolean {
        if (now.page != before.page) page = now.page
        if (now.placing != before.placing) placing = now.placing
        if (now.solo != before.solo) solo = now.solo
        if (now.order != before.order) order = now.order
        val old = before.draft ?: return false
        val new = now.draft ?: return false
        draft?.let {
            draft = it.keeping(old, new)
            return false
        }
        if (new == old) return false
        // Now it is a change to the saved line.
        draft = new.copy(id = focus ?: return false)
        page = now.page
        plan = now.plan
        notes = now.notes
        schedule = now.schedule
        return true
    }

    // Answers whether the town changed. Only the session's worker calls
    // it. Moving the map never asks for a route survey.
    internal fun apply(request: Request, game: Game): Boolean {
        problem = null
        when (request) {
            Request.Open -> {
                refresh(game)
                details(Page.Manager, game)
            }
            Request.Performance -> {
                refresh(game)
                details(lines.firstOrNull()?.let { Page.Performance(it.id) } ?: Page.Manager, game)
            }
            is Request.Inspect -> inspect(request.page, game)
            is Request.Tap -> return tap(request.stroke, game)
            Request.Preview -> preview(draft?.named(game), game)
            Request.Save -> return save(game)
            is Request.Change -> {
                val edit = request.edit
                val result = game.changeBus(edit)
                if (result.problem.isNotEmpty()) {
                    problem = result.problem
                    return false
                }
                settled(game)
                when (edit) {
                    is BusEdit.Place, is BusEdit.RenameStop -> details(Page.Stop(result.id), game)
                    is BusEdit.RemoveStop, is BusEdit.RemoveLine -> details(Page.Manager, game)
                    else -> details(Page.Line(result.id), game)
                }
                return true
            }
        }
        return false
    }

    // The draft is done, and the lines are new.
    private fun settled(game: Game) {
        placing = false
        preview(null, game)
        refresh(game)
    }

    private fun save(game: Game): Boolean {
        val draft = draft ?: return false
        val result = game.saveBusLine(draft.proposal, draft.name.orEmpty(), draft.colour.toUByte())
        if (result.problem.isNotEmpty()) {
            problem = result.problem
            return false
        }
        settled(game)
        route(result.id, game)
        focus = result.id
        page = null
        return true
    }

    // A tap picks a stop for its arrivals or a line, or adds a stop to the
    // draft. One more tap at the same place gives the next line there. A
    // line alone hides the others from taps too.
    private fun tap(stroke: Stroke, game: Game): Boolean {
        val p = stroke.point
        fun distance(stop: BusStop) = hypot(stop.pos.x - p.x, stop.pos.y - p.y) * stroke.zoom
        val nearby = stops.minByOrNull(::distance)?.takeIf { distance(it) <= 18 }
        if (draft == null && nearby != null) {
            placing = false
            inspect(Page.Stop(nearby.id), game)
            return false
        }
        if (!editing) {
            val line = if (alone) null else
                game.busLineAt(p.x.toFloat(), p.y.toFloat(), stroke.reach, focus ?: 0u)
            if (line == null) focus = null else inspect(Page.Line(line), game)
            return false
        }
        val point = nearby?.pos ?: run {
            val target = game.busTarget(p.x.toFloat(), p.y.toFloat(), stroke.reach)
            if (target.size != 2) {
                problem = "Choose a street at ground level."
                return false
            }
            Point(target[0].toDouble(), target[1].toDouble())
        }
        if (placing) return apply(Request.Change(BusEdit.Place(point.x.toFloat(), point.y.toFloat())), game)
        val current = draft ?: return false
        if (current.stops.size >= 16) {
            problem = "A line can have up to 16 stops."
            return false
        }
        if (current.stops.any { hypot(it.x - point.x, it.y - point.y) < 24 }) {
            problem = "Place stops at least 24 m apart."
            return false
        }
        preview(current.added(point), game)
        return false
    }

    internal companion object {
        fun path(id: UInt, game: Game): List<List<Point>> = transitJson.decodeFromString(routes, game.busPaths(id))
    }
}
