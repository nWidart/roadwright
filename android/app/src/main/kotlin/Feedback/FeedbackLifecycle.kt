package com.playroadwright

import android.app.Activity
import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.os.Build
import androidx.core.content.edit
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import com.playroadwright.game.Defaults
import com.playroadwright.game.GameAudio
import com.playroadwright.game.GameFeedback
import com.playroadwright.game.Session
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

    override fun onResume(owner: LifecycleOwner) {
        val activity = owner as Activity
        feedback.setActive(true)
        loop?.cancel()
        loop = owner.lifecycleScope.launch {
            if (GameSound.enabled(intent)) feedback.load()
            val audio = activity.getSystemService(AudioManager::class.java)
            while (isActive) {
                // A call takes the phone's sound. Silent and vibrate mode
                // silence the game, as the iOS silent switch does.
                feedback.interruption(
                    interrupted = audio.mode != AudioManager.MODE_NORMAL,
                    silent = audio.ringerMode != AudioManager.RINGER_MODE_NORMAL)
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
        if (!(owner as Activity).isChangingConfigurations) feedback.setActive(false)
    }
}

// Whether this process may play sound, decided once at its first launch.
// Emulators and test runs stay silent. Start the app with
// `adb shell am start -n com.playroadwright.dev/com.playroadwright.MainActivity --es ROADWRIGHT_AUDIO 1`
// to hear an emulator, or `0` to keep a phone silent.
object GameSound {
    private var decided: Boolean? = null

    fun enabled(launch: Intent?): Boolean = decided ?: run {
        val environment = System.getenv() + listOfNotNull(
            launch?.getStringExtra("ROADWRIGHT_AUDIO")?.let { "ROADWRIGHT_AUDIO" to it })
        val test = Build.FINGERPRINT == "robolectric" || ActivityManager.isRunningInTestHarness()
        GameAudio.allowsPlayback(emulator(), test, environment).also { decided = it }
    }

    private fun emulator() = Build.FINGERPRINT.startsWith("generic") || Build.FINGERPRINT.contains("emulator") ||
        Build.HARDWARE == "goldfish" || Build.HARDWARE == "ranchu" || Build.PRODUCT.contains("sdk")
}

// What the app keeps between launches, as iOS keeps it in UserDefaults.
class PhoneDefaults(context: Context) : Defaults {
    private val saved = context.getSharedPreferences("defaults", Context.MODE_PRIVATE)

    override fun string(key: String): String? = saved.getString(key, null)

    override fun set(key: String, value: String) = saved.edit { putString(key, value) }
}
