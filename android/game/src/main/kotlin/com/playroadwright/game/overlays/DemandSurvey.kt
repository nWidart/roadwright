package com.playroadwright.game.overlays

import com.playroadwright.game.inspection.point
import com.playroadwright.game.map.Point
import kotlin.math.floor
import kotlin.math.sqrt

// Rust decides which commutes are possible and which are happening now.
// Match map/demand-survey.ts when combining markers on the small screen.
// `buildings` is the map's list of six numbers for each building, and
// `workers` Rust's four numbers for each worker: home, job, the band of
// estimated reach and the band of the commute now, or -1.
class DemandSurvey(
    buildings: List<Float>,
    private val workers: List<Int>,
    live: Boolean,
    val size: Double,
    filter: Int?,
) {
    // A square of the map `size` metres wide, or the point itself for 0.
    data class Cell(val x: Double, val y: Double) {
        companion object {
            // Adding 0.0 turns -0.0 into 0.0, which Swift counts as equal.
            fun of(at: Point, size: Double) =
                if (size == 0.0) Cell(at.x + 0.0, at.y + 0.0) else Cell(floor(at.x / size) + 0.0, floor(at.y / size) + 0.0)
        }
    }

    data class Site(val cell: Cell, val home: Boolean)

    // Homes or jobs drawn as one mark, where their workers average out.
    class Marker(val home: Boolean) {
        var at = Point(0.0, 0.0)
            private set
        var count = 0
            private set
        private val bands = IntArray(3)

        // The band most of its workers fall in, the first one on a tie.
        val band: Int get() = bands.indexOf(bands.max())

        internal fun add(point: Point, band: Int) {
            bands[band] += 1
            count += 1
            at = Point(at.x + (point.x - at.x) / count, at.y + (point.y - at.y) / count)
        }
    }

    data class Route(val home: Cell, val work: Cell, val band: Int)

    // The workers who share a route: from near one home to near one job.
    class Corridor(val key: Route, val home: Point, val work: Point) {
        var count = 0
            internal set
        val members = LinkedHashMap<Site, Marker>()
    }

    val markers: List<Marker>
    val corridors: List<Corridor>
    val counts: List<Int>

    // A worker changing travel mode leaves estimated reach unchanged.
    fun matches(next: List<Int>, live: Boolean): Boolean {
        if (workers.size != next.size) return false
        if (live) return workers == next
        return workers.indices.all { it % 4 == 3 || workers[it] == next[it] }
    }

    init {
        // Opposite corners of each focused cell must be within one 100 m walk.
        val reach = minOf(size, 100 / sqrt(2.0))
        val routes = HashMap<Route, Int>()
        val sites = HashMap<Site, Int>()
        val marks = mutableListOf<Marker>()
        val found = mutableListOf<Corridor>()
        val tally = IntArray(3)
        for (i in workers.indices step 4) {
            val band = workers[i + if (live) 3 else 2]
            if (band < 0) continue
            tally[band] += 1
            if (filter != null && filter != band) continue
            val home = buildings.point(workers[i] * 6)
            val work = buildings.point(workers[i + 1] * 6)
            val key = Route(Cell.of(home, reach), Cell.of(work, reach), band)
            val corridor = found[routes.getOrPut(key) { found.size.also { found += Corridor(key, home, work) } }]
            corridor.count += 1
            fun visit(at: Point, isHome: Boolean) {
                corridor.members.getOrPut(Site(Cell.of(at, 0.0), isHome)) { Marker(isHome) }.add(at, band)
                val area = Site(Cell.of(at, size), isHome)
                marks[sites.getOrPut(area) { marks.size.also { marks += Marker(isHome) } }].add(at, band)
            }
            visit(home, true)
            visit(work, false)
        }
        markers = marks
        corridors = found.sortedByDescending { it.count }
        counts = tally.toList()
    }

    companion object {
        // The size of the squares that share one mark at this zoom.
        fun districtSize(zoom: Double): Double = when {
            zoom < 0.1 -> 1200.0
            zoom < 0.2 -> 600.0
            zoom < 0.5 -> 250.0
            zoom < 1 -> 100.0
            zoom < 1.8 -> 50.0
            else -> 0.0
        }
    }
}
