package com.playroadwright.game.transit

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
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import uniffi.roadwright_native.BusEdit
import uniffi.roadwright_native.Game

// Buses: lines, stops, the draft of a line and what Rust says about them.
// Ported from the iOS Transit folder. Rust answers in JSON, as it does to
// the web game.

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
    val unfunded: Boolean,
    val stops: List<BusPoint>,
    val buses: List<Vehicle>,
    val waiting: List<Int>,
    val seats: Int,
    val scheduled: Int,
    val periods: List<List<Int>>,
    val interval: UInt,
) {
    @Serializable
    data class Vehicle(val load: Int, val next: Int, val pos: BusPoint)

    val status: String
        get() = when {
            broken -> "Route broken"
            paused -> "Paused"
            unfunded -> "Out of funds"
            scheduled == 0 -> "Off duty"
            else -> "$scheduled in service"
        }
}

@Serializable
data class BusStop(val id: UInt, val name: String, val pos: BusPoint, val transfers: Int)

@Serializable
data class BusArrival(
    val line: UInt,
    val bus: Int,
    val towards: String,
    val seconds: Double,
    val here: Boolean,
    val starts: Boolean,
    val queue: List<@Serializable(DestinationSerializer::class) Destination>,
) {
    val estimate: String
        get() = when {
            here -> "Here"
            seconds < 1.0 / 6 -> if (starts) "Now" else "Due"
            else -> "≈ " + busDuration(seconds)
        }

    // How many wait for one stop. Rust writes it as [name, count].
    data class Destination(val name: String, val count: Int)

    internal object DestinationSerializer : KSerializer<Destination> {
        override val descriptor = JsonArray.serializer().descriptor

        override fun deserialize(decoder: Decoder): Destination {
            val pair = (decoder as JsonDecoder).decodeJsonElement().jsonArray
            return Destination(pair[0].jsonPrimitive.content, pair[1].jsonPrimitive.int)
        }

        override fun serialize(encoder: Encoder, value: Destination) = error("Destinations are only read")
    }
}

@Serializable
data class BusDay(
    val day: Int,
    val boarded: Int,
    val completed: Int,
    val connections: Int,
    val missed: Int,
    val full: Int,
    val departures: Int,
    val partial: Boolean,
    val partialFinances: Boolean,
    val left: Int,
    val missedConnections: Int,
    val avgWait: Double? = null,
    val costs: Int? = null,
    val fares: Int? = null,
    val funding: Int? = null,
    val cars: Int? = null,
    val hourly: List<List<Int>>,
)

@Serializable
data class BusBudget(
    val cash: Int,
    val price: Int,
    val daily: Int,
    val owned: Int,
    val available: Int,
    val running: Int,
    val free: Boolean,
)

@Serializable
data class BusPlan(
    val problem: String? = null,
    val paths: List<List<BusPoint>>,
    val demand: Int,
    val connections: Int,
    val gained: Int,
    val lost: Int,
    val seconds: Double,
    val reach: Double,
    val legs: List<Double>,
    val times: List<Double>,
    val shifts: List<Int>,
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
        stops = line?.stops.orEmpty(),
        fleet = line?.buses?.size ?: 1,
        interval = line?.interval ?: 10u,
        periods = line?.periods.orEmpty(),
    )

    // What the buses not yet owned cost. A paused line buys on resume.
    fun purchase(budget: BusBudget, replacing: BusLine?): Int {
        if (budget.free || replacing?.paused == true) return 0
        return maxOf(0, peak - (replacing?.buses?.size ?: 0) - budget.available) * budget.price
    }

    // The most buses the line runs at once.
    val peak: Int get() = periods.maxOfOrNull { it[1] } ?: fleet

    // What the line costs a day, at `cost` for a bus all day.
    fun daily(cost: Int): Double {
        val first = periods.firstOrNull() ?: return (fleet * cost).toDouble()
        val ends = periods.drop(1).map { it[0] } + (first[0] + 24)
        val hours = periods.zip(ends).sumOf { (period, end) -> (end - period[0]) * period[1] }
        return (hours * cost).toDouble() / 24
    }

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
    private val hours = periods.ifEmpty { listOf(listOf(0, fleet)) }

    // The edit that starts or saves the line.
    val service: BusEdit.Service
        get() = BusEdit.Service(id, coordinates, hours.flatten().map { it.toByte() }.toByteArray(), interval)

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
        // The review of the draft: its route, service and timetable.
        data object Service : Page
    }

    sealed interface Request {
        data object Open : Request
        data class Inspect(val page: Page) : Request
        class Tap(val stroke: Stroke) : Request
        data object Preview : Request
        class Change(val edit: BusEdit) : Request
    }

    var lines = emptyList<BusLine>()
        internal set
    var stops = emptyList<BusStop>()
        internal set
    var paths = emptyMap<UInt, List<List<Point>>>()
        internal set
    var budget: BusBudget? = null
        internal set
    var arrivals = emptyList<BusArrival>()
        internal set
    var history = emptyList<BusDay>()
        internal set
    var draft: BusDraft? = null
        internal set
    var plan: BusPlan? = null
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
    var problem: String? = null
        internal set

    fun copy(): Transit = Transit().also {
        it.lines = lines
        it.stops = stops
        it.paths = paths
        it.budget = budget
        it.arrivals = arrivals
        it.history = history
        it.draft = draft
        it.plan = plan
        it.placing = placing
        it.page = page
        it.focus = focus
        it.problem = problem
    }

    fun line(id: UInt): BusLine? = lines.firstOrNull { it.id == id }

    fun stop(point: Point): BusStop? = stops.firstOrNull { it.pos == point }

    fun stop(id: UInt): BusStop? = stops.firstOrNull { it.id == id }

    internal fun refreshService(game: Game) {
        lines = decodeTransit(game.busLines())
        budget = decodeTransit<BusBudget>(game.busFinances())
    }

    internal fun refresh(game: Game) {
        refreshService(game)
        stops = decodeTransit(game.busStops())
        paths = lines.associate { it.id to transitJson.decodeFromString(routes, game.busPaths(it.id)) }
    }

    internal fun details(next: Page, game: Game) {
        page = next
        when (next) {
            is Page.Line -> {
                focus = next.id
                history = decodeTransit(game.busHistory(next.id))
            }
            is Page.Stop -> arrivals = decodeTransit(game.busArrivals(next.id))
            Page.Manager -> focus = null
            Page.Service -> {}
        }
    }

    // Answers whether the town changed. Only the session's worker calls
    // it. Moving the map never asks for a route survey.
    internal fun apply(request: Request, game: Game): Boolean {
        problem = null
        when (request) {
            Request.Open -> {
                refresh(game)
                page = Page.Manager
            }
            is Request.Inspect -> {
                refreshService(game)
                details(request.page, game)
            }
            is Request.Tap -> return tap(request.stroke, game)
            Request.Preview -> {
                val current = draft
                if (current != null && current.id == 0u) budget = decodeTransit<BusBudget>(game.busFinances())
                plan = current?.plan(game)
            }
            is Request.Change -> {
                val edit = request.edit
                val result = game.changeBus(edit)
                if (result.problem.isNotEmpty()) {
                    problem = result.problem
                    return false
                }
                draft = null
                plan = null
                placing = false
                refresh(game)
                when (edit) {
                    is BusEdit.Place, is BusEdit.RenameStop -> details(Page.Stop(result.id), game)
                    is BusEdit.RemoveStop, is BusEdit.RemoveLine -> details(Page.Manager, game)
                    is BusEdit.Service -> {
                        focus = result.id
                        page = null
                    }
                    else -> details(Page.Line(result.id), game)
                }
                return true
            }
        }
        return false
    }

    // A tap picks a stop for its arrivals, or adds a stop to the draft.
    private fun tap(stroke: Stroke, game: Game): Boolean {
        val p = stroke.point
        fun distance(stop: BusStop) = hypot(stop.pos.x - p.x, stop.pos.y - p.y) * stroke.zoom
        val nearby = stops.minByOrNull(::distance)?.takeIf { distance(it) <= 18 }
        if (draft == null && nearby != null) {
            placing = false
            refreshService(game)
            details(Page.Stop(nearby.id), game)
            return false
        }
        if (!editing) {
            focus = null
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
        val next = current.added(point)
        plan = next.plan(game)
        draft = next
        return false
    }
}
