package com.playroadwright.game.scenery

import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlinx.serialization.Serializable
import uniffi.roadwright_native.LoadingBay
import uniffi.roadwright_native.LotLook
import uniffi.roadwright_native.ParkingLot
import uniffi.roadwright_native.Plot
import uniffi.roadwright_native.lotLook

// The art of one building model: first at the size of the catalogue, then
// at every smaller size that tight land can give it.
@Serializable
class PlotModel(val plots: List<PlotSize>) {
    // The art for a plot this big. A drive and a parking bay keep their
    // size, so there is one for each size the game gives out. A plot of
    // another size, as in an old town, gets the closest one.
    fun of(width: Float, depth: Float): PlotSize = plots.minBy { abs(it.width - width) + abs(it.depth - depth) }
}

@Serializable
class PlotSize(val width: Float, val depth: Float, val seeds: List<Int>, val looks: List<PlotLook>) {
    fun look(look: LotLook): PlotLook = looks[seeds[look.seed.toInt()]]
}

// One of the designs. The entrance is at the bottom and the middle at 0, 0.
// `bays` say where cars stand, all with their nose along `heading`.
@Serializable
class PlotLook(
    val fills: List<PlotFill>,
    val bays: List<FloatArray> = emptyList(), val heading: Float = 0f,
    val loading: FloatArray? = null, val loadingHeading: Float? = null,
) {
    // How far the art and its shadows reach from the middle, whichever way
    // the building faces.
    val reach: Float by lazy(LazyThreadSafetyMode.PUBLICATION) {
        fills.maxOf { fill -> fill.reach + (fill.fall?.let { hypot(it[0], it[1]) } ?: 0f) }
    }
}

// Shapes in one colour. A pitched roof has one for each of the five ways
// that light falls on it. A shadow has `fall`, how far to move it on the
// map. A shape of three numbers is a disc of x, y and radius.
@Serializable
class PlotFill(
    val colour: Int? = null, val front: List<Int>? = null, val side: List<Int>? = null,
    val alpha: Float = 1f, val fall: List<Float>? = null, val polygons: List<FloatArray>,
) {
    fun colour(look: LotLook): Int = colour ?: front?.get(look.front.toInt()) ?: side!![look.side.toInt()]

    // How far the shapes reach from the middle of the plot.
    val reach: Float by lazy(LazyThreadSafetyMode.PUBLICATION) {
        polygons.maxOf { shape ->
            if (shape.size == 3) return@maxOf hypot(shape[0], shape[1]) + shape[2]
            (shape.indices step 2).maxOf { hypot(shape[it], shape[it + 1]) }
        }
    }

    // The longer side of the biggest shape. From far away, shapes smaller
    // than a pixel are not worth painting.
    val size: Float by lazy(LazyThreadSafetyMode.PUBLICATION) {
        polygons.maxOf { shape ->
            if (shape.size == 3) return@maxOf 2 * shape[2]
            fun span(axis: Int): Float {
                val along = shape.filterIndexed { i, _ -> i % 2 == axis }
                return along.max() - along.min()
            }
            maxOf(span(0), span(1))
        }
    }
}

// The art of a building on its plot, and how much to stretch it to fit.
class PlottedArt(val look: PlotLook, val light: LotLook, val scaleX: Float, val scaleY: Float) {
    // How far it reaches from the middle of its plot, in metres.
    val reach: Float get() = look.reach * maxOf(scaleX, scaleY, 1f)
}

fun List<PlotModel>.art(plot: Plot): PlottedArt? {
    val size = getOrNull(plot.model.toInt())?.of(plot.width, plot.depth) ?: return null
    val light = lotLook(plot.design, plot.facing)
    return PlottedArt(size.look(light), light, plot.width / size.width, plot.depth / size.depth)
}

// Where vehicles stand on a building's plot, on the map. `id` is the
// plot's number in what Rust says about parked cars.
fun PlottedArt.parking(plot: Plot, id: UInt): ParkingLot {
    val turn = plot.facing - (Math.PI / 2).toFloat()
    val cos = cos(turn)
    val sin = sin(turn)
    fun x(at: FloatArray) = plot.x + at[0] * scaleX * cos - at[1] * scaleY * sin
    fun y(at: FloatArray) = plot.y + at[0] * scaleX * sin + at[1] * scaleY * cos
    val bays = FloatArray(look.bays.size * 2)
    look.bays.forEachIndexed { i, bay ->
        bays[2 * i] = x(bay)
        bays[2 * i + 1] = y(bay)
    }
    val loading = look.loading?.let { LoadingBay(x(it), y(it), (look.loadingHeading ?: look.heading) + turn) }
    return ParkingLot(id, look.heading + turn, bays, loading)
}
