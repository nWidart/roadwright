package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MapImageRegion
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.bounds
import com.playroadwright.game.scenery.Scenery
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.hypot
import uniffi.roadwright_native.Plot
import uniffi.roadwright_native.TownMap

// Decode the Rust snapshot once per map change. Moving vehicles arrive
// separately. Nothing here changes after the constructor, so the overview
// worker may read it from its own thread. A line is a list of x and y
// pairs. The app turns the lines into paths: a plain JVM has none.
//
// `scenery` is what the map draws around the roads and buildings.
class MapPaths(val snapshot: TownMap, val scenery: Scenery = Scenery.NONE) {
    class Lot(val plot: Plot, val bounds: Bounds)

    class Terrain(val kind: Int, val width: Float, val line: FloatArray, val bounds: Bounds)

    // `bounds` reaches past the kerb. `from` and `to` are the levels of the two ends.
    class Road(
        val speed: Float, val width: Float, val line: FloatArray, val bounds: Bounds, val from: Int, val to: Int,
    )

    class Marking(val kind: Int, val speed: Float, val line: FloatArray, val bounds: Bounds)

    data class End(val x: Float, val y: Float, val level: Int)

    val lots: List<Lot>
    val terrain: List<Terrain>
    val roads: List<Road>
    val markings: List<Marking>
    // Where a road stops without meeting another.
    val ends: List<End>
    // The edge of the land the player owns: x and y of both ends of each piece.
    val boundary: FloatArray
    val directions: List<RoadArrow>
    // The tiles the player owns. Empty when all of the land is open.
    val unlocked: List<Bounds>
    // x, y and radius of each tree.
    val trees: FloatArray = snapshot.trees.toFloatArray()
    // Kind, x, y, angle, elevation and lane of each sign.
    val signs: FloatArray = snapshot.signs.toFloatArray()
    // Some land is still locked. The map shades it.
    val locked: Boolean = snapshot.tiles[0] == 1f

    init {
        val buildings = snapshot.buildings
        lots = (buildings.indices step 6).map { i ->
            val plot = Plot(
                design = (scenery.designs.ifEmpty { snapshot.orbit?.designs.orEmpty() }).getOrNull(i / 6) ?: 0,
                x = buildings[i], y = buildings[i + 1], facing = buildings[i + 2],
                width = buildings[i + 4], depth = buildings[i + 5], model = buildings[i + 3].toUInt())
            // The art extends one metre beyond each side. Include all
            // corners even when the building faces a diagonal street.
            val r = hypot(plot.width + 2.0, plot.depth + 2.0) / 2
            Lot(plot, Bounds.around(plot.x.toDouble(), plot.y.toDouble(), r))
        }

        val land = snapshot.terrain
        val ground = mutableListOf<Terrain>()
        var i = 0
        while (i < land.size) {
            val count = land[i + 2].toInt()
            val line = land.line(i + 3, count)
            ground += Terrain(land[i].toInt(), land[i + 1], line, line.bounds())
            i += 3 + count * 2
        }
        // Fertile soil can overlap a river. Draw the water over it.
        terrain = ground.sortedBy { if (it.kind == 3) -1 else it.kind }

        val levels = snapshot.levels
        val degree = LinkedHashMap<End, Int>()
        val streets = snapshot.roads
        val built = mutableListOf<Road>()
        val arrows = mutableListOf<RoadArrow>()
        i = 0
        while (i < streets.size) {
            val count = streets[i].toInt()
            val index = built.size
            val from = levels[2 * index].toInt()
            val to = levels[2 * index + 1].toInt()
            val line = streets.line(i + 3, count)
            // A road with no points has no ends to meet.
            if (line.isNotEmpty()) {
                degree.merge(End(line[0], line[1], from), 1, Int::plus)
                degree.merge(End(line[line.size - 2], line[line.size - 1], to), 1, Int::plus)
            }
            if (snapshot.oneWay[index]) RoadArrow.of(line)?.let { arrows += it }
            val width = streets[i + 2]
            val radius = (width + 3.0) / 2
            built += Road(streets[i + 1], width, line, line.bounds().inset(-radius, -radius), from, to)
            i += 3 + count * 2
        }
        roads = built
        directions = arrows
        ends = degree.filterValues { it == 1 }.keys.toList()

        val tiles = snapshot.tiles
        unlocked = if (!locked) emptyList() else (snapshot.unlocked.indices step 2).map { tile ->
            val size = tiles[3].toDouble()
            Bounds.around(
                tiles[1] + size * snapshot.unlocked[tile], tiles[2] + size * snapshot.unlocked[tile + 1], size / 2)
        }
        boundary = outerEdges(unlocked)

        val paint = snapshot.markings
        val lines = mutableListOf<Marking>()
        i = 0
        while (i < paint.size) {
            val count = paint[i].toInt()
            val line = paint.line(i + 3, count)
            // Even the widest bus stripe is under two metres at zoom 0.65.
            lines += Marking(paint[i + 1].toInt(), paint[i + 2], line, line.bounds().inset(-1.0, -1.0))
            i += 3 + count * 2
        }
        markings = lines
    }

    // What a new town shows when it opens: its roads and buildings, with
    // some room around them.
    val openingFrame: Bounds
        get() {
            var frame: Bounds? = null
            for (road in roads) frame = road.bounds.union(frame)
            for (lot in lots) frame = lot.bounds.union(frame)
            if (frame != null) return frame.inset(-48.0, -48.0)
            val tile = snapshot.tiles
            return Bounds.around(tile[1].toDouble(), tile[2].toDouble(), tile[3] / 2.0)
        }

    // A single, fixed-size image covers the whole town. Beyond its edges
    // there is only grass, shaded if the town has locked land.
    val overview: MapImageRegion
        get() {
            var world: Bounds? = null
            for (road in roads) world = road.bounds.union(world)
            for (piece in terrain) {
                val bank = piece.width / 2.0 + 5
                world = piece.bounds.inset(-bank, -bank).union(world)
            }
            for (i in trees.indices step 3) {
                world = Bounds.around(trees[i].toDouble(), trees[i + 1].toDouble(), trees[i + 2] + 2.0).union(world)
            }
            for (lot in lots) world = lot.bounds.union(world)
            for (tile in unlocked) world = tile.union(world)
            val all = (world ?: Bounds(0.0, 0.0, 0.0, 0.0)).inset(-8.0, -8.0)
            val limit = MapImageRegion.SIDE.toDouble()
            val scale = minOf(1.0, limit / maxOf(all.width, all.height))
            return MapImageRegion(
                all, minOf(limit, ceil(all.width * scale)).toInt(), minOf(limit, ceil(all.height * scale)).toInt())
        }

    // The roads that lie where the map before an edit had none. A road that
    // the edit only cut in two is not one of them.
    fun roadsSince(before: MapPaths): List<Road> {
        val known = before.roads.mapTo(HashSet()) { it.line.contentHashCode() }
        return roads.filter { road ->
            if (road.line.size < 4 || road.line.contentHashCode() in known) return@filter false
            // A point halfway along the road, on the middle of a piece.
            val at = road.line.size / 4 * 2
            val x = (road.line[at - 2] + road.line[at]) / 2
            val y = (road.line[at - 1] + road.line[at + 1]) / 2
            before.roads.none { it.from == road.from && it.to == road.to && it.passes(x, y) }
        }
    }

    private fun Road.passes(x: Float, y: Float): Boolean {
        if (x < bounds.minX || x > bounds.maxX || y < bounds.minY || y > bounds.maxY) return false
        for (i in 0..line.size - 4 step 2) {
            val dx = line[i + 2] - line[i]
            val dy = line[i + 3] - line[i + 1]
            val length = dx * dx + dy * dy
            val t = if (length == 0f) 0f else (((x - line[i]) * dx + (y - line[i + 1]) * dy) / length).coerceIn(0f, 1f)
            if (hypot(line[i] + t * dx - x, line[i + 1] + t * dy - y) < 0.5f) return true
        }
        return false
    }

    companion object {
        private fun outerEdges(tiles: List<Bounds>): FloatArray {
            val edges = mutableListOf<Float>()
            for (tile in tiles) {
                val corners = listOf(
                    Point(tile.minX, tile.minY), Point(tile.maxX, tile.minY),
                    Point(tile.maxX, tile.maxY), Point(tile.minX, tile.maxY))
                for ((n, a) in corners.withIndex()) {
                    val b = corners[(n + 1) % 4]
                    // Reflect the tile centre across this edge.
                    val neighbour = Point(a.x + b.x - tile.midX, a.y + b.y - tile.midY)
                    if (tiles.none { it.contains(neighbour) }) {
                        edges += listOf(a.x.toFloat(), a.y.toFloat(), b.x.toFloat(), b.y.toFloat())
                    }
                }
            }
            return edges.toFloatArray()
        }
    }
}

// The arrow in the middle of a one-way road. The simulation orders the
// centre line in the direction of traffic.
class RoadArrow(val x: Float, val y: Float, val angle: Float, val length: Float) {
    companion object {
        fun of(line: FloatArray): RoadArrow? {
            val count = line.size / 2
            if (count < 2) return null
            val middle = 2 * (count / 2)
            val ax = line[middle - 2]
            val ay = line[middle - 1]
            val bx = line[middle]
            val by = line[middle + 1]
            val length = hypot(line[line.size - 2] - line[0], line[line.size - 1] - line[1])
            val angle = atan2(by - ay, bx - ax)
            return if (count % 2 == 0) {
                RoadArrow((ax + bx) / 2, (ay + by) / 2, angle, length)
            } else {
                RoadArrow(bx, by, angle, length)
            }
        }
    }
}

// Copy `count` points out of a list from Rust.
private fun List<Float>.line(offset: Int, count: Int) = FloatArray(count * 2) { this[offset + it] }
