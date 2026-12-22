package com.playroadwright.game.areas

import com.playroadwright.game.MapPaths
import com.playroadwright.game.map.Point
import kotlin.math.floor
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import uniffi.roadwright_native.AreaNotes
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.areaMarkets

// The towns and districts of a map, as the web game keeps them. Ported
// from the iOS AreaReport.

// A town's name on the play map, where its cells balance.
@Serializable
data class TownPin(val id: Long, val name: String, val x: Double, val y: Double)

// What the shops of an area sell, in the order that Rust numbers them. Rust
// writes the names and the rules. iOS calls it Market.
enum class AreaMarket {
    LOCAL, FOOD, CRAFT, TOOLS;

    val title: String get() = words[ordinal].name
    val supply: String get() = words[ordinal].supply

    private companion object {
        val words by lazy { areaMarkets() }
    }
}

// One square of the plan, counted in cells of AREA_CELL_METRES from the
// middle of the map. It saves as [x, y], as the web editor writes it.
data class AreaCell(val x: Int, val y: Int)

const val AREA_CELL_METRES = 25.0

fun areaCell(p: Point) = AreaCell(floor(p.x / AREA_CELL_METRES).toInt(), floor(p.y / AREA_CELL_METRES).toInt())

// A town (parent 0) or a district inside one.
data class MapArea(
    val id: Long,
    val parent: Long,
    val name: String,
    val market: AreaMarket = AreaMarket.LOCAL,
    val cells: Set<AreaCell> = emptySet(),
) {
    fun contains(point: Point) = areaCell(point) in cells
}

// A plan for the town: every area it should hold, and the report it was
// made from, which says which town and which revision it changes.
class AreaEdit(val report: AreaReport, val areas: List<MapArea>)

// What Rust refused about a plan, in its own words.
class AreaError(reason: String) : Exception(reason)

class AreaReport(
    // A suggestion to plan a second town, while there is room for one.
    val plan: String?,
    val region: List<Settlement>,
    val areas: List<MapArea>,
    val plots: List<Plot>,
    // Where the plan of a second town begins: a blue ring on the map.
    val focus: Point? = null,
    // Who crosses the border of each area, in Rust's words.
    val notes: List<AreaNotes> = emptyList(),
) {
    class Plot(
        val pos: Point,
        val kind: String,
        val places: Int,
        val taken: Int,
        val noise: Double,
        val air: Double,
        val open: Boolean,
    )

    @Serializable
    class Settlement(
        val id: Long,
        val residents: Int,
        val industry: Int,
        val filled: Int,
        val open: Int,
        val idea: Idea? = null,
    ) {
        @Serializable
        class Idea(val target: Long, val text: String)
    }

    // The town the report came from and its edit revision, so a plan made
    // from it cannot change another town or a newer one.
    internal var town: Game? = null
    internal var revision: UInt? = null

    // A district before its town.
    fun hit(p: Point): MapArea? = areas.firstOrNull { it.parent != 0L && it.contains(p) } ?: areas.firstOrNull { it.contains(p) }

    data class Totals(
        val residents: Int = 0,
        val homes: Int = 0,
        val exposed: Int = 0,
        val jobs: Int = 0,
        val places: Int = 0,
        val shops: Int = 0,
        val open: Int = 0,
    )

    fun totals(area: MapArea): Totals {
        var result = Totals()
        for (plot in plots) {
            if (!area.contains(plot.pos)) continue
            result = if (plot.kind == "home") {
                result.copy(
                    homes = result.homes + 1,
                    residents = result.residents + plot.taken,
                    exposed = result.exposed + if (plot.noise > 0 || plot.air > 0) 1 else 0)
            } else {
                // A shop inside a district follows that district's speciality.
                val inDistrict = areas.any { it.parent == area.id && it.contains(plot.pos) }
                result.copy(
                    jobs = result.jobs + plot.taken,
                    places = result.places + plot.places,
                    shops = result.shops + if (plot.kind == "shop") 1 else 0,
                    open = result.open + if (plot.open && !inDistrict) 1 else 0)
            }
        }
        return result
    }

    companion object {
        private val json = Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }

        // Read the report that Rust writes, with its notes.
        fun decode(text: String, notes: List<AreaNotes> = emptyList()): AreaReport {
            val file = json.decodeFromString<AreaReportFile>(text)
            return AreaReport(
                file.plan, file.region, file.areas.map { it.area() },
                file.plots.map { Plot(it.pos.point(), it.kind, it.places, it.taken, it.noise, it.air, it.open) },
                file.focus?.point(), notes)
        }

        // Write a plan as Rust's setAreas reads it.
        fun encode(areas: List<MapArea>): String = json.encodeToString(areas.map(::AreaFile))
    }
}

@Serializable
private class AreaReportFile(
    val plan: String? = null,
    val region: List<AreaReport.Settlement> = emptyList(),
    val areas: List<AreaFile> = emptyList(),
    val plots: List<PlotFile> = emptyList(),
    val focus: List<Double>? = null,
)

@Serializable
private class AreaFile(
    val id: Long,
    val parent: Long,
    val name: String,
    val market: Int = 0,
    val cells: List<List<Int>> = emptyList(),
) {
    constructor(area: MapArea) : this(
        area.id, area.parent, area.name, area.market.ordinal, area.cells.map { listOf(it.x, it.y) })

    fun area() = MapArea(
        id, parent, name,
        // A market from a newer Rust is an error, as on iOS. Reading it as
        // local shops would save it that way.
        requireNotNull(AreaMarket.entries.getOrNull(market)) { "This game does not know market $market." },
        cells.map { AreaCell(it[0], it[1]) }.toSet())
}

@Serializable
private class PlotFile(
    val pos: List<Double>,
    val kind: String,
    val places: Int,
    val taken: Int,
    val noise: Double,
    val air: Double,
    val open: Boolean,
)

private fun List<Double>.point() = Point(this[0], this[1])

// The town pins of a map, which the play map labels. Empty when they will
// not read.
val MapPaths.townPins: List<TownPin>
    get() = runCatching { Json.decodeFromString<List<TownPin>>(snapshot.townPins) }.getOrDefault(emptyList())
