package com.playroadwright

import android.graphics.Canvas
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.VehicleLevels
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.scenery.StreetScene
import com.playroadwright.junctions.JunctionMap
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import uniffi.roadwright_native.Status

// Draws what stands and drives on the streets, in metres: vehicles, parked
// cars, closed buildings, bus shelters, signs and signal lamps. The map and
// the magnifier each have one. Use it from one thread only.
class StreetTraffic(private val lots: LotArt) {
    private val vehicles by lazy(LazyThreadSafetyMode.NONE) { VehicleLayer(lots.vehicles) }
    private val shelters by lazy(LazyThreadSafetyMode.NONE) { ShelterLayer(lots.map.shelters, lots.shelters) }
    private val art = MapArtwork(lots)
    private val signs = JunctionMap(lots)
    private val levels = VehicleLevels()

    // Call this when a sprite in its right size has come.
    fun watch(redraw: () -> Unit) = lots.sprites.forEach { it.watchers += redraw }

    fun unwatch(redraw: () -> Unit) = lots.sprites.forEach { it.watchers -= redraw }

    // `deck` draws the raised roads of a level, and what a tool or a map
    // layer shows on them. Its vehicles come next, then `over`, for what a
    // map layer lays over them, also on the ground. The signs come after all
    // the levels. `blend` is as in VehiclePose.
    fun draw(
        canvas: Canvas, shapes: MapShapes?, streets: StreetScene.Look?, status: Status?, zoom: Double, blend: Float,
        density: Float, over: ((Canvas, Int, Float) -> Unit)? = null, deck: (Int) -> Unit,
    ) {
        val decks = status?.let { levels.place(it.raised, it.positions.size / VehiclePose.STRIDE, blend) }
        fun drive(level: Int) {
            status?.let { vehicles.draw(canvas, it.positions, it.motion, zoom, blend, decks, level) }
        }
        drive(0)
        streets?.let { vehicles.draw(canvas, it.parked.positions, it.parked.motion, zoom, blend, brakes = false) }
        val near = zoom.toFloat()
        shapes?.let { map ->
            for (place in map.paths.scenery.closed) map.paths.lots.getOrNull(place)?.let { art.closed(canvas, it.plot) }
            over?.invoke(canvas, 0, near)
            for (level in map.levels) {
                deck(level)
                drive(level)
                over?.invoke(canvas, level, near)
            }
            shelters.draw(canvas, streets?.shelters ?: map.shelters, streets?.queues.orEmpty(), near, density)
            signs.controls(map.paths.signs, canvas, near)
        }
        status?.let { signs.controls(it.lamps, canvas, near) }
    }
}
