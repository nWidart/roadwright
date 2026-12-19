package com.playroadwright

import com.playroadwright.game.Camera
import org.junit.Test
import org.robolectric.annotation.Config

// The app as it stands: River crossing opened on a phone, held both ways,
// up close, and a bigger town with traffic.
class TownPictures : Pictures() {
    @Test fun river() = picture("river")

    @Test
    @Config(qualifiers = "+land")
    fun riverLandscape() = picture("river-landscape")

    // The east bank, close enough for lane markings and the full building
    // art. The camera counts in metres, and zoom is points for a metre.
    @Test fun riverClose() = picture("river-close") { session.camera = Camera(395.0, 400.0, 2.5) }

    // River crossing has no traffic until a street crosses the river. This
    // playtest town has some at once.
    @Test fun traffic() = picture("traffic") {
        open(playtest("level-25"))
        play(steps = 40)
    }
}
