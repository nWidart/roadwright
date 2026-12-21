package com.playroadwright

import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.Camera
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.robolectric.annotation.Config

// The app as it stands: River crossing opened on a phone, held both ways,
// up close, panned by a finger, a bigger town with traffic and the bar
// after two taps.
class TownPictures : Pictures() {
    @Test fun river() = picture("river")

    @Test
    @Config(qualifiers = "+land")
    fun riverLandscape() = picture("river-landscape")

    // The east bank, close enough for lane markings and the full building
    // art. The camera counts in metres, and zoom is points for a metre.
    @Test fun riverClose() = picture("river-close") {
        session.camera = Camera(395.0, 400.0, 2.5)
    }

    // A finger drags the map up and to the left.
    @Test fun riverDragged() = picture("river-dragged") {
        drag(300f, 600f, 150f, 350f)
    }

    // River crossing has no traffic until a street crosses the river. This
    // playtest town has some at once. Play it an hour further.
    @Test fun traffic() = picture("traffic") {
        open(playtest("level-25"))
        step(100)
    }

    // A big town from far out, sharper than the picture of the whole town.
    @Test fun townWide() = picture("town-wide") {
        open(playtest("level-100"))
        val town = session.map!!.openingFrame
        session.camera = Camera(town.midX, town.midY, 0.4)
    }

    // The speed button starts play at the next speed. Pause stops it there.
    @Test fun barFaster() = picture("bar-faster") {
        click("Playback speed")
        assertEquals(Playback.Speed.FAST, session.speed)
        click("Pause")
        assertFalse(session.playing)
    }
}
