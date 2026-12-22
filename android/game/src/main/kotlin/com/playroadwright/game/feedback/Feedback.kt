package com.playroadwright.game.feedback

import kotlin.random.Random
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

// Keep test runs silent without changing the player's saved sound settings.
// The app tells whether it runs on an emulator or under test, and passes
// its environment. ROADWRIGHT_AUDIO=1 lets an emulator play, and
// ROADWRIGHT_AUDIO=0 keeps a phone silent. Tests never play.
object GameAudio {
    fun allowsPlayback(emulator: Boolean, test: Boolean, environment: Map<String, String>): Boolean {
        if (test) return false
        val audio = environment["ROADWRIGHT_AUDIO"]
        return if (emulator) audio == "1" else audio != "0"
    }
}

// What another app plays, by what it is for. A call, an alarm, a
// navigation prompt or the assistant interrupts the game. The player's own
// music, notifications and the screen reader play beside it.
enum class OtherSound(val interrupts: Boolean) {
    MEDIA(false),
    GAME(false),
    NOTIFICATION(false),
    ACCESSIBILITY(false),
    OTHER(false),
    CALL(true),
    ALARM(true),
    NAVIGATION(true),
    ASSISTANT(true),
}

// Plays each cue at most this often, so a quick run of the same action
// does not pile up sounds. Times are in seconds.
class CueGate {
    private val last = mutableMapOf<Cue, Double>()

    fun accept(cue: Cue, now: Double): Boolean {
        val gap = when (cue) {
            Cue.TICK -> 0.18
            Cue.REFUSED -> 0.35
            Cue.GROW -> 4.0
            Cue.UNLOCK, Cue.THANKS -> 0.5
            Cue.LETTER -> 0.4
            else -> 0.06
        }
        if (now - (last[cue] ?: Double.NEGATIVE_INFINITY) < gap) return false
        last[cue] = now
        return true
    }
}

// The player's sound settings. They are saved as JSON with the names of
// the iOS game. `environment` is the ambience.
@Serializable
data class SoundMix(
    val muted: Boolean = false,
    val master: Float = 0.8f,
    val effects: Float = 0.7f,
    val music: Float = 0.25f,
    val environment: Float = 0.35f,
    val frequency: Frequency = Frequency.OCCASIONAL,
    val haptics: Boolean = true,
) {
    // How often music plays.
    @Serializable
    enum class Frequency(val title: String) {
        @SerialName("off") OFF("Off"),
        @SerialName("occasional") OCCASIONAL("Occasional"),
        @SerialName("regular") REGULAR("Regular"),
        @SerialName("continuous") CONTINUOUS("Continuous");

        // The quiet between two pieces, in seconds.
        fun rest(random: Random): Double = when (this) {
            OCCASIONAL -> random.nextDouble(180.0, 360.0)
            REGULAR -> random.nextDouble(60.0, 150.0)
            CONTINUOUS -> 0.0
            OFF -> Double.POSITIVE_INFINITY
        }
    }

    val volume: Float get() = if (muted) 0f else master

    // Whether "Try road feedback" has anything to show.
    val canPreview: Boolean get() = haptics || (volume > 0 && effects > 0)
}

// Keep recent choices across towns and relaunches. Game speed never changes
// how much real time passes between pieces. Times are seconds since 1970.
@Serializable
class MusicHistory(
    private var round: List<String> = emptyList(),
    private var recent: List<String> = emptyList(),
    private var played: Map<String, Double> = emptyMap(),
) {
    // The songs that may play now. Each plays once in a round, the last two
    // only when nothing else is left, and with occasional music none plays
    // again within half an hour.
    fun available(songs: List<String>, now: Double, occasional: Boolean): List<String> {
        if (round.containsAll(songs)) round = emptyList()
        val ready = songs.filter { song ->
            if (song in round) return@filter false
            val last = played[song]
            if (!occasional || last == null) return@filter true
            now < last || now - last >= 1800
        }
        val older = ready.filter { it !in recent }
        return older.ifEmpty { ready }
    }

    fun record(song: String, now: Double) {
        round = round + song
        recent = (recent + song).takeLast(2)
        played = played + (song to now)
    }
}

// The kind of touch a cue gives, as the iOS feedback generators name them.
enum class Haptic {
    // A light tick, such as a snap.
    SELECTION,
    // A soft tap, at a third of an impact.
    LIGHT_IMPACT,
    // A firm tap, such as a build.
    IMPACT,
    WARNING,
    SUCCESS,
}

val Cue.haptic: Haptic?
    get() = when (this) {
        Cue.TICK, Cue.CHOOSE, Cue.SIGN, Cue.UNDO, Cue.LOOK -> Haptic.SELECTION
        Cue.ROAD_START -> Haptic.LIGHT_IMPACT
        Cue.PLACE, Cue.ROAD_BUILT, Cue.UPGRADE, Cue.DEMOLISH -> Haptic.IMPACT
        Cue.REFUSED -> Haptic.WARNING
        Cue.UNLOCK -> Haptic.SUCCESS
        Cue.TOOL, Cue.CLOSE, Cue.PAUSE, Cue.GROW, Cue.LETTER, Cue.THANKS -> null
    }

// What the app keeps between launches, as iOS keeps it in UserDefaults.
interface Defaults {
    fun string(key: String): String?
    fun set(key: String, value: String)
}

// Settings are saved with every field, as iOS saves them. Files are read
// even when a later version added a field.
internal val feedbackJson = Json {
    encodeDefaults = true
    ignoreUnknownKeys = true
}

// The seconds since a fixed moment, for gaps between cues.
internal fun uptime(): Double = System.nanoTime() / 1e9

// The seconds since 1970, which last across launches.
internal fun wallClock(): Double = System.currentTimeMillis() / 1000.0
