package com.playroadwright.game.feedback

import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MIN_ZOOM
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.viewing
import com.playroadwright.game.towns.Camera
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt
import kotlin.random.Random
import uniffi.roadwright_native.StreetSound

// What the phone plays. The app plays effects with SoundPool, music and
// ambience from files with MediaPlayer, and touches with the vibrator.
// Use it from the main thread.
interface Speaker {
    // Read the bank and decode its effects. Null when the sounds cannot be
    // read.
    suspend fun load(): SoundBank?

    // Start sound. False when the phone refuses.
    fun start(): Boolean

    // Stop every effect that plays or waits to play.
    fun stop()

    // Play one recording of an effect at this level, 0 to 1, times its gain.
    fun play(voice: Voice, level: Float)

    // A file of the bank to play, once or over and over. Null when it cannot
    // be opened.
    fun track(file: String, looping: Boolean): Track?

    // A file to play once from one side, −1 for the left to 1 for the right,
    // at this pitch.
    fun voice(file: String, pan: Float, pitch: Float): Track? = track(file, looping = false)

    fun buzz(haptic: Haptic)

    // Free everything for good.
    fun close()
}

// One song or ambience file. It opens in the background and plays once it
// has opened.
interface Track {
    // The file it plays, from the Audio folder.
    val file: String

    // Whether the file has opened.
    val ready: Boolean

    // Whether the player broke. A broken track plays no more.
    val failed: Boolean

    val playing: Boolean
    val volume: Float

    // Change the volume, over `fade` seconds.
    fun setVolume(level: Float, fade: Double = 0.0)

    // Start, or go on after a pause. False when it cannot.
    fun play(): Boolean

    fun pause()

    // Stop for good and free the player.
    fun stop()
}

// The camera and town change much faster than the soundscape. Sample them
// twice a second and fade between levels, even at 8× playback. Times are
// seconds since 1970.
class Atmosphere(
    private val bank: SoundBank,
    private val speaker: Speaker,
    private val defaults: Defaults,
    private val clock: () -> Double = ::wallClock,
    private val random: Random = Random.Default,
) {
    private var music: Track? = null
    private var resumeTrack = false
    private var detail: Track? = null
    private val loops = mutableMapOf<String, Track>()
    // When a file that broke may open again, and how many times in a row
    // each file failed to open.
    private val resting = mutableMapOf<String, Double>()
    private val failures = mutableMapOf<String, Int>()
    private val history = defaults.string(KEY)
        ?.let { runCatching { feedbackJson.decodeFromString<MusicHistory>(it) }.getOrNull() } ?: MusicHistory()
    private var nextMusic = clock() + random.nextDouble(30.0, 75.0)
    private var nextDetail = clock() + random.nextDouble(8.0, 20.0)
    // Counts the pauses, so a sound that Rust still looks for stays silent
    // after one.
    private var pauses = 0

    fun pause() {
        pauses += 1
        for (loop in loops.values) loop.pause()
        detail?.stop()
        detail = null
        if (music?.playing == true) {
            resumeTrack = true
            music?.pause()
        }
    }

    // Stop everything for good.
    fun release() {
        pauses += 1
        for (loop in loops.values) loop.stop()
        loops.clear()
        detail?.stop()
        detail = null
        music?.stop()
        music = null
    }

    fun updateMix(mix: SoundMix, changeSong: Boolean = false) {
        if (mix.frequency == SoundMix.Frequency.OFF || mix.music == 0f) {
            resumeTrack = false
            music?.stop()
            music = null
        } else if (changeSong) {
            nextMusic = clock()
        }
        music?.setVolume(mix.volume * mix.music)
        detail?.setVolume(mix.volume * mix.environment)
        if (mix.environment == 0f) {
            for (loop in loops.values) loop.pause()
        }
    }

    // Opens a file unless it rests.
    private fun open(file: String, looping: Boolean): Track? = open(file) { speaker.track(file, looping) }

    private fun open(file: String, track: () -> Track?): Track? {
        if (clock() < (resting[file] ?: 0.0)) return null
        return track() ?: null.also { failedToOpen(file) }
    }

    // A file that fails to open rests 5 seconds: while the phone's media
    // server restarts, every file fails for a moment. After three failures
    // in a row the file is bad, and it is not tried again in this run.
    // MediaPlayer would fail on it each time.
    private fun failedToOpen(file: String) {
        val count = (failures[file] ?: 0) + 1
        failures[file] = count
        resting[file] = if (count >= TRIES) Double.POSITIVE_INFINITY else clock() + REST
    }

    // Frees a track that broke. One that broke after it opened rests
    // before it opens again.
    private fun broken(track: Track?): Boolean {
        if (track?.failed != true) return false
        if (track.ready) resting[track.file] = clock() + REST else failedToOpen(track.file)
        track.stop()
        return true
    }

    // Frees every track that broke since the last update. A song that broke
    // counts as ended. A file that opened starts its count of failures
    // again.
    private fun dropBroken(mix: SoundMix) {
        if (broken(music)) {
            music = null
            resumeTrack = false
            nextMusic = clock() + mix.frequency.rest(random)
        }
        if (broken(detail)) detail = null
        loops.values.removeAll { broken(it) }
        for (track in listOfNotNull(music, detail) + loops.values) if (track.ready) failures.remove(track.file)
    }

    private fun soundtrack(mix: SoundMix) {
        if (mix.frequency == SoundMix.Frequency.OFF || mix.music <= 0) return
        music?.let { track ->
            if (track.playing) return
            if (resumeTrack) {
                resumeTrack = false
                track.play()
                return
            }
            track.stop()
            music = null
            nextMusic = clock() + mix.frequency.rest(random)
        }
        val now = clock()
        if (now < nextMusic) return
        val songs = bank.songs.filter { resting[it] != Double.POSITIVE_INFINITY }
        val options = history.available(songs, now, occasional = mix.frequency == SoundMix.Frequency.OCCASIONAL)
        val song = options.randomOrNull(random) ?: return
        val track = open(song, looping = false) ?: return
        track.setVolume(mix.volume * mix.music)
        if (!track.play()) {
            track.stop()
            return
        }
        music = track
        history.record(song, now)
        defaults.set(KEY, feedbackJson.encodeToString(history))
    }

    private fun loop(name: String, gain: Float) {
        val sound = loops[name] ?: (open("$name.wav", looping = true) ?: return).also { loops[name] = it }
        if (!sound.playing) {
            sound.setVolume(0f)
            sound.play()
        }
        if (sound.volume != gain) sound.setVolume(gain, fade = 0.45)
    }

    // `width` and `height` are the size of the screen in dp, which the
    // camera counts as points.
    fun update(session: Session, width: Double, height: Double, mix: SoundMix) {
        val map = session.map ?: return
        val status = session.status ?: return
        dropBroken(mix)
        soundtrack(mix)
        val level = mix.volume * mix.environment
        if (level <= 0) return
        val camera = map.camera(session.camera, width, height)
        val x = camera.x
        val y = camera.y
        val zoom = max(MIN_ZOOM, camera.zoom)
        val view = camera.sees(width, height)
        val nearWater = map.terrain.any { it.nearWater(x, y) }
        var moving = 0
        if (session.playing) {
            val pose = VehiclePose()
            for (i in status.positions.indices step VehiclePose.STRIDE) {
                pose.place(status.positions, status.motion, i, 1f)
                if (!pose.stopped && view.contains(Point(pose.x.toDouble(), pose.y.toDouble()))) moving += 1
                if (moving == 16) break
            }
        }
        loop("wind", level * 0.8f)
        loop("river", if (nearWater) level * (if (zoom > 1) 1f else 0.65f) else 0f)
        loop("traffic", level * sqrt(moving / (moving + 4f)))
        val now = clock()
        if (now < nextDetail) return
        nextDetail = now + random.nextDouble(40.0, 95.0)
        if (!session.playing || zoom < 0.4) return
        val hour = status.clock.takeLast(5).take(2).toIntOrNull() ?: 12
        val file = when {
            moving > 0 && zoom >= 1 -> "car.wav"
            moving == 0 -> if (hour < 6 || hour >= 19) "night.wav" else "birds.wav"
            else -> null
        }
        // By day and close by, a building near the middle may speak first.
        if (zoom < 2 || hour !in 7..20 || random.nextFloat() >= 0.4f) {
            file?.let { sound(open(it, looping = false), level) }
            return
        }
        val before = pauses
        session.enqueue {
            val voice = session.ask {
                it.streetVoice(view.minX.toFloat(), view.minY.toFloat(), view.maxX.toFloat(), view.maxY.toFloat())
            }
            if (pauses != before) return@enqueue
            if (voice == null) {
                file?.let { sound(open(it, looping = false), level) }
                return@enqueue
            }
            val name = when (voice.sound) {
                StreetSound.DOOR -> "door.wav"
                StreetSound.STEPS -> "steps.wav"
                StreetSound.MILL -> "mill.wav"
            }
            val pitch = random.nextDouble(0.9, 1.1).toFloat()
            sound(open(name) { speaker.voice(name, voice.pan, pitch) }, level)
        }
    }

    // Play the one detail of the moment.
    private fun sound(track: Track?, level: Float) {
        detail?.stop()
        detail = track?.apply {
            setVolume(level)
            play()
        }
    }

    private companion object {
        const val KEY = "musicHistory"
        // Seconds a file that broke waits, and the failures to open in a
        // row before the game gives up on it.
        const val REST = 5.0
        const val TRIES = 3
    }
}

// Where the player looks. A town opens without a camera of its own, and
// loses it with "Fit town", until the player moves the map.
internal fun MapPaths.camera(moved: Camera?, width: Double, height: Double): Camera =
    moved ?: Camera.viewing(null, null, snapshot.tiles, width, height, Bounds.EMPTY)

// The part of the map on a screen of this size in dp.
internal fun Camera.sees(width: Double, height: Double): Bounds {
    val zoom = max(MIN_ZOOM, zoom)
    return Bounds.of(x - width / zoom / 2, y - height / zoom / 2, width / zoom, height / zoom)
}

// Water is near when the point is in a lake, or within 90 metres of the
// edge of a lake or a river's bank.
internal fun MapPaths.Terrain.nearWater(x: Double, y: Double): Boolean {
    if (kind != 0 && kind != 2) return false
    val reach = (width + 180) / 2.0
    if (!bounds.inset(-reach, -reach).contains(Point(x, y))) return false
    if (kind == 0 && encloses(line, x, y)) return true
    return distance(line, x, y) <= reach
}

// Whether a closed shape holds the point, by the nonzero rule.
private fun encloses(line: FloatArray, x: Double, y: Double): Boolean {
    var winding = 0
    val count = line.size / 2
    for (k in 0 until count) {
        val ax = line[2 * k].toDouble()
        val ay = line[2 * k + 1].toDouble()
        val bx = line[2 * ((k + 1) % count)].toDouble()
        val by = line[2 * ((k + 1) % count) + 1].toDouble()
        val side = (bx - ax) * (y - ay) - (x - ax) * (by - ay)
        if (ay <= y && by > y && side > 0) winding += 1
        if (ay > y && by <= y && side < 0) winding -= 1
    }
    return winding != 0
}

// How far the point is from an open line.
private fun distance(line: FloatArray, x: Double, y: Double): Double {
    if (line.size < 2) return Double.POSITIVE_INFINITY
    var nearest = hypot(x - line[0], y - line[1])
    for (k in 2 until line.size - 1 step 2) {
        val ax = line[k - 2].toDouble()
        val ay = line[k - 1].toDouble()
        val dx = line[k] - ax
        val dy = line[k + 1] - ay
        val length = dx * dx + dy * dy
        val t = if (length == 0.0) 0.0 else (((x - ax) * dx + (y - ay) * dy) / length).coerceIn(0.0, 1.0)
        nearest = min(nearest, hypot(x - ax - t * dx, y - ay - t * dy))
    }
    return nearest
}
