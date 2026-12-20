package com.playroadwright.game

// Small vehicles are drawn all at once, as quads that each show a sprite:
// a picture of the vehicle painted once, in the same look. Drawing each
// vehicle on its own takes the phone several drawing steps, and thousands
// of vehicles then take most of a frame. The sprites come in sizes twice
// apart, so the screen never shrinks one to less than half, which keeps
// its edges smooth. Big vehicles and brake lights are drawn one by one.
object VehicleSprites {
    // The body length of each size of sprite, in its pixels. Over the
    // whole town a vehicle is less than a pixel long, and a sprite shrunk
    // to less than half would lose some of its colour.
    val SIZES = doubleArrayOf(0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0)

    // Clear pixels around each sprite, so that its neighbours never blend in.
    const val PAD = 2.0

    // The outline reaches past the body by half its width: 0.3 of the body
    // height, which is 0.6 of its length.
    const val OUTLINE = 0.09

    // Which of SIZES draws the vehicles at this zoom, with `pixels` to a
    // metre on screen, or -1 to draw each vehicle on its own.
    fun size(zoom: Double, pixels: Double): Int {
        if (VehiclePose.showsBrakes(zoom)) return -1
        val length = VehiclePose.body(zoom).width * pixels
        return SIZES.indexOfFirst { it >= length }
    }

    // How far a sprite `size` pixels long reaches past the body on each
    // side, in its pixels.
    fun margin(size: Double) = OUTLINE * size + PAD
}
