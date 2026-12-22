package com.playroadwright

import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.PlaybackParams
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import com.playroadwright.feedback.FeedbackSettings
import com.playroadwright.feedback.FileTrack
import com.playroadwright.feedback.GameSound
import com.playroadwright.feedback.PhoneDefaults
import com.playroadwright.feedback.delayMillis
import com.playroadwright.feedback.emulator
import com.playroadwright.feedback.fadeSteps
import com.playroadwright.feedback.inCall
import com.playroadwright.feedback.launchAudio
import com.playroadwright.feedback.otherSound
import com.playroadwright.feedback.poolRate
import com.playroadwright.feedback.poolVolume
import com.playroadwright.feedback.side
import com.playroadwright.feedback.silences
import com.playroadwright.feedback.underTest
import com.playroadwright.game.feedback.SoundMix
import com.playroadwright.settings.showSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Robolectric
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

// The sound settings in a sheet over the map, alone in a scrolling column
// or in the settings sheet of the menu.
class FeedbackPictures : Pictures() {
    // Shows the sound settings alone in a scrolling sheet.
    private fun Picture.settings() {
        model.sheets.show {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(18.dp)) {
                FeedbackSettings(model.feedback, model.sheets)
            }
        }
        settle()
    }

    @Test fun sound() = picture("sound-settings") { settings() }

    // The settings sheet of the menu, on a phone on its side at the
    // largest font, where it scrolls. "Volume & music" opens a page of its own, and Back, from
    // the system or the page, comes back to the settings where they were.
    @Test
    @Config(qualifiers = "+land", fontScale = 2f)
    fun inSettings() = picture("sound-in-settings") {
        showSettings(model)
        settle()
        val start = find("Volume & music").second.boundsInRoot.top
        drag(450f, 360f, 450f, 320f)
        settle()
        val settings = model.sheets.shown
        val top = find("Volume & music").second.boundsInRoot.top
        assertTrue("The drag scrolls the settings", top < start)
        click("Volume & music")
        assertNotSame(settings, model.sheets.shown)
        activity.onBackPressedDispatcher.onBackPressed()
        settle()
        assertSame(settings, model.sheets.shown)
        assertEquals(top, find("Volume & music").second.boundsInRoot.top)
        click("Volume & music")
        click("Back")
        assertSame(settings, model.sheets.shown)
        assertEquals(top, find("Volume & music").second.boundsInRoot.top)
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

// The rules that decide when the game may sound. None of these plays a
// sound: the app never loads its sounds under test.
class FeedbackPhoneCheck : Pictures() {
    // A phone may refuse to change the pitch, or to play at all. The game
    // then goes on without that sound.
    @Test fun refusedSound() {
        class Refusing(private val failure: RuntimeException) : MediaPlayer() {
            lateinit var prepared: OnPreparedListener
            override fun setOnPreparedListener(listener: OnPreparedListener?) {
                prepared = listener!!
            }

            override fun prepareAsync() {}
            override fun setVolume(left: Float, right: Float) {}
            override fun setPlaybackParams(params: PlaybackParams) = throw failure
        }
        for (failure in listOf(IllegalArgumentException(), IllegalStateException())) {
            fun track(player: Refusing) = FileTrack("steps.wav", player, 1f, 1f, 1.05f)
            // Asked to play before the file has opened.
            var player = Refusing(failure)
            var track = track(player)
            assertTrue(track.play())
            player.prepared.onPrepared(player)
            assertTrue(track.failed && !track.playing)
            // Asked to play after it.
            player = Refusing(failure)
            track = track(player)
            player.prepared.onPrepared(player)
            assertFalse(track.play())
            assertTrue(track.failed && !track.playing)
        }
    }

    // A turn of the phone keeps the sound going. Leaving the app stops it.
    // The probe looks once each activity has stopped, after `onPause`.
    @Test fun pause() {
        val controller = Robolectric.buildActivity(MainActivity::class.java).setup()
        val feedback = controller.get().model.feedback
        val active = mutableListOf<Boolean>()
        val probe = object : DefaultLifecycleObserver {
            override fun onStop(owner: LifecycleOwner) {
                active += feedback.active
            }
        }
        controller.get().lifecycle.addObserver(probe)
        RuntimeEnvironment.setQualifiers("+land")
        controller.recreate()
        controller.get().lifecycle.addObserver(probe)
        assertTrue(feedback.active)
        controller.pause().stop().destroy()
        assertEquals(listOf(true, false), active)
        Picture.run("the town to save") { PlayModel.closing?.isActive != true }
    }

    // A call, a ringing phone or a voice chat interrupts the game. Silent
    // and vibrate mode silence it.
    @Test fun interruptions() {
        assertFalse(inCall(AudioManager.MODE_NORMAL))
        for (mode in listOf(
            AudioManager.MODE_RINGTONE, AudioManager.MODE_IN_CALL, AudioManager.MODE_IN_COMMUNICATION,
            AudioManager.MODE_CALL_SCREENING,
        )) assertTrue(inCall(mode))
        assertFalse(silences(AudioManager.RINGER_MODE_NORMAL))
        assertTrue(silences(AudioManager.RINGER_MODE_VIBRATE))
        assertTrue(silences(AudioManager.RINGER_MODE_SILENT))
    }

    // Which other apps' players interrupt the game.
    @Test fun otherSounds() {
        assertTrue(otherSound(AudioAttributes.USAGE_ALARM).interrupts)
        assertTrue(otherSound(AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE).interrupts)
        assertTrue(otherSound(AudioAttributes.USAGE_ASSISTANT).interrupts)
        assertTrue(otherSound(AudioAttributes.USAGE_VOICE_COMMUNICATION).interrupts)
        assertTrue(otherSound(AudioAttributes.USAGE_NOTIFICATION_RINGTONE).interrupts)
        assertFalse(otherSound(AudioAttributes.USAGE_MEDIA).interrupts)
        assertFalse(otherSound(AudioAttributes.USAGE_UNKNOWN).interrupts)
        assertFalse(otherSound(AudioAttributes.USAGE_GAME).interrupts)
        assertFalse(otherSound(AudioAttributes.USAGE_NOTIFICATION).interrupts)
        assertFalse(otherSound(AudioAttributes.USAGE_ASSISTANCE_ACCESSIBILITY).interrupts)
    }

    // Only "0" and "1" count, and an extra of another type is no extra.
    @Test fun launchExtra() {
        assertEquals("0", launchAudio(launch("0")))
        assertEquals("1", launchAudio(launch("1")))
        assertEquals(null, launchAudio(launch("yes")))
        assertEquals(null, launchAudio(Intent().putExtra("ROADWRIGHT_AUDIO", 1)))
        assertEquals(null, launchAudio(Intent()))
        assertEquals(null, launchAudio(null))
    }

    // The process decides once, and the launch extra changes the answer.
    @Test fun decidedOnce() {
        val none = emptyMap<String, String>()
        try {
            GameSound.forget()
            assertTrue(GameSound.decide(launch("1"), "ranchu", test = false, none))
            assertTrue(GameSound.decide(launch("0"), "qcom", test = false, none))
            assertTrue(GameSound.enabled(launch("0")))
            GameSound.forget()
            assertFalse(GameSound.decide(launch("0"), "qcom", test = false, none))
            GameSound.forget()
            assertTrue(GameSound.decide(null, "qcom", test = false, none))
            GameSound.forget()
            assertFalse(GameSound.decide(null, "ranchu", test = false, none))
            GameSound.forget()
            assertFalse(GameSound.decide(launch("1"), "qcom", test = true, none))
        } finally {
            GameSound.forget()
        }
        assertTrue(underTest())
    }

    // Only the emulator's own hardware names make an emulator.
    @Test fun emulator() {
        assertTrue(emulator("ranchu"))
        assertTrue(emulator("goldfish"))
        assertFalse(emulator("qcom"))
        assertFalse(emulator("sdk_gphone64_arm64"))
    }

    // What the speaker hands SoundPool and the fades.
    @Test fun speaker() {
        assertEquals(0.36f, poolVolume(0.45f, 0.8f), 1e-6f)
        assertEquals(1f, poolVolume(1.6f, 1f))
        assertEquals(0f, poolVolume(0.5f, -1f))
        // Both ears are as loud together from every side.
        for (pan in listOf(-0.5f, 0f, 0.3f)) assertEquals(1f, side(pan) * side(pan) + side(-pan) * side(-pan), 1e-5f)
        assertTrue(side(0.5f) > side(-0.5f))
        assertEquals(0f, side(-1f), 1e-6f)
        assertEquals(0.5f, poolRate(0.25f))
        assertEquals(2f, poolRate(3f))
        assertEquals(1.28f, poolRate(1.28f))
        assertEquals(25L, delayMillis(0.025))
        assertEquals(0L, delayMillis(0.0))
        assertEquals(0L, delayMillis(-0.1))
        assertEquals(15, fadeSteps(0.45))
        assertEquals(1, fadeSteps(0.01))
        assertEquals(0, fadeSteps(0.0))
        assertEquals(0, fadeSteps(-1.0))
    }

    private fun launch(audio: String) = Intent().putExtra("ROADWRIGHT_AUDIO", audio)
}
