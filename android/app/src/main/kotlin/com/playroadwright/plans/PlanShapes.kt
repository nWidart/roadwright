package com.playroadwright.plans

import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.game.plans.PlanLine
import com.playroadwright.game.scenery.MapArt
import com.playroadwright.map.MapCoat
import com.playroadwright.map.markingCoats
import com.playroadwright.map.paint
import com.playroadwright.map.path
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import uniffi.roadwright_native.FinishedPlan
import uniffi.roadwright_native.PlannedBusLane
import uniffi.roadwright_native.PlannedRoad

// A preview of a road as it will look, laid out once for each preview so
// that drawing it makes nothing new. It has the coats in the order of the
// web's map/road-plans.ts. `lane` is the width of a lane. `refused` shows
// a plan as refused that Rust would build but the tool does not.
internal class PlanShapes(val plan: FinishedPlan, val art: MapArt, private val lane: Float, private val refused: Boolean = false) {
    // One coat. Its width is in metres, plus `rims` times the outline, which
    // stays wide enough to see from afar, plus `points` on the screen.
    // Without a width it is filled.
    class Coat(
        val path: Path, val colour: Int, val width: Float, val rims: Float = 0f, val points: Float = 0f,
        val cap: Paint.Cap = Paint.Cap.BUTT,
    )

    // A bar across a lane or a road with a tick at each kerb, from x, y
    // along dx, dy.
    class Bar(val x: Float, val y: Float, val dx: Float, val dy: Float, val width: Float, val colour: Int)

    private val ink = paint(art.colours.ink)

    // The roads of one level, then the lines on them and the arrows.
    class Level(val roads: List<Coat>, val markings: List<MapCoat>, val arrows: List<Coat>)

    val bridges: List<Coat>
    val levels: List<Level>
    // Added lanes and bus lanes, on top of the roads they belong to.
    val lanes: List<Coat>
    val turns: List<Coat>
    val ruler: FloatArray = plan.ruler.toFloatArray()
    val bars: List<Bar>
    val marks: FloatArray = plan.marks.toFloatArray()

    init {
        bridges = bridges(plan.bridges.toFloatArray())
        levels = roads(plan.roads)
        val strips = mutableListOf<Coat>()
        for (slip in plan.slips) {
            if (slip.points.size < 4) continue
            val fill = if (refuses(slip.outline)) FLAT else surface(slip.speed, slip.height)
            strips += strip(slip.points.toFloatArray().path(), paint(outline(slip.outline)), fill)
        }
        val ends = mutableListOf<Bar>()
        for (lane in plan.busLanes) strips += bus(lane, ends)
        lanes = strips
        turns = listOf(false, true).flatMap { added ->
            val same = plan.turns.filter { it.added == added }
            val first = same.firstOrNull() ?: return@flatMap emptyList()
            val path = Path()
            for (turn in same) path.addPath(turn.points.toFloatArray().path())
            listOf(
                Coat(path, paint(art.colours.ink, 0.45f), 0f, points = 3.5f, cap = Paint.Cap.ROUND),
                Coat(path, paint(first.colour.toInt(), 0.95f), 0f, points = 2f, cap = Paint.Cap.ROUND))
        }
        for (slip in plan.slips) ends += Bar(slip.x, slip.y, slip.outX, slip.outY, lane, paint(outline(slip.outline)))
        plan.widthBar?.let {
            val colour = plan.roads.firstOrNull()?.outline ?: PLAN.toUInt()
            ends += Bar(it.x, it.y, it.outX, it.outY, it.width, paint(outline(colour)))
        }
        bars = ends
    }

    private fun outline(colour: UInt): Int = if (refused) art.colours.refused else colour.toInt()

    private fun refuses(colour: UInt) = outline(colour) == art.colours.refused

    // The surface gets the tint of its level, and a mix on the way up.
    private fun surface(speed: Float, height: Float): Int {
        val surface = art.roads.surface(speed)
        val low = height.toInt().coerceIn(0, surface.raised.size)
        val high = min(low + 1, surface.raised.size)
        return paint(mix(surface.at(low), surface.at(high), (height - low).coerceIn(0f, 1f)))
    }

    // One road on one level.
    private class Span(val road: PlannedRoad, val line: PlanLine, val refused: Boolean)

    // A part of it with one shade. `deck` is how far the deck shows on each side.
    private class Piece(val span: Span, val line: FloatArray, val height: Float, val deck: Float) {
        val width: Float get() = span.road.width
    }

    // Lower roads come first. The outlines of a level lie under all its
    // surfaces, so a grid or a junction reads as one piece of road.
    private fun roads(roads: List<PlannedRoad>): List<Level> {
        val lines = roads.map { Span(it, PlanLine.of(it.points, it.heights, if (it.strip) 0f else it.shift), refuses(it.outline)) }
            .filter { it.line.count > 1 }
            // A refused road is flat, so that it never looks built.
            .map { it to if (it.refused) 0..0 else it.line.levels }
        val kerb = art.roads.kerb
        return (0..PlanLine.HIGHEST).map { level ->
            val coats = mutableListOf<Coat>()
            // The whole shadow falls before the ramp is painted, or the high
            // half would put a dark bar on the low half.
            val shadows = lines.filter { (_, levels) -> levels.first == level && levels.last > 0 }
                .map { (span) -> Piece(span, span.line.shadow(), 0f, DECK) }
            coats.lay(shadows, paint(art.colours.ink, 0.384f)) { it.width + 2 * (it.deck + kerb) }
            val spans = lines.flatMap { (span, levels) ->
                when {
                    level !in levels -> emptyList()
                    levels.first == levels.last -> listOf(span)
                    else -> span.line.stretches(level).map { Span(span.road, it, false) }
                }
            }
            if (level > 0) coats += pillars(spans)
            val pieces = spans.flatMap { span ->
                if (span.refused) listOf(Piece(span, span.line.flat(), 0f, 0f))
                else span.line.runs().map { Piece(span, it.line, it.height, if (level > 0) DECK * min(1f, it.height / PILLAR_FROM) else 0f) }
            }
            val sound = pieces.filterNot { it.span.refused }
            coats.lay(pieces, ink, rims = 2f) { it.width + 2 * (it.deck + kerb) }
            for ((colour, same) in sound.groupBy { it.span.road.outline }) {
                coats.lay(same, paint(colour.toInt()), rims = 1.2f) { it.width + 2 * (it.deck + kerb) }
            }
            coats.lay(pieces.filter { it.deck > 0 }, paint(art.colours.bridge)) { it.width + 2 * it.deck }
            coats.lay(pieces, ink) { it.width + 1.2f * kerb }
            for ((colour, same) in pieces.groupBy { if (it.span.refused) FLAT else surface(it.span.road.speed, it.height) }) {
                coats.lay(same, colour) { it.width }
            }
            Level(coats, lines(spans), arrows(spans))
        }
    }

    // One coat for all lines of one width, which costs less to draw.
    private inline fun MutableList<Coat>.lay(pieces: List<Piece>, colour: Int, rims: Float = 0f, width: (Piece) -> Float) {
        for ((wide, same) in pieces.groupBy { width(it) }) {
            this += Coat(Path().apply { for (piece in same) addPath(piece.line.path()) }, colour, wide, rims)
        }
    }

    private fun pillars(spans: List<Span>): List<Coat> {
        val legs = Path()
        for (span in spans) {
            val side = span.road.width / 2 + DECK / 2
            span.line.walk(PILLAR_EVERY / 2, PILLAR_EVERY) { x, y, height, dx, dy ->
                if (height < PILLAR_FROM) return@walk
                for (out in floatArrayOf(side, -side)) {
                    legs.moveTo(x - dy * out, y + dx * out)
                    legs.lineTo(x - dy * out + height * PlanLine.FALL, y + dx * out + height * PlanLine.FALL)
                }
            }
        }
        if (legs.isEmpty) return emptyList()
        return listOf(
            Coat(legs, ink, PILLAR + 2 * art.roads.kerb, cap = Paint.Cap.ROUND),
            Coat(legs, paint(art.colours.pillar), PILLAR, cap = Paint.Cap.ROUND))
    }

    // The centre, lane, shoulder and edge lines of the finished road. Stop
    // lines and turn arrows belong to the junction, once it stands.
    private fun lines(spans: List<Span>): List<MapCoat> {
        val values = mutableListOf<Float>()
        for (span in spans) {
            val road = span.road
            if (road.strip || span.refused) continue
            fun stripe(kind: Int, offset: Float) {
                values += span.line.count.toFloat()
                values += kind.toFloat()
                values += road.speed
                for (v in span.line.moved(offset).flat()) values += v
            }
            if (road.shoulder) stripe(SHOULDER, (lane - road.width) / 2)
            for (i in (if (road.shoulder) 2 else 1) until road.lanes) {
                stripe(if (i == road.backward.toInt()) CENTRE else LANE, i * lane - road.width / 2)
            }
            if ((road.speed * 3.6f).roundToInt() >= 90) {
                stripe(EDGE, 0.5f - road.width / 2)
                stripe(EDGE, road.width / 2 - 0.5f)
            }
        }
        return markingCoats(values.toFloatArray(), art.roads.markings, light = ::lit)
    }

    private val PlannedRoad.lanes: Int get() = (width / lane).roundToInt()

    // Which way a one-way road runs, on its middle lane or the one just
    // right of the middle.
    private fun arrows(spans: List<Span>): List<Coat> {
        val light = Path()
        val dark = Path()
        for (span in spans) {
            val road = span.road
            if (road.backward > 0u) continue
            val line = span.line.moved(if (road.strip || road.lanes % 2 == 1) 0f else lane / 2)
            arrows(line, if (lit(road.speed)) light else dark)
        }
        return listOf(dark to art.colours.ink, light to art.colours.paper).filterNot { it.first.isEmpty }
            .map { (path, colour) -> Coat(path, paint(colour, 0.95f), 0f) }
    }

    // The surface is so dark that its lines are light.
    private fun lit(speed: Float) = art.roads.surface(speed).ink == art.colours.paper

    // Frequent, so that a short plan shows its direction too.
    private fun arrows(line: PlanLine, into: Path) = line.walk(8f, 24f) { x, y, _, dx, dy ->
        for (i in ARROW.indices step 2) {
            val u = x + dx * ARROW[i] - dy * ARROW[i + 1]
            val v = y + dy * ARROW[i] + dx * ARROW[i + 1]
            if (i == 0) into.moveTo(u, v) else into.lineTo(u, v)
        }
        into.close()
    }

    private fun strip(path: Path, edge: Int, fill: Int) = listOf(Coat(path, edge, lane, points = 3f), Coat(path, fill, lane))

    // A lane for buses, with a bar at each end.
    private fun bus(planned: PlannedBusLane, ends: MutableList<Bar>): List<Coat> {
        val line = PlanLine.of(planned.points, planned.heights)
        if (line.count < 2) return emptyList()
        val points = line.flat()
        for ((end, next) in listOf(0 to 2, points.size - 2 to points.size - 4)) {
            val dx = points[next] - points[end]
            val dy = points[next + 1] - points[end + 1]
            val length = hypot(dx, dy)
            val outX = -dy / length
            val outY = dx / length
            ends += Bar(points[end] - outX * lane / 2, points[end + 1] - outY * lane / 2, outX, outY, lane, ink)
        }
        val fill = if (refuses(planned.colour)) FLAT else paint(planned.colour.toInt())
        val edge = if (refuses(planned.colour)) art.colours.refused else PLAN
        val arrows = Path().also { arrows(line, it) }
        return strip(points.path(), paint(edge), fill) + Coat(arrows, paint(0xffffff), 0f)
    }

    // Stretches over water, with a rail on each side.
    private fun bridges(rows: FloatArray): List<Coat> {
        val posts = Path()
        val kerb = art.roads.kerb
        val lines = mutableListOf<Pair<Path, Float>>()
        var at = 0
        while (at < rows.size) {
            val count = rows[at].toInt()
            val width = rows[at + 1]
            val points = rows.copyOfRange(at + 2, at + 2 + 2 * count)
            lines += points.path() to width
            val rail = width / 2 + kerb + (DECK - kerb) / 2
            PlanLine.of(points.asList(), emptyList()).walk(1.5f, 4f) { x, y, _, dx, dy ->
                for (side in floatArrayOf(rail, -rail)) posts.addCircle(x - dy * side, y + dx * side, 0.38f, Path.Direction.CW)
            }
            at += 2 + 2 * count
        }
        if (lines.isEmpty()) return emptyList()
        return lines.map { (path, width) -> Coat(path, ink, width + 2 * (DECK + kerb)) } +
            lines.map { (path, width) -> Coat(path, paint(art.colours.bridge), width + 2 * DECK) } + Coat(posts, ink, 0f)
    }

    companion object {
        // The edge of a plan, as 0xRRGGBB.
        const val PLAN = 0x43d9ff
        // A refused road keeps one flat colour.
        val FLAT = paint(0xde4946)
        const val DECK = 1.2f
        private const val PILLAR = 1.3f
        private const val PILLAR_EVERY = 26f
        private const val PILLAR_FROM = 0.35f
        // The kinds of lines, as the map has them.
        private const val CENTRE = 0
        private const val LANE = 2
        private const val SHOULDER = 5
        private const val EDGE = 6
        private val ARROW = floatArrayOf(
            -2.2f, -0.3f, 0.6f, -0.3f, 0.6f, -0.9f, 2.3f, 0f, 0.6f, 0.9f, 0.6f, 0.3f, -2.2f, 0.3f)

        // A colour `share` of the way from `a` to `b`, as 0xRRGGBB.
        fun mix(a: Int, b: Int, share: Float): Int {
            var mixed = 0
            for (at in intArrayOf(16, 8, 0)) {
                val from = a shr at and 255
                val to = b shr at and 255
                mixed = mixed or ((from + (to - from) * share).roundToInt() shl at)
            }
            return mixed
        }
    }
}
