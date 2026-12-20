package com.playroadwright

import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.playroadwright.game.SoundMix
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

// The sound settings on their own, in a sheet over the map. The settings
// sheet of the menu will hold them.
class FeedbackPictures : Pictures() {
    private fun Picture.settings() {
        model.sheets.show { FeedbackSettings(model.feedback, Modifier.padding(18.dp)) }
        settle()
    }

    @Test fun sound() = picture("sound-settings") { settings() }

    // Haptics off and muted: there is nothing to try.
    @Test fun soundMuted() = picture("sound-settings-muted") {
        settings()
        click("Mute audio")
        click("Haptic feedback")
        assertEquals(SoundMix(muted = true, haptics = false), model.feedback.mix)
    }

    // The largest font makes the page taller than the sheet. It scrolls to
    // the button.
    @Test
    @Config(fontScale = 2f)
    fun soundLargestFont() = picture("sound-settings-largest-font") {
        settings()
        drag(200f, 860f, 200f, 460f)
        click("Try road feedback")
    }

    @Test fun volumes() = picture("sound-volumes") {
        settings()
        click("Volume & music")
        click("Continuous")
        assertEquals(SoundMix.Frequency.CONTINUOUS, model.feedback.mix.frequency)
    }

    @Test fun volumesMuted() = picture("sound-volumes-muted") {
        model.feedback.mix = SoundMix(muted = true, master = 0.45f, music = 0f)
        settings()
        click("Volume & music")
    }

    @Test
    @Config(qualifiers = "+land")
    fun volumesLandscape() = picture("sound-volumes-landscape") {
        settings()
        click("Volume & music")
    }

    // The settings are kept for the next launch, and the app stays silent
    // under test.
    @Test fun saved() = app {
        settings()
        click("Haptic feedback")
        val saved = PhoneDefaults(activity).string("gameFeedback")!!
        assertTrue(saved.contains("\"haptics\":false"))
        assertEquals(false, GameSound.enabled(activity.intent))
    }
}
