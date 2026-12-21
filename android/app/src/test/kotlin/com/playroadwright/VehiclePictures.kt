package com.playroadwright

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.fitting
import com.playroadwright.game.towns.Camera
import org.junit.Test

// Alderhaven in the evening, as the map benchmark plays it, at the zooms
// where vehicles are drawn in different ways: as sprites, tiny over the
// whole town, small at 0.3 and 1, and at 2, the closest zoom drawn with
// sprites; then one by one with brake lights at 4.
class VehiclePictures : Pictures() {
    @Test fun vehiclesWhole() = picture("vehicles-whole") {
        evening()
        // The whole town fitted to the map, in points.
        val map = overview!!
        val density = activity.resources.displayMetrics.density.toDouble()
        session.camera = Camera.fitting(session.map!!.openingFrame, Bounds.of(0.0, 0.0, map.width / density, map.height / density))
    }

    @Test fun vehiclesFar() = picture("vehicles-far") { evening(0.3) }

    @Test fun vehiclesMiddle() = picture("vehicles-middle") { evening(1.0) }

    @Test fun vehiclesNear() = picture("vehicles-near") { evening(2.0) }

    @Test fun vehiclesClose() = picture("vehicles-close") { evening(4.0) }

    // Open the town 1,300 steps on and look at its busy road at `zoom`.
    private fun Picture.evening(zoom: Double = 1.0) {
        open(playtest("level-100"))
        step(1300)
        session.camera = Camera(-765.0, -1700.0, zoom)
    }
}
