package com.playroadwright.map

import android.graphics.Canvas
import android.graphics.Path
import android.graphics.RectF
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.MapPaths
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.scenery.MapArt
import com.playroadwright.game.scenery.PlottedArt
import com.playroadwright.game.scenery.art
import com.playroadwright.game.towns.Camera
import java.lang.ref.WeakReference
import uniffi.roadwright_native.BusShelter
import uniffi.roadwright_native.Coat
import uniffi.roadwright_native.CoatKind
import uniffi.roadwright_native.RaisedDeck
import uniffi.roadwright_native.deckStarts

// An opaque colour from 0xRRGGBB, as the web game and iOS write them.
fun paint(rgb: Int): Int = rgb or (0xFF shl 24)

// The same colour, partly see-through.
fun paint(rgb: Int, alpha: Float): Int = rgb or ((alpha * 255).toInt() shl 24)

// The dark blue of every outline, line and label, as 0xRRGGBB.
const val INK = 0x2b3350

// Draw in metres from here on, as `camera` shows them on a view `width`
// by `height` points. iOS does the same in `transform`.
fun Canvas.look(camera: Camera, width: Float, height: Float) = look(camera, Point(width / 2.0, height / 2.0))

// The same, with the camera's point at `center` instead of the middle.
fun Canvas.look(camera: Camera, center: Point) {
    val zoom = camera.zoom.toFloat()
    translate(center.x.toFloat(), center.y.toFloat())
    scale(zoom, zoom)
    translate(-camera.x.toFloat(), -camera.y.toFloat())
}

// The paths of the newest map, which the play screen, Towns & districts and
// the land sheet share. A big town takes too long to lay out for each. It
// keeps them only for as long as one of these shows them.
class ShapeStore(private val lots: LotArt) {
    @Volatile
    private var last = WeakReference<MapShapes>(null)

    // The paths of this map if they are there. It never waits.
    fun built(paths: MapPaths): MapShapes? = last.get()?.takeIf { it.paths === paths }

    // The paths of this map, laid out now if need be. Away from the main
    // thread, except for the first map of a town.
    @Synchronized
    fun of(paths: MapPaths): MapShapes =
        built(paths) ?: MapShapes(paths, lots, last.get()).also { last = WeakReference(it) }
}

// The drawing half of MapPaths: the decoded lines as paths, built once
// per map change. Nothing here changes afterwards, so the overview worker
// may draw the same paths from its own thread. `earlier` is the map before
// it, to keep what both have. Get one from ShapeStore.
class MapShapes(val paths: MapPaths, private val lots: LotArt, earlier: MapShapes? = null) {
    // One path down the middle of each road.
    val roads: List<Path> = paths.roads.map { it.line.path() }

    // The outline of every road, near and from far away, its surface and
    // its lines. They follow each other in this order.
    internal val kerbs: List<MapCoat>
    internal val farKerbs: List<MapCoat>
    internal val surfaces: List<MapCoat>
    internal val markings: List<MapCoat>

    // The art of each building, or null for one that has none. A map with
    // only homes of one design has the same one many times.
    internal val buildings: List<PlottedArt?> = paths.lots.map { lots.plots.art(it.plot) }

    init {
        val art = lots.map
        val road = art.roads
        val town = paths.snapshot
        // Lanes that split off, and those that change colour, go under the
        // roads they touch. Faster roads cover slower ones.
        class Surface(val order: Int, val width: Float, val colour: Int) {
            val paths = CellPaths()
        }
        val outlines = LinkedHashMap<Float, CellPaths>()
        val plain = HashMap<Triple<Int, Float, Int>, Surface>()
        val blends = mutableListOf<MapCoat>()
        val strips = town.surfaces.toFloatArray()
        var at = 0
        while (at < strips.size) {
            val count = strips[at].toInt()
            val width = strips[at + 2]
            val from = at + 4
            val start = road.surface(strips[at + 1])
            val end = road.surface(strips[at + 3])
            outlines.getOrPut(width) { CellPaths() }.line(strips, from, count)
            if (start === end) {
                val order = if (width < 2 * town.laneWidth) 0 else 1 + road.surfaces.indexOf(start)
                plain.getOrPut(Triple(order, width, start.colour)) { Surface(order, width, start.colour) }
                    .paths.line(strips, from, count)
            } else {
                val last = from + 2 * (count - 1)
                val shader = blend(
                    strips[from], strips[from + 1], strips[last], strips[last + 1], paint(start.colour), paint(end.colour))
                blends += MapCoat(CellPaths().apply { line(strips, from, count) }, start.colour, width = width, blend = shader)
            }
            at = from + 2 * count
        }
        // Where roads meet: the ground between their ends, and a disc that
        // rounds off the outside of a corner. A dead end stops square.
        val patches = town.patches.toFloatArray()
        val meets = road.surfaces.map { CellPaths() }
        val round = CellPaths()
        val near = CellPaths()
        val far = CellPaths()
        at = 0
        while (at < patches.size) {
            val count = patches[at].toInt()
            val radius = patches[at + 1]
            val x = patches[at + 3]
            val y = patches[at + 4]
            val surface = meets[road.surfaces.indexOf(road.surface(patches[at + 2]))]
            round.line(patches, at + 5, count, closed = true)
            near.disc(x, y, radius + road.kerb)
            far.disc(x, y, radius + road.farKerb.width)
            if (count > 2) surface.line(patches, at + 5, count, closed = true)
            if (radius > 0) surface.disc(x, y, radius)
            at += 5 + 2 * count
        }
        val ink = art.colours.ink
        fun kerb(reach: Float, discs: CellPaths) = outlines.map { (width, lines) -> MapCoat(lines, ink, width = width + 2 * reach) } +
            MapCoat(round, ink) + MapCoat(round, ink, width = 2 * reach) + MapCoat(discs, ink)
        kerbs = kerb(road.kerb, near)
        farKerbs = kerb(road.farKerb.width, far)
        surfaces = blends + (0..road.surfaces.size).flatMap { order ->
            plain.values.filter { it.order == order }.map { MapCoat(it.paths, it.colour, width = it.width) } +
                listOfNotNull(meets.getOrNull(order - 1)?.takeUnless { it.isEmpty }?.let { MapCoat(it, road.surfaces[order - 1].colour) })
        }
        markings = markingCoats(town.markings.toFloatArray(), road.markings, light = ::lightLines)
    }

    // From here on, all comes from the scenery, which may still be on its way.
    private val scenery = paths.scenery

    // The fields, water and mountains, then the verges and bridges. Worn
    // ground beside a road is a metre or two wide. Far away it only costs
    // time. The posts of a bridge are smaller still.
    internal val country: List<MapCoat> =
        earlier?.takeIf { it.scenery.country === scenery.country }?.country ?: scenery.country.coats()
    internal val roadside: List<MapCoat> =
        earlier?.takeIf { it.scenery.roadside === scenery.roadside }?.roadside ?: scenery.roadside.coats {
            if (it.kind == CoatKind.DOTS) 1.5f else if (it.alpha > 0.5f && it.alpha < 1) 1f else 0f
        }

    // The roads above the ground, from the lowest level up.
    internal val decks: List<DeckShapes> =
        earlier?.takeIf { it.scenery.decks === scenery.decks }?.decks ?: scenery.decks.map(::deck)

    // Every coat that a picture with this many pixels for each metre lays,
    // of those that fill their paths only when needed.
    internal fun coats(pixelsPerMetre: Float): List<MapCoat> =
        (country + roadside + decks.flatMap { it.shadow + it.coats }).filter { it.from <= pixelsPerMetre }

    // Fill every path now, for the magnifier, which draws on the main thread.
    fun lay() {
        for (coat in coats(Float.MAX_VALUE)) coat.paths.lay()
    }

    // The levels that have a road, from the lowest up.
    val levels: List<Int> = decks.map { it.level }

    // The arrows on the lanes, light and dark, for each level. Those of
    // highways show only with a road tool.
    internal val arrows: List<List<MapCoat>> = arrowCoats(listOfNotNull(scenery.details?.arrows))
    internal val directions: List<List<MapCoat>> = arrowCoats(scenery.details?.directions.orEmpty().map { it.arrows })

    // For each tree x, y, its radius, its kind and its turn.
    val trees: FloatArray = scenery.trees

    // Stands at a bus stop, for those who wait there.
    val shelters: List<BusShelter> = scenery.details?.shelters.orEmpty()

    // The surface is so dark that its lines are light.
    private fun lightLines(speed: Float) = lots.map.roads.surface(speed).ink == lots.map.colours.paper

    private fun deck(deck: RaisedDeck): DeckShapes {
        val coats = deck.coats.coats(pieces = true) + raisedCoats(deck.surfaces) + deck.joins.coats()
        val shadow = deck.shadow.coats(pieces = true)
        return DeckShapes(
            deck.level.toInt(), deck.shadow + deck.coats + deck.joins, shadow, deck.shadowAlpha, coats, markingCoats(deck.lines, lots.map.roads.markings, pieces = true, ::lightLines))
    }

    // Each list has, for each shape, its count of points, 1 for light paint,
    // its deck, and then x, y and a height for each point.
    private fun arrowCoats(lists: List<List<Float>>): List<List<MapCoat>> {
        val colours = lots.map.colours
        val paths = List(deckStarts().size + 1) { List(2) { CellPaths() } }
        for (list in lists) {
            val values = list.toFloatArray()
            var at = 0
            while (at < values.size) {
                val count = values[at].toInt()
                val line = FloatArray(2 * count) { values[at + 3 + it / 2 * 3 + it % 2] }
                // The shapes of an arrow overlap. They must all turn the
                // same way, or they would cut holes in each other.
                if (area(line) < 0) line.reversePoints()
                paths[values[at + 2].toInt()][values[at + 1].toInt()].line(line, 0, count, closed = true)
                at += 3 + 3 * count
            }
        }
        // As much paint as the web lays.
        return paths.map { (dark, light) ->
            listOf(MapCoat(dark, colours.ink, 0.57f, from = 0.8f), MapCoat(light, colours.paper, 0.94f, from = 0.8f))
                .filterNot { it.paths.isEmpty }
        }
    }

    // Twice the area inside a line of x and y pairs, below zero when it
    // turns to the left on the map.
    private fun area(line: FloatArray): Float {
        var sum = 0f
        for (i in line.indices step 2) {
            val next = (i + 2) % line.size
            sum += line[i] * line[next + 1] - line[next] * line[i + 1]
        }
        return sum
    }

    private fun FloatArray.reversePoints() {
        val points = copyOf()
        for (i in indices step 2) {
            this[i] = points[size - 2 - i]
            this[i + 1] = points[size - 1 - i]
        }
    }

    val unlocked: List<RectF> = paths.unlocked.map {
        RectF(it.minX.toFloat(), it.minY.toFloat(), it.maxX.toFloat(), it.maxY.toFloat())
    }

    // The edge of the player's land, or null when all of it is open.
    val boundary: Path? = paths.boundary.takeIf { it.isNotEmpty() }?.let { edges ->
        Path().apply {
            for (i in edges.indices step 4) {
                moveTo(edges[i], edges[i + 1])
                lineTo(edges[i + 2], edges[i + 3])
            }
        }
    }
}

// Roads to show before the map that has them is laid out.
class NewRoads(roads: List<MapPaths.Road>, art: MapArt) {
    private val lines = roads.map { road -> CellPaths().apply { line(road.line, 0, road.line.size / 2) } }
    internal val kerbs = roads.zip(lines) { road, line -> MapCoat(line, art.colours.ink, width = road.width + 2 * art.roads.kerb) }
    internal val surfaces = roads.zip(lines) { road, line ->
        MapCoat(line, art.roads.surface(road.speed).at(maxOf(road.from, road.to)), width = road.width)
    }
}

// One level of raised roads. The shadow goes on as one layer. `from` is
// what Rust gave to paint, less the surfaces and lines, which lie on it.
internal class DeckShapes(
    val level: Int, val from: List<Coat>, val shadow: List<MapCoat>, val shadowAlpha: Float, val coats: List<MapCoat>, val markings: List<MapCoat>,
) {
    // The part of the map that has these roads and their shadow.
    val bounds: Bounds by lazy {
        (coats + shadow).mapNotNull { coat -> coat.paths.bounds?.inset(-coat.width / 2.0, -coat.width / 2.0) }
            .reduceOrNull { all, next -> next.union(all) ?: all } ?: Bounds(0.0, 0.0, 0.0, 0.0)
    }
}

// A path through a line of x and y pairs.
fun FloatArray.path(): Path {
    val path = Path()
    for (i in 0 until size - 1 step 2) {
        if (i == 0) path.moveTo(this[i], this[i + 1]) else path.lineTo(this[i], this[i + 1])
    }
    return path
}
