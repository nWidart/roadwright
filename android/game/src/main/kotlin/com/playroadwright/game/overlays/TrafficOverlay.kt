package com.playroadwright.game.overlays

import com.playroadwright.game.MapPaths
import com.playroadwright.game.inspection.point
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MIN_ZOOM
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.bounds
import com.playroadwright.game.towns.Camera
import uniffi.roadwright_native.FreightLayer
import uniffi.roadwright_native.FreightLink
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.TrafficLayer
import uniffi.roadwright_native.parkRadius

// Read shapes only when a layer opens or the map changes. Keep the
// simulation's index for each line, even when a bridge has to be drawn out
// of order. The app turns the lines into paths. `map` is the map they were
// read from: they fit no other.
class OverlayGeometry(game: Game, layer: MapLayer, val map: MapPaths) {
    // A road or a lane as x and y pairs, `width` metres wide.
    class Line(val width: Double, val points: FloatArray, val bounds: Bounds) {
        // Never thinner than 2.5 points on the screen.
        fun strokeWidth(zoom: Double): Double = maxOf(width, 2.5 / zoom)
    }

    val lines: List<Line>
    // The lines of each level, from the ground up. A level without a road
    // has an empty list.
    val decks: List<List<Int>>
    val buildings: List<Float> = map.snapshot.buildings
    // The model of a park, whose reach the happiness layer shows.
    val park: UInt? = if (layer == MapLayer.MOOD) game.buildingCatalogue().firstOrNull { it.name == "Park" }?.model else null
    // How far a park reaches, in metres.
    val parkReach: Float = if (park != null) parkRadius() else 0f

    init {
        val levels: List<Float>
        when (layer) {
            MapLayer.CONGESTION -> {
                lines = map.roads.map { Line(it.width.toDouble(), it.line, it.line.bounds()) }
                levels = game.roadLevels()
            }
            MapLayer.FLOW, MapLayer.USAGE -> {
                val lanes = game.trafficLanes()
                levels = lanes.levels
                val all = lanes.lines
                val found = mutableListOf<Line>()
                var i = 0
                while (i < all.size) {
                    val count = all[i].toInt()
                    val points = FloatArray(count * 2) { all[i + 1 + it] }
                    found += Line(0.8 * lanes.width, points, points.bounds())
                    i += 1 + 2 * count
                }
                lines = found
            }
            else -> {
                lines = emptyList()
                levels = emptyList()
            }
        }
        val byLevel = levels.indices.groupBy { levels[it].toInt() }
        decks = (0..(byLevel.keys.maxOrNull() ?: -1)).map { byLevel[it].orEmpty() }
    }
}

// One reading of a map layer: the band of each road, lane, plot, link or
// commute, how many fall in each band, and the band the key filters on.
// Make it off the main thread: it reads Rust. Ported from the iOS
// TrafficOverlay.
class TrafficOverlay private constructor(
    val layer: MapLayer,
    val geometry: OverlayGeometry,
    val groups: List<Int>,
    val counts: List<Int>,
    val filter: Int?,
    // The match that Find next showed last.
    val selected: Int?,
    val survey: DemandSurvey?,
    val freight: FreightLayer?,
    // Noise and air show as a field over the ground. The plots only take
    // their colour while one band is open, or in a town with the old rules.
    val hasField: Boolean = false,
) {
    // The field shows in place of the plots.
    val showsField: Boolean get() = hasField && filter == null

    // The layer lies on the lanes, under the vehicles.
    val coversLanes: Boolean get() = layer == MapLayer.CONGESTION || layer == MapLayer.FLOW || layer == MapLayer.USAGE

    // What the links of the picked building carry, by its link. Empty
    // while the layer shows the whole town.
    val captions: List<String?> by lazy {
        val freight = freight?.takeIf { it.focused } ?: return@lazy emptyList()
        freight.links.indices.map { i -> freight.links[i].caption.takeIf { it.isNotEmpty() && visible(i) } }
    }

    fun visible(i: Int): Boolean = groups[i] >= 0 && (filter == null || groups[i] == filter)

    // Keep a selected commute's neighbourhood size fixed as the camera moves.
    fun surveySize(zoom: Double): Double =
        if (survey != null && selected != null) survey.size else DemandSurvey.districtSize(zoom)

    // The next match of the filter and the camera that shows it on a
    // screen `width` by `height` points. Null when nothing matches.
    fun findNext(width: Double, height: Double, zoom: Double): Pair<TrafficOverlay, Camera>? {
        val filter = filter ?: return null
        if (counts[filter] <= 0) return null
        val start = (selected ?: -1) + 1
        val i = (start until groups.size).firstOrNull { groups[it] == filter } ?: groups.indexOf(filter)
        if (i < 0) return null
        val next = TrafficOverlay(layer, geometry, groups, counts, filter, i, survey, freight, hasField)
        val box = when {
            survey != null -> survey.corridors[i].members.values.fold(Bounds.EMPTY) { box, marker ->
                box.union(Bounds.around(marker.at.x, marker.at.y, 0.0))!!
            }
            freight != null -> {
                val link = freight.links[i]
                Bounds(
                    minOf(link.fromX, link.toX).toDouble(), minOf(link.fromY, link.toY).toDouble(),
                    maxOf(link.fromX, link.toX).toDouble(), maxOf(link.fromY, link.toY).toDouble())
            }
            else -> {
                val p = position(i)
                return next to Camera(p.x, p.y, maxOf(2.0, zoom))
            }
        }
        val fit = minOf(width / maxOf(1.0, box.width), height / maxOf(1.0, box.height))
        return next to Camera(box.midX, box.midY, maxOf(MIN_ZOOM, minOf(3.0, fit * 0.75)))
    }

    // Without the mark of Find next.
    fun unmarked() = TrafficOverlay(layer, geometry, groups, counts, filter, null, survey, freight, hasField)

    // Where a road, a lane or a plot sits: the middle of its line, or the
    // plot's centre.
    fun position(i: Int): Point {
        if (geometry.lines.isEmpty()) return geometry.buildings.point(i * 6)
        val points = geometry.lines[i].points
        val count = points.size / 2
        val a = (count - 1) / 2
        val b = count / 2
        return Point(
            (points[2 * a] + points[2 * b]) / 2.0, (points[2 * a + 1] + points[2 * b + 1]) / 2.0)
    }

    companion object {
        // Read `layer` from the town. `previous` keeps its shapes, and a
        // survey that the workers have not changed, and its selection when
        // the filter stays. It is ignored when it was read from another map.
        fun read(
            game: Game, layer: MapLayer, map: MapPaths, previous: TrafficOverlay?, filter: Int?, size: Double,
        ): TrafficOverlay {
            // Shapes, a survey and a selection fit only the map they came from.
            val same = previous?.takeIf { it.geometry.map === map }
            val geometry = same?.geometry ?: OverlayGeometry(game, layer, map)
            val scale = layer.scale
            var demand: DemandSurvey? = null
            var supply: FreightLayer? = null
            val groups: List<Int> = when (layer) {
                MapLayer.CONGESTION -> game.trafficValues(TrafficLayer.CONGESTION).map(scale::group)
                MapLayer.FLOW -> game.trafficValues(TrafficLayer.FLOW).map(scale::group)
                MapLayer.USAGE -> game.trafficValues(TrafficLayer.USAGE).map(scale::group)
                MapLayer.MOOD -> game.homeMoods().map(scale::group)
                MapLayer.ACCESS, MapLayer.NOISE, MapLayer.AIR -> {
                    val values = game.plotEffects()
                    val field = if (layer == MapLayer.ACCESS) 0 else if (layer == MapLayer.NOISE) 1 else 2
                    (field until values.size step 3).map { scale.group(values[it]) }
                }
                MapLayer.LOGISTICS -> {
                    val data = game.freightLinks()
                    supply = data
                    data.links.map { it.state.toInt() }
                }
                MapLayer.DEMAND, MapLayer.LIVE -> {
                    val workers = game.workerTrips()
                    val live = layer == MapLayer.LIVE
                    val kept = same?.survey
                    if (kept != null && kept.size == size && filter == same.filter && kept.matches(workers, live)) {
                        demand = kept
                        same.groups
                    } else {
                        val data = DemandSurvey(geometry.buildings, workers, live, size, filter)
                        demand = data
                        data.corridors.map { it.key.band }
                    }
                }
            }
            val counts = demand?.counts ?: IntArray(scale.bands.size).also { totals ->
                for (group in groups) if (group >= 0) totals[group] += 1
            }.toList()
            var selected: Int? = null
            val index = same?.selected
            if (same != null && filter == same.filter && index != null) {
                val old = same.survey
                if (demand != null && old != null) {
                    val key = old.corridors[index].key
                    selected = demand.corridors.indexOfFirst { it.key == key }.takeIf { it >= 0 }
                } else if (supply != null) {
                    // The links change with the town and with the building
                    // on the card, so the number of a link says nothing.
                    val link = same.freight!!.links[index]
                    selected = supply.links.indices.firstOrNull { groups[it] == filter && supply.links[it].joins(link) }
                } else if (index in groups.indices && groups[index] == filter && same.groups.size == groups.size) {
                    selected = index
                }
            }
            return TrafficOverlay(
                layer, geometry, groups, counts, filter, selected, demand, supply,
                hasField = layer.field != null && game.generatedPlay())
        }
    }
}

// The same line on the map, whatever it carries now.
private fun FreightLink.joins(other: FreightLink): Boolean =
    fromX == other.fromX && fromY == other.fromY && toX == other.toX && toY == other.toY &&
        controlX == other.controlX && controlY == other.controlY
