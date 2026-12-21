package com.playroadwright.feedback

import android.app.Activity
import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.AudioPlaybackConfiguration
import android.os.Build
import androidx.core.content.edit
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Defaults
import com.playroadwright.game.feedback.GameAudio
import com.playroadwright.game.feedback.GameFeedback
import com.playroadwright.game.feedback.OtherSound
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

// Sound follows the screen, not the simulation clock. Loading a town,
// changing speed or opening a sheet must not restart the music. While the
// game is on the screen, sample the town twice a second. A turn of the
// phone keeps the sound going. Add one to each activity's lifecycle.
class FeedbackLifecycle(
    private val feedback: GameFeedback,
    private val session: Session,
    private val intent: Intent?,
) : DefaultLifecycleObserver {
    private var loop: Job? = null
    private var audio: AudioManager? = null

    // Whether another app plays something that interrupts the game. The
    // phone tells when what plays changes: the game holds no audio focus,
    // so it is never told to stop.
    private var others = false
    private val playback = object : AudioManager.AudioPlaybackCallback() {
        override fun onPlaybackConfigChanged(configs: List<AudioPlaybackConfiguration>) {
            others = interrupts(configs)
            interruption()
        }
    }

    override fun onResume(owner: LifecycleOwner) {
        val activity = owner as Activity
        val audio = activity.getSystemService(AudioManager::class.java)
        this.audio = audio
        audio.registerAudioPlaybackCallback(playback, null)
        others = interrupts(audio.activePlaybackConfigurations)
        feedback.setActive(true)
        loop?.cancel()
        loop = owner.lifecycleScope.launch {
            if (GameSound.enabled(intent)) feedback.load()
            while (isActive) {
                interruption()
                // The game's window, which split screen makes smaller.
                val window = activity.window.decorView
                val density = activity.resources.displayMetrics.density.toDouble()
                feedback.update(session, window.width / density, window.height / density)
                delay(500.milliseconds)
            }
        }
    }

    override fun onPause(owner: LifecycleOwner) {
        loop?.cancel()
        loop = null
        audio?.unregisterAudioPlaybackCallback(playback)
        if (!(owner as Activity).isChangingConfigurations) feedback.setActive(false)
    }

    // The phone tells of a change of mode only from Android 12, so the
    // loop asks.
    private fun interruption() {
        val audio = audio ?: return
        feedback.interruption(interrupted = others || inCall(audio.mode), silent = silences(audio.ringerMode))
    }
}

// Whether any sound that plays now interrupts the game. The phone shows
// other apps' players without their names, but with their usage.
private fun interrupts(configs: List<AudioPlaybackConfiguration>) =
    configs.any { otherSound(it.audioAttributes.usage).interrupts }

// What a player is for, from the usage in its audio attributes. A player
// that does not say is taken as media.
internal fun otherSound(usage: Int): OtherSound = when (usage) {
    AudioAttributes.USAGE_MEDIA, AudioAttributes.USAGE_UNKNOWN -> OtherSound.MEDIA
    AudioAttributes.USAGE_GAME -> OtherSound.GAME
    AudioAttributes.USAGE_VOICE_COMMUNICATION, AudioAttributes.USAGE_VOICE_COMMUNICATION_SIGNALLING,
    AudioAttributes.USAGE_NOTIFICATION_RINGTONE -> OtherSound.CALL
    AudioAttributes.USAGE_ALARM -> OtherSound.ALARM
    AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE -> OtherSound.NAVIGATION
    AudioAttributes.USAGE_ASSISTANT -> OtherSound.ASSISTANT
    AudioAttributes.USAGE_ASSISTANCE_ACCESSIBILITY -> OtherSound.ACCESSIBILITY
    AudioAttributes.USAGE_NOTIFICATION, AudioAttributes.USAGE_NOTIFICATION_EVENT,
    @Suppress("DEPRECATION") AudioAttributes.USAGE_NOTIFICATION_COMMUNICATION_REQUEST,
    @Suppress("DEPRECATION") AudioAttributes.USAGE_NOTIFICATION_COMMUNICATION_INSTANT,
    @Suppress("DEPRECATION") AudioAttributes.USAGE_NOTIFICATION_COMMUNICATION_DELAYED,
    AudioAttributes.USAGE_ASSISTANCE_SONIFICATION -> OtherSound.NOTIFICATION
    else -> OtherSound.OTHER
}

// Whether this process may play sound, decided once at its first launch.
// Emulators and test runs stay silent. Start the app with
// `adb shell am start -n com.playroadwright.dev/com.playroadwright.MainActivity --es ROADWRIGHT_AUDIO 1`
// to hear an emulator, or `0` to keep a phone silent. Tests pass the rest.
object GameSound {
    private var decided: Boolean? = null

    fun enabled(launch: Intent?): Boolean =
        decided ?: decide(launch, Build.HARDWARE, underTest(), System.getenv())

    // The first answer of this process is the answer for good.
    internal fun decide(launch: Intent?, hardware: String, test: Boolean, environment: Map<String, String>): Boolean =
        decided ?: run {
            val audio = listOfNotNull(launchAudio(launch)?.let { "ROADWRIGHT_AUDIO" to it })
            GameAudio.allowsPlayback(emulator(hardware), test, environment + audio).also { decided = it }
        }

    // Lets a test decide again.
    internal fun forget() {
        decided = null
    }
}

// A call, a ringing phone or a voice chat takes the phone's sound.
internal fun inCall(mode: Int) = mode != AudioManager.MODE_NORMAL

// Silent and vibrate mode both silence the game, as the iOS silent switch
// does. To follow only the media volume, return false here.
internal fun silences(ringerMode: Int) = ringerMode != AudioManager.RINGER_MODE_NORMAL

// The ROADWRIGHT_AUDIO extra of the launch, only "0" or "1". Any app may
// start Roadwright with "0" and keep it silent until its process ends,
// which is accepted. On Android 9 to 12, reading an extra can throw when
// the intent holds a parcel this app cannot read: then there is none.
internal fun launchAudio(launch: Intent?): String? =
    runCatching { launch?.getStringExtra("ROADWRIGHT_AUDIO") }.getOrNull()?.takeIf { it == "0" || it == "1" }

// The emulator's own hardware names. A phone never has them.
internal fun emulator(hardware: String) = hardware == "ranchu" || hardware == "goldfish"

// Robolectric, or a phone in test harness mode. A device test that does
// not set the phone so passes ROADWRIGHT_AUDIO as 0.
internal fun underTest(): Boolean = Build.FINGERPRINT == "robolectric" ||
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        ActivityManager.isRunningInUserTestHarness()
    } else {
        @Suppress("DEPRECATION")
        ActivityManager.isRunningInTestHarness()
    }

// What the app keeps between launches, as iOS keeps it in UserDefaults.
class PhoneDefaults(context: Context) : Defaults {
    private val saved = context.getSharedPreferences("defaults", Context.MODE_PRIVATE)

    override fun string(key: String): String? = saved.getString(key, null)

    override fun set(key: String, value: String) = saved.edit { putString(key, value) }
}
