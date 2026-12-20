package com.playroadwright

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.playroadwright.game.SoundMix
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

// The sound settings in a sheet over the map, in a scrolling column as the
// settings sheet of the menu holds them.
class FeedbackPictures : Pictures() {
    private fun Picture.settings() {
        model.sheets.show {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(18.dp)) {
                FeedbackSettings(model.feedback, model.sheets)
            }
        }
        settle()
    }

    @Test fun sound() = picture("sound-settings") { settings() }

    // As in the settings sheet of the menu: a scrolling column, another
    // block above, and the sound settings below it. "Volume & music" opens
    // a page of its own, and Back comes back to the settings.
    @Test fun inSettings() = picture("sound-in-settings") {
        val settings: @Composable () -> Unit = {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(18.dp)) {
                BasicText("Cloud saves", Modifier.height(240.dp), style = heading)
                FeedbackSettings(model.feedback, model.sheets)
            }
        }
        model.sheets.show(settings)
        settle()
        click("Volume & music")
        assertNotSame(settings, model.sheets.shown)
        activity.onBackPressedDispatcher.onBackPressed()
        settle()
        assertSame(settings, model.sheets.shown)
    }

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
