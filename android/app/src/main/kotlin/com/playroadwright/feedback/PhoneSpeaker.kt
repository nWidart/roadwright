package com.playroadwright.feedback

import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.PlaybackParams
import android.media.SoundPool
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.provider.Settings
import android.util.Log
import com.playroadwright.game.feedback.Haptic
import com.playroadwright.game.feedback.SoundBank
import com.playroadwright.game.feedback.Speaker
import com.playroadwright.game.feedback.Track
import com.playroadwright.game.feedback.Voice
import kotlin.coroutines.cancellation.CancellationException
import kotlin.math.PI
import kotlin.math.ceil
import kotlin.math.roundToLong
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// Plays the game's sounds from the `Audio` folder of the assets. Effects
// are decoded once into a SoundPool of ten voices: a road uses three, and
// the pool bounds the total even during rapid edits. Music and ambience
// play from their files with MediaPlayer. The game's sound mixes with what
// other apps play, as on iOS, so it takes no audio focus. Use it from the
// main thread.
class PhoneSpeaker(private val context: Context) : Speaker {
    private var pool: SoundPool? = null
    private val sounds = mutableMapOf<String, Int>()
    // The latest streams of the pool, to stop them.
    private val streams = IntArray(VOICES)
    private var next = 0
    // Layers that start a little after the effect wait here.
    private val waiting = Handler(Looper.getMainLooper())
    private val vibrator: Vibrator? =
        if (Build.VERSION.SDK_INT >= 31) {
            context.getSystemService(VibratorManager::class.java)?.defaultVibrator
        } else {
            context.getSystemService(Vibrator::class.java)
        }

    override suspend fun load(): SoundBank? {
        val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_GAME)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()
        val pool = SoundPool.Builder().setMaxStreams(VOICES).setAudioAttributes(attributes).build()
        val loaded = mutableMapOf<String, Int>()
        val read = try {
            withContext(Dispatchers.IO) {
                val bank = context.assets.open("${SoundBank.FOLDER}/bank.json")
                    .use { SoundBank.read(it.readBytes().decodeToString()) }
                // The pool keeps its own copy of each file and decodes it on
                // a thread of its own.
                for (name in bank.samples) {
                    context.assets.openFd("${SoundBank.FOLDER}/${SoundBank.sample(name)}")
                        .use { loaded[name] = pool.load(it, 1) }
                }
                bank
            }
        } catch (failure: Exception) {
            pool.release()
            if (failure is CancellationException) throw failure
            Log.w(TAG, "Cannot load game sounds", failure)
            return null
        }
        this.pool = pool
        sounds.putAll(loaded)
        return read
    }

    override fun start() = pool != null

    override fun stop() {
        waiting.removeCallbacksAndMessages(null)
        val pool = pool ?: return
        for (stream in streams) if (stream != 0) pool.stop(stream)
        streams.fill(0)
    }

    override fun play(voice: Voice, level: Float) {
        val pool = pool ?: return
        val sound = sounds[voice.sample] ?: return
        val volume = poolVolume(voice.gain, level)
        val rate = poolRate(voice.rate)
        val start = Runnable {
            val stream = pool.play(sound, volume, volume, 1, 0, rate)
            if (stream != 0) {
                streams[next] = stream
                next = (next + 1) % VOICES
            }
        }
        val delay = delayMillis(voice.delay)
        if (delay > 0) waiting.postDelayed(start, delay) else start.run()
    }

    override fun track(file: String, looping: Boolean): Track? = open(file, looping, 1f, 1f, 1f)

    override fun voice(file: String, pan: Float, pitch: Float): Track? =
        open(file, looping = false, side(-pan), side(pan), pitch)

    private fun open(file: String, looping: Boolean, left: Float, right: Float, pitch: Float): Track? {
        val player = MediaPlayer()
        return try {
            player.setAudioAttributes(
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            context.assets.openFd("${SoundBank.FOLDER}/$file").use { player.setDataSource(it) }
            player.isLooping = looping
            FileTrack(file, player, left, right, pitch)
        } catch (failure: Exception) {
            Log.w(TAG, "Cannot open $file", failure)
            player.release()
            null
        }
    }

    override fun buzz(haptic: Haptic) {
        val vibrator = vibrator?.takeIf { it.hasVibrator() } ?: return
        // Touch feedback follows the phone's own setting for it. From
        // Android 13 the vibrator reads it for touch vibrations. Before, the
        // game reads it.
        if (Build.VERSION.SDK_INT >= 33) {
            vibrator.vibrate(
                haptic.effect(vibrator), VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH))
        } else if (touchFeedback()) {
            @Suppress("DEPRECATION")
            vibrator.vibrate(
                haptic.effect(vibrator),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).build())
        }
    }

    @Suppress("DEPRECATION")
    private fun touchFeedback() =
        Settings.System.getInt(context.contentResolver, Settings.System.HAPTIC_FEEDBACK_ENABLED, 1) != 0

    override fun close() {
        stop()
        pool?.release()
        pool = null
        sounds.clear()
    }

    private companion object {
        const val VOICES = 10
    }
}

private const val TAG = "RoadwrightSound"

// SoundPool's volume, from an effect's gain and the player's level. It
// plays from silence to full.
internal fun poolVolume(gain: Float, level: Float) = (gain * level).coerceIn(0f, 1f)

// How much of a sound from `pan`, −1 to 1, one ear hears. Both together stay
// as loud from every side, as the web game's panner keeps them.
internal fun side(pan: Float) = sin((pan.coerceIn(-1f, 1f) + 1) * PI.toFloat() / 4)

// SoundPool plays from half to twice the speed.
internal fun poolRate(rate: Float) = rate.coerceIn(0.5f, 2f)

// How long a layer waits, in milliseconds.
internal fun delayMillis(seconds: Double) = (seconds * 1000).roundToLong().coerceAtLeast(0)

// A fade moves the volume every 30 milliseconds.
internal const val FADE_STEP = 30L

// The steps of a fade of so many seconds. None means at once.
internal fun fadeSteps(seconds: Double) = ceil(seconds * 1000 / FADE_STEP).toInt().coerceAtLeast(0)

// One file that MediaPlayer plays. It opens in the background, so the main
// thread never waits for it, and starts once it has opened if it was asked
// to play. A fade moves the volume in fixed steps, whatever the phone's
// animation speed. `left` and `right` are the shares of the two ears.
internal class FileTrack(
    override val file: String,
    private val player: MediaPlayer,
    private val left: Float,
    private val right: Float,
    private val pitch: Float,
) : Track {
    private var released = false
    // Whether the game wants it to play.
    private var wanted = false
    private val ticks = Handler(Looper.getMainLooper())
    private var fading: Runnable? = null
    // What the player plays at now, which a fade moves towards `volume`.
    private var heard = 1f

    override var ready = false
        private set
    override var failed = false
        private set
    override val playing: Boolean get() = !released && !failed && if (ready) player.isPlaying else wanted
    override var volume = 1f
        private set

    init {
        player.setOnPreparedListener {
            ready = true
            apply(heard)
            if (wanted) begin()
        }
        player.setOnErrorListener { _, what, extra ->
            Log.w(TAG, "$file broke ($what, $extra)")
            failed = true
            true
        }
        player.prepareAsync()
    }

    override fun setVolume(level: Float, fade: Double) {
        stopFade()
        volume = level
        if (released) return
        val steps = fadeSteps(fade)
        if (steps == 0) {
            apply(level)
            return
        }
        val from = heard
        var step = 0
        fading = object : Runnable {
            override fun run() {
                step += 1
                apply(from + (level - from) * step / steps)
                if (step < steps) ticks.postDelayed(this, FADE_STEP)
            }
        }.also { ticks.postDelayed(it, FADE_STEP) }
    }

    private fun stopFade() {
        fading?.let(ticks::removeCallbacks)
        fading = null
    }

    private fun apply(level: Float) {
        heard = level
        if (ready && !released && !failed) player.setVolume(level * left, level * right)
    }

    override fun play(): Boolean {
        if (released || failed) return false
        wanted = true
        if (ready) begin()
        return !failed
    }

    // A pitch of its own also changes the length, as on the web. Setting it
    // starts the player. A phone may refuse the pitch, or the player.
    private fun begin() {
        try {
            if (pitch != 1f) player.playbackParams = PlaybackParams().setSpeed(pitch).setPitch(pitch)
            player.start()
        } catch (failure: IllegalArgumentException) {
            refused(failure)
        } catch (failure: IllegalStateException) {
            refused(failure)
        }
    }

    private fun refused(failure: RuntimeException) {
        Log.w(TAG, "Cannot play $file", failure)
        failed = true
    }

    override fun pause() {
        wanted = false
        if (playing) player.pause()
    }

    override fun stop() {
        stopFade()
        if (released) return
        released = true
        player.release()
    }
}

// The iOS feedback generators, in the vibrator's words. Older phones get a
// short buzz of about the same strength.
private fun Haptic.effect(vibrator: Vibrator): VibrationEffect {
    fun predefined(id: Int, fallback: () -> VibrationEffect) =
        if (Build.VERSION.SDK_INT >= 29) VibrationEffect.createPredefined(id) else fallback()

    fun clicks(vararg scales: Float): VibrationEffect? {
        if (Build.VERSION.SDK_INT < 30) return null
        val click = VibrationEffect.Composition.PRIMITIVE_CLICK
        if (!vibrator.areAllPrimitivesSupported(click)) return null
        val composition = VibrationEffect.startComposition()
        for ((i, scale) in scales.withIndex()) composition.addPrimitive(click, scale, if (i == 0) 0 else 70)
        return composition.compose()
    }
    return when (this) {
        Haptic.SELECTION -> predefined(VibrationEffect.EFFECT_TICK) { VibrationEffect.createOneShot(10, 60) }
        Haptic.LIGHT_IMPACT -> clicks(0.35f)
            ?: predefined(VibrationEffect.EFFECT_TICK) { VibrationEffect.createOneShot(15, 90) }
        Haptic.IMPACT -> predefined(VibrationEffect.EFFECT_CLICK) { VibrationEffect.createOneShot(20, 180) }
        Haptic.WARNING -> predefined(VibrationEffect.EFFECT_DOUBLE_CLICK) {
            VibrationEffect.createWaveform(longArrayOf(0, 20, 80, 20), intArrayOf(0, 180, 0, 180), -1)
        }
        Haptic.SUCCESS -> clicks(0.5f, 1f)
            ?: predefined(VibrationEffect.EFFECT_HEAVY_CLICK) { VibrationEffect.createOneShot(30, 255) }
    }
}
