package com.playroadwright.game.feedback

import kotlin.random.Random
import kotlinx.serialization.Serializable

// The sounds that ios/audio.mjs bakes from the web game, as `bank.json`
// lists them: six songs, and for each cue the short recordings to pick
// from. The app keeps them in the `Audio` folder of its assets. Effects are
// `.mp3` files, decoded once. Music and ambience play from their files, so
// they do not fill memory.
@Serializable
class SoundBank(val songs: List<String>, val effects: Map<String, Layer>) {
    // One recording of an effect, picked at random from `files`, at this
    // gain and pitch. It starts `delay` seconds after the effect. The
    // first layer also lists the ones that play with it.
    @Serializable
    class Layer(
        val files: List<String>,
        val gain: Float,
        val rate: Float? = null,
        val delay: Double? = null,
        val layers: List<Layer>? = null,
    ) {
        // This layer and the ones that play with it.
        val all: List<Layer> get() = listOf(this) + layers.orEmpty()
    }

    // The name of every recording that an effect plays.
    val samples: Set<String> get() = effects.values.flatMap { it.all }.flatMap { it.files }.toSet()

    companion object {
        const val FOLDER = "Audio"

        // The file of a recording.
        fun sample(name: String) = "$name.mp3"

        fun read(json: String): SoundBank = feedbackJson.decodeFromString(json)
    }
}

// The name of a cue's sound in the bank, as the web game spells it. A
// letter rings the bell of a new home, and a thank-you the chime of a new
// level.
val Cue.sound: String
    get() = when (this) {
        Cue.LETTER -> Cue.GROW
        Cue.THANKS -> Cue.UNLOCK
        else -> this
    }.name.lowercase().split('_')
        .mapIndexed { i, word -> if (i == 0) word else word.replaceFirstChar { it.uppercase() } }.joinToString("")

// How a cue changes the sound it borrows: a letter is higher and louder, a
// thank-you softer.
private val Cue.pitch: Float get() = if (this == Cue.LETTER) 1.5f else 1f
private val Cue.strength: Float
    get() = when (this) {
        Cue.LETTER -> 1.5f
        Cue.THANKS -> 0.6f
        else -> 1f
    }

// One recording to play now: the file, the pitch, the gain of its layer and
// how long after the effect it starts, in seconds.
data class Voice(val sample: String, val rate: Float, val gain: Float, val delay: Double)

// Picks the recordings of a cue. Each layer plays one file, never the one
// the cue played last if it has another. All layers share one small change
// of pitch, so no two plays sound quite the same.
class Effects(private val bank: SoundBank, private val random: Random = Random.Default) {
    private val last = mutableMapOf<Cue, String>()

    fun voices(cue: Cue): List<Voice> {
        val sound = bank.effects[cue.sound] ?: return emptyList()
        val variation = random.nextDouble(0.95, 1.05).toFloat()
        return sound.all.mapIndexedNotNull { i, layer ->
            val choices = layer.files.filter { it != last[cue] }
            val name = (if (choices.isEmpty()) layer.files.firstOrNull() else choices.random(random))
                ?: return@mapIndexedNotNull null
            if (i == 0) last[cue] = name
            Voice(name, variation * cue.pitch * (layer.rate ?: 1f), layer.gain * cue.strength, layer.delay ?: 0.0)
        }
    }
}
