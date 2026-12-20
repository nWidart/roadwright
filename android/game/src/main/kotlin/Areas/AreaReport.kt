package com.playroadwright.game

import kotlin.math.floor
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import uniffi.roadwright_native.Game

// The towns and districts of a map, as the web game keeps them. Ported
// from the iOS AreaReport.

// A town's name on the play map, where its cells balance.
@Serializable
data class TownPin(val id: Long, val name: String, val x: Double, val y: Double)

// What the shops of an area sell. iOS calls it Market.
enum class AreaMarket(val title: String, val supply: String) {
    LOCAL("Local shops", "Shoppers choose nearby shops for everyday visits."),
    FOOD("Food market", "Staff a shop and deliver food. Small shops also accept grain or fish."),
    CRAFT("Craft market", "Staff a medium or large shop and deliver copper goods."),
    TOOLS("Tool market", "Staff a large shop and deliver steel."),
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
    // Home and work of every worker, then home and shop of every visit.
    val commutes: List<List<Point>>,
    val visits: List<List<Point>>,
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

    // Workers in and out, then admitted shoppers in and out, by the other end.
    fun connections(area: MapArea): Map<String, List<Int>> {
        val parent = areas.firstOrNull { it.id == area.parent }
        val others = areas.filter { it.parent == 0L && it.id != (parent?.id ?: area.id) }
        val rows = mutableMapOf<String, IntArray>()
        for ((index, pairs) in listOf(commutes, visits).withIndex()) {
            for (pair in pairs) {
                if (pair.size != 2) continue
                val out = area.contains(pair[0])
                if (out == area.contains(pair[1])) continue
                val other = pair[if (out) 1 else 0]
                val name = others.firstOrNull { it.contains(other) }?.name
                    ?: if (parent?.contains(other) == true) "Rest of town" else "Unassigned"
                rows.getOrPut(name) { IntArray(4) }[index * 2 + if (out) 1 else 0] += 1
            }
        }
        return rows.mapValues { it.value.toList() }
    }

    companion object {
        private val json = Json { ignoreUnknownKeys = true }

        // Read the report that Rust's areaReport writes.
        fun decode(text: String): AreaReport = json.decodeFromString<AreaReportFile>(text).let { file ->
            AreaReport(
                file.plan, file.region, file.areas.map { it.area() },
                file.plots.map { Plot(it.pos.point(), it.kind, it.places, it.taken, it.noise, it.air, it.open) },
                file.commutes.map { pair -> pair.map { it.point() } },
                file.visits.map { pair -> pair.map { it.point() } })
        }

        // Write a plan as Rust's setAreas reads it.
        fun encode(areas: List<MapArea>): String = buildJsonArray {
            for (area in areas) {
                add(buildJsonObject {
                    put("id", area.id)
                    put("parent", area.parent)
                    put("name", area.name)
                    put("market", area.market.ordinal)
                    put("cells", JsonArray(area.cells.map { JsonArray(listOf(JsonPrimitive(it.x), JsonPrimitive(it.y))) }))
                })
            }
        }.toString()
    }
}

@Serializable
private class AreaReportFile(
    val plan: String? = null,
    val region: List<AreaReport.Settlement> = emptyList(),
    val areas: List<AreaFile> = emptyList(),
    val plots: List<PlotFile> = emptyList(),
    val commutes: List<List<List<Double>>> = emptyList(),
    val visits: List<List<List<Double>>> = emptyList(),
)

@Serializable
private class AreaFile(
    val id: Long,
    val parent: Long,
    val name: String,
    val market: Int = 0,
    val cells: List<List<Int>> = emptyList(),
) {
    fun area() = MapArea(
        id, parent, name, AreaMarket.entries.getOrElse(market) { AreaMarket.LOCAL },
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
