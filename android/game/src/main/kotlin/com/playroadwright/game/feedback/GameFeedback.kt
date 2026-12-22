package com.playroadwright.game.feedback

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import kotlin.random.Random

// Turns the session's cues and the town into sound and touch. The session
// reports accepted actions. It never owns a speaker or a timer. The app
// builds this with the session, tells it when the game is on the screen,
// loads the sounds unless the game must stay silent, and updates it twice a
// second. Use it from the main thread.
class GameFeedback(
    private val speaker: Speaker,
    private val defaults: Defaults,
    private val clock: () -> Double = ::wallClock,
    private val uptime: () -> Double = ::uptime,
    private val random: Random = Random.Default,
) {
    private var settings by mutableStateOf(read(defaults))

    // The player's sound settings. A change is saved at once.
    var mix: SoundMix
        get() = settings
        set(value) {
            val old = settings
            if (value == old) return
            settings = value
            defaults.set(KEY, feedbackJson.encodeToString(value))
            applyMix(changeSong = value.frequency != old.frequency || old.music == 0f)
        }

    private val gate = CueGate()
    private var effects: Effects? = null
    private var atmosphere: Atmosphere? = null
    // Whether the game is on the screen.
    var active = false
        private set
    private var interrupted = false
    private var silent = false
    private var running = false
    // The size of the screen in dp, once the app has told it.
    internal var screen: Pair<Double, Double>? = null
        private set

    // Read the sounds. The game stays silent until this has run.
    suspend fun load() {
        if (effects != null) return
        val bank = speaker.load() ?: return
        if (effects != null) return
        effects = Effects(bank, random)
        atmosphere = Atmosphere(bank, speaker, defaults, clock, random)
        applyMix()
    }

    fun setActive(value: Boolean) {
        if (active == value) return
        active = value
        applyMix()
    }

    // A call or another app's alarm stops the game's sound and touch. A
    // phone in silent mode stops only the sound.
    fun interruption(interrupted: Boolean, silent: Boolean) {
        if (this.interrupted == interrupted && this.silent == silent) return
        this.interrupted = interrupted
        this.silent = silent
        applyMix()
    }

    private fun applyMix(changeSong: Boolean = false) {
        if (effects == null) return
        if (!active || interrupted || silent || mix.volume <= 0) {
            if (running) {
                speaker.stop()
                atmosphere?.pause()
                running = false
            }
            return
        }
        if (!running) {
            if (!speaker.start()) return
            running = true
        }
        atmosphere?.updateMix(mix, changeSong)
    }

    // Sample the town and the camera for music and ambience. `width` and
    // `height` are the size of the screen in dp.
    fun update(session: Session, width: Double, height: Double) {
        screen = width to height
        if (running) atmosphere?.update(session, width, height, mix)
    }

    fun play(cue: Cue) {
        if (!active || interrupted || !gate.accept(cue, uptime())) return
        val level = mix.volume * mix.effects
        if (running && level > 0) effects?.voices(cue)?.forEach { speaker.play(it, level) }
        if (mix.haptics) cue.haptic?.let(speaker::buzz)
    }

    // Free the players for good, when the game closes.
    fun close() {
        atmosphere?.release()
        speaker.close()
        running = false
    }

    private companion object {
        const val KEY = "gameFeedback"

        // A setting the game cannot read starts again from the defaults.
        fun read(defaults: Defaults): SoundMix =
            defaults.string(KEY)?.let { runCatching { feedbackJson.decodeFromString<SoundMix>(it) }.getOrNull() }
                ?: SoundMix()
    }
}
