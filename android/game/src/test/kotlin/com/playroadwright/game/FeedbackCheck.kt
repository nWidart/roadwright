package com.playroadwright.game

import com.playroadwright.game.feedback.Atmosphere
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.feedback.CueGate
import com.playroadwright.game.feedback.Defaults
import com.playroadwright.game.feedback.Effects
import com.playroadwright.game.feedback.GameAudio
import com.playroadwright.game.feedback.GameFeedback
import com.playroadwright.game.feedback.Haptic
import com.playroadwright.game.feedback.MusicHistory
import com.playroadwright.game.feedback.OtherSound
import com.playroadwright.game.feedback.SoundBank
import com.playroadwright.game.feedback.SoundMix
import com.playroadwright.game.feedback.Speaker
import com.playroadwright.game.feedback.Track
import com.playroadwright.game.feedback.Voice
import com.playroadwright.game.feedback.haptic
import com.playroadwright.game.feedback.sound
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json

// Ported from ios/FeedbackCheck.swift. The phone's players are not on this
// machine, so a speaker that only records what it is asked to play stands
// in for them.
class FeedbackCheck {
    private val folder = File(System.getProperty("roadwright.assets"), SoundBank.FOLDER)
    private val bank: SoundBank by lazy {
        val file = folder.resolve("bank.json")
        check(file.exists()) { "Run scripts/android.sh first. It bakes $file." }
        SoundBank.read(file.readText())
    }

    @Test
    fun `audio stays silent on emulators and under test`() {
        assertFalse(GameAudio.allowsPlayback(emulator = true, test = false, environment = emptyMap()))
        assertTrue(GameAudio.allowsPlayback(emulator = false, test = false, environment = emptyMap()))
        assertTrue(GameAudio.allowsPlayback(emulator = true, test = false, environment = mapOf("ROADWRIGHT_AUDIO" to "1")))
        assertFalse(GameAudio.allowsPlayback(emulator = false, test = false, environment = mapOf("ROADWRIGHT_AUDIO" to "0")))
        assertFalse(GameAudio.allowsPlayback(emulator = false, test = true, environment = mapOf("ROADWRIGHT_AUDIO" to "1")))
    }

    // Other apps' sounds that stop the game, as a call does. The player's
    // music keeps playing beside the game.
    @Test
    fun `calls, alarms, navigation and the assistant interrupt the game`() {
        assertEquals(
            setOf(OtherSound.CALL, OtherSound.ALARM, OtherSound.NAVIGATION, OtherSound.ASSISTANT),
            OtherSound.entries.filter { it.interrupts }.toSet())
    }

    // The effects are short recordings at 44.1 kHz in one channel, as iOS
    // decodes them. The songs and the ambience play from their files.
    //
    // iOS decodes every file. This machine cannot, so the check reads their
    // structure: every MP3 frame to the end of each effect, and the boxes
    // and length of each song. It does not prove that a song is neither
    // silent nor clipped. Only the ambience, which is plain PCM, has its
    // samples checked.
    @Test
    fun `the bank holds every cue, six songs and the ambience`() {
        for (cue in Cue.entries) {
            val sound = assertNotNull(bank.effects[cue.sound], cue.sound)
            for (layer in sound.all) {
                assertTrue(layer.files.isNotEmpty())
                for (name in layer.files) assertTrue(mp3Frames(folder.resolve(SoundBank.sample(name))) > 0, name)
            }
        }
        assertEquals(6, bank.songs.size)
        // Each song is a whole MPEG-4 file of one to ten minutes.
        for (song in bank.songs) {
            val length = songSeconds(folder.resolve(song))
            assertTrue(length in 60.0..600.0, "$song lasts $length s")
        }
        for (name in listOf("wind", "river", "traffic", "car", "birds", "night", "door", "steps", "mill").map { "$it.wav" }) {
            val peak = wavePeak(folder.resolve(name))
            assertTrue(peak > 0.0001 && peak < 1, name)
        }
    }

    // A valid file alone does not prove that the cue asks for it. Check
    // the recordings, gains, pitch and delays a road impact plays, and that
    // a muted mixer plays nothing.
    @Test
    fun `a road impact asks for its layers and a muted mixer for nothing`() = runBlocking {
        val speaker = FakeSpeaker(bank)
        val feedback = GameFeedback(speaker, FakeDefaults())
        feedback.load()
        feedback.setActive(true)
        feedback.play(Cue.ROAD_BUILT)
        val built = speaker.played
        assertEquals(3, built.size)
        val (first, thump, gravel) = built.map { it.first }
        assertTrue(first.sample in bank.effects["roadBuilt"]!!.files)
        assertEquals("thump", thump.sample)
        assertTrue(gravel.sample.startsWith("footstep_concrete_"))
        assertEquals(listOf(0.45f, 0.42f, 0.24f), built.map { it.first.gain })
        assertEquals(listOf(0.0, 0.0, 0.018), built.map { it.first.delay })
        assertTrue(first.rate in 0.95f..1.05f && built.all { it.first.rate == first.rate })
        assertTrue(built.all { abs(it.second - 0.8f * 0.7f) < 1e-6 })
        assertEquals(listOf(Haptic.IMPACT), speaker.buzzes)

        speaker.played.clear()
        feedback.mix = feedback.mix.copy(effects = 0f)
        feedback.play(Cue.PLACE)
        assertTrue(speaker.played.isEmpty())
        assertEquals(listOf(Haptic.IMPACT, Haptic.IMPACT), speaker.buzzes)
    }

    // A layer's own pitch goes on top of the small change all layers share,
    // and a cue never plays the same first recording twice in a row.
    @Test
    fun `layers keep their pitch and a cue varies its recording`() {
        val effects = Effects(bank, Random(7))
        val place = effects.voices(Cue.PLACE)
        assertEquals(listOf(0.52f, 0.36f, 0.13f), place.map { it.gain })
        assertEquals(1.28f, place[1].rate / place[0].rate, 1e-5f)
        assertEquals(0.025, place[2].delay)
        var last = effects.voices(Cue.TOOL).single().sample
        repeat(20) {
            val next = effects.voices(Cue.TOOL).single().sample
            assertTrue(next != last)
            last = next
        }
    }

    // A letter and a thank-you borrow the sounds of a new home and a level.
    @Test
    fun `news from residents rings higher and chimes softer`() {
        val effects = Effects(bank, Random(7))
        val letter = effects.voices(Cue.LETTER).single()
        assertTrue(letter.sample in bank.effects["grow"]!!.files && letter.rate in 1.42f..1.58f)
        assertEquals(0.15f, letter.gain, 1e-6f)
        val thanks = effects.voices(Cue.THANKS).single()
        assertTrue(thanks.sample in bank.effects["unlock"]!!.files && thanks.rate in 0.95f..1.05f)
        assertEquals(0.192f, thanks.gain, 1e-6f)
    }

    // As on a simulator: with the sounds never loaded, nothing plays, but
    // touches still answer. A call stops both, silent mode only the sound.
    @Test
    fun `silence holds until the sounds load`() = runBlocking {
        val speaker = FakeSpeaker(bank)
        var now = 0.0
        val feedback = GameFeedback(speaker, FakeDefaults(), uptime = { now })
        feedback.setActive(true)
        feedback.play(Cue.ROAD_BUILT)
        assertTrue(speaker.played.isEmpty() && speaker.starts == 0)
        assertEquals(listOf(Haptic.IMPACT), speaker.buzzes)

        feedback.load()
        assertEquals(1, speaker.starts)
        feedback.interruption(interrupted = false, silent = true)
        assertEquals(1, speaker.stops)
        now += 1
        feedback.play(Cue.ROAD_START)
        assertTrue(speaker.played.isEmpty())
        assertEquals(Haptic.LIGHT_IMPACT, speaker.buzzes.last())
        feedback.interruption(interrupted = true, silent = false)
        now += 1
        feedback.play(Cue.REFUSED)
        assertEquals(2, speaker.buzzes.size)
        feedback.interruption(interrupted = false, silent = false)
        assertEquals(2, speaker.starts)
        now += 1
        feedback.play(Cue.TICK)
        assertEquals(1, speaker.played.size)
        assertEquals(Haptic.SELECTION, speaker.buzzes.last())
        feedback.mix = feedback.mix.copy(haptics = false)
        now += 1
        feedback.play(Cue.UNLOCK)
        assertEquals(3, speaker.buzzes.size)
        feedback.setActive(false)
        assertEquals(2, speaker.stops)
        now += 1
        feedback.play(Cue.TICK)
        assertEquals(2, speaker.played.size)
    }

    @Test
    fun `the touch of each cue matches iOS`() {
        val touches = mapOf(
            Cue.TOOL to null,
            Cue.CHOOSE to Haptic.SELECTION,
            Cue.TICK to Haptic.SELECTION,
            Cue.ROAD_START to Haptic.LIGHT_IMPACT,
            Cue.ROAD_BUILT to Haptic.IMPACT,
            Cue.REFUSED to Haptic.WARNING,
            Cue.UPGRADE to Haptic.IMPACT,
            Cue.PLACE to Haptic.IMPACT,
            Cue.DEMOLISH to Haptic.IMPACT,
            Cue.SIGN to Haptic.SELECTION,
            Cue.LOOK to Haptic.SELECTION,
            Cue.CLOSE to null,
            Cue.PAUSE to null,
            Cue.UNDO to Haptic.SELECTION,
            Cue.GROW to null,
            Cue.UNLOCK to Haptic.SUCCESS,
            Cue.LETTER to null,
            Cue.THANKS to null,
        )
        assertEquals(touches, Cue.entries.associateWith { it.haptic })
    }

    @Test
    fun `sound settings preview and keep their iOS names`() {
        var mix = SoundMix(muted = true)
        assertTrue(mix.canPreview)
        mix = mix.copy(haptics = false)
        assertFalse(mix.canPreview)
        mix = mix.copy(muted = false)
        assertTrue(mix.canPreview)
        mix = mix.copy(effects = 0f)
        assertFalse(mix.canPreview)
        mix = mix.copy(effects = 1f, master = 0f)
        assertFalse(mix.canPreview)
        mix = mix.copy(haptics = true)
        assertTrue(mix.canPreview)
        val stored = Json.encodeToString(mix)
        assertEquals(mix, Json.decodeFromString<SoundMix>(stored))

        // What the iOS game writes.
        val ios = """{"muted":true,"master":0.5,"effects":0.25,"music":0,"environment":1,"frequency":"regular","haptics":false}"""
        assertEquals(SoundMix(true, 0.5f, 0.25f, 0f, 1f, SoundMix.Frequency.REGULAR, false), Json.decodeFromString<SoundMix>(ios))

        // The settings last across launches, and a damaged one starts over.
        val defaults = FakeDefaults()
        GameFeedback(FakeSpeaker(null), defaults).mix = mix
        assertEquals(mix, GameFeedback(FakeSpeaker(null), defaults).mix)
        defaults.values["gameFeedback"] = "{"
        assertEquals(SoundMix(), GameFeedback(FakeSpeaker(null), defaults).mix)
    }

    @Test
    fun `cues wait their gap`() {
        val gate = CueGate()
        assertTrue(gate.accept(Cue.TICK, 1.0))
        assertFalse(gate.accept(Cue.TICK, 1.05))
        assertTrue(gate.accept(Cue.ROAD_BUILT, 1.06))
        assertTrue(gate.accept(Cue.TICK, 1.3))
    }

    @Test
    fun `music plays each song once a round and rests half an hour`() {
        val history = MusicHistory()
        for (song in bank.songs) {
            assertTrue(song in history.available(bank.songs, 100.0, occasional = true))
            history.record(song, 100.0)
        }
        assertTrue(history.available(bank.songs, 500.0, occasional = true).isEmpty())
        val next = history.available(bank.songs, 1901.0, occasional = true)
        assertTrue(next.size == 4 && bank.songs.last() !in next)
    }

    @Test
    fun `the session cues what the street tool did`() = checking {
        val store = store("Cues")
        store.add(river)
        val session = session(store)
        val heard = mutableListOf<Cue>()
        session.cue = { heard += it }
        session.load(Source.Resume)
        session.settle()
        assertTrue(heard.isEmpty())
        session.street()
        heard.clear()
        val start = Stroke(Point(130.0, 400.0), 1.0)
        session.touch(start, ended = true)
        session.settle()
        assertEquals(listOf(Cue.ROAD_START), heard)
        var drag = start
        for (x in listOf(323.0, 369.0, 370.0, 371.0)) {
            drag = drag.moved(Point(x, 400.0))
            session.touch(drag, ended = false)
            session.settle()
        }
        assertEquals(listOf(Cue.ROAD_START, Cue.TICK), heard)
        session.cancelTouch()
        session.settle()
        assertTrue(heard.last() == Cue.TICK && !session.canUndo)
        session.touch(Stroke(Point(370.0, 400.0), 1.0), ended = true)
        session.settle()
        assertEquals(listOf(Cue.ROAD_START, Cue.TICK, Cue.ROAD_BUILT), heard)
        session.undo()
        session.settle()
        assertEquals(Cue.UNDO, heard.last())
        session.clearStart()
        session.touch(Stroke(Point(250.0, 400.0), 1.0), ended = true)
        session.settle()
        assertEquals(Cue.REFUSED, heard.last())
    }

    // Not in the Swift check: the soundscape of the town. Music waits 30 to
    // 75 seconds and rests between pieces. The river sounds near water,
    // traffic only while the town plays, and a detail fits the hour.
    @Test
    fun `the soundscape follows the clock, the camera and the town`() = checking {
        val session = soundscape("Atmosphere")
        val speaker = FakeSpeaker(bank)
        val defaults = FakeDefaults()
        var now = 1_000_000.0
        val atmosphere = Atmosphere(bank, speaker, defaults, clock = { now }, random = Random(3))
        val mix = SoundMix(frequency = SoundMix.Frequency.REGULAR)
        atmosphere.update(session, 400.0, 800.0, mix)
        assertTrue(speaker.tracks.none { it.file in bank.songs })
        val level = mix.volume * mix.environment
        assertEquals(level * 0.8f, speaker.track("wind.wav").volume, 1e-6f)
        assertEquals(level, speaker.track("river.wav").volume, 1e-6f)
        assertEquals(0f, speaker.track("traffic.wav").volume)
        assertTrue(speaker.tracks.all { it.looping })

        // Far from the river, the river falls silent.
        session.camera = Camera(30.0, 60.0, 1.2)
        atmosphere.update(session, 400.0, 800.0, mix)
        assertEquals(0f, speaker.track("river.wav").volume)

        // The first song comes within 75 seconds, and is saved as played.
        now += 76
        atmosphere.update(session, 400.0, 800.0, mix)
        val song = speaker.tracks.single { it.file in bank.songs }
        assertTrue(song.playing && !song.looping)
        assertEquals(mix.volume * mix.music, song.volume)
        assertTrue(song.file in defaults.values["musicHistory"]!!)
        // A detail plays only while the town plays.
        assertTrue(speaker.tracks.none { it.file == "birds.wav" || it.file == "night.wav" })

        // A song that ends leaves a rest of one to two and a half minutes.
        song.playing = false
        atmosphere.update(session, 400.0, 800.0, mix)
        assertTrue(song.stopped)
        now += 59
        atmosphere.update(session, 400.0, 800.0, mix)
        assertEquals(1, speaker.tracks.count { it.file in bank.songs })
        now += 92
        session.playing = true
        atmosphere.update(session, 400.0, 800.0, mix)
        session.playing = false
        val songs = speaker.tracks.filter { it.file in bank.songs }
        assertEquals(2, songs.size)
        assertTrue(songs[1].file != song.file)
        val hour = session.status!!.clock.takeLast(5).take(2).toInt()
        val detail = if (hour < 6 || hour >= 19) "night.wav" else "birds.wav"
        assertTrue(speaker.track(detail).playing)

        // Pausing keeps the song to go on later and stops the rest.
        atmosphere.pause()
        assertFalse(songs[1].playing || speaker.track("wind.wav").playing || speaker.track(detail).playing)
        atmosphere.update(session, 400.0, 800.0, mix)
        assertTrue(songs[1].playing)
        // Music turned off stops the song for good.
        atmosphere.updateMix(mix.copy(frequency = SoundMix.Frequency.OFF))
        assertTrue(songs[1].stopped)
    }

    // By day, close to a home, its door may take the place of the birds. It
    // comes from the side the home is on.
    @Test
    fun `a building near the middle of the view speaks by day`() = checking {
        val session = soundscape("Street")
        val map = session.map!!.snapshot.buildings
        val home = Point(map[0].toDouble(), map[1].toDouble())
        val speaker = FakeSpeaker(bank)
        var now = 1_000_000.0
        val atmosphere = Atmosphere(bank, speaker, FakeDefaults(), clock = { now }, random = Random(3))
        session.enqueue { session.change { game -> game.advance(100u).let { true } } }
        session.settle()
        assertTrue(session.status!!.clock.takeLast(5).take(2).toInt() in 7..20)
        suspend fun listen(zoom: Double, pause: Boolean = false, stop: Boolean = false): List<String> {
            session.camera = Camera(home.x + 20, home.y, zoom)
            val before = speaker.asked.size
            repeat(30) {
                now += 100
                session.playing = true
                atmosphere.update(session, 400.0, 800.0, SoundMix(frequency = SoundMix.Frequency.OFF))
                if (pause) atmosphere.pause()
                if (stop) session.playing = false
                session.settle()
            }
            session.playing = false
            return speaker.asked.drop(before)
        }
        assertTrue("door.wav" !in listen(1.9))
        val near = listen(2.5)
        assertTrue("door.wav" in near && "birds.wav" in near)
        val (pan, pitch) = speaker.voices.last()
        // The home is 20 m to the left in a view of 160 m.
        assertEquals(-0.125f, pan, 1e-3f)
        assertTrue(pitch in 0.9f..1.1f)
        // A sound that Rust still looked for when the game paused is lost.
        assertTrue("door.wav" !in listen(2.5, pause = true))
        // So is one of a town that stopped, as each town does that gives way
        // to another.
        assertTrue("door.wav" !in listen(2.5, stop = true))
    }

    // MediaPlayer fails on a bad file each time it tries. A file that
    // cannot open, or breaks before it opens, three times in a row is not
    // tried again in this run. Each try follows a rest of 5 seconds.
    @Test
    fun `a file that keeps failing is tried three times`() = checking {
        val session = soundscape("Unusable")
        val speaker = FakeSpeaker(bank)
        speaker.refuse = setOf("river.wav")
        speaker.breaking = setOf("wind.wav")
        var now = 1_000_000.0
        val atmosphere = Atmosphere(bank, speaker, FakeDefaults(), clock = { now }, random = Random(3))
        repeat(120) {
            atmosphere.update(session, 400.0, 800.0, SoundMix())
            now += 1
        }
        assertEquals(3, speaker.asked.count { it == "wind.wav" })
        assertTrue(speaker.tracks.filter { it.file == "wind.wav" }.all { it.stopped })
        assertEquals(3, speaker.asked.count { it == "river.wav" })
        assertTrue(speaker.track("traffic.wav").playing)
    }

    // A media server that restarts for a few seconds fails a file once.
    // After the rest it opens and plays.
    @Test
    fun `a file that fails once plays after the rest`() = checking {
        val session = soundscape("Once")
        val speaker = FakeSpeaker(bank)
        speaker.refuse = setOf("wind.wav")
        var now = 1_000_000.0
        val atmosphere = Atmosphere(bank, speaker, FakeDefaults(), clock = { now }, random = Random(3))
        atmosphere.update(session, 400.0, 800.0, SoundMix())
        speaker.refuse = emptySet()
        now += 4
        atmosphere.update(session, 400.0, 800.0, SoundMix())
        assertEquals(1, speaker.asked.count { it == "wind.wav" })
        now += 1.5
        atmosphere.update(session, 400.0, 800.0, SoundMix())
        assertTrue(speaker.track("wind.wav").playing)
    }

    // A loop that breaks once it has opened, as when the phone's media
    // server restarts, is freed and made again after a rest of 5 seconds.
    // If the server is not back yet, it rests and tries again.
    @Test
    fun `a broken loop is made again after a rest`() = checking {
        val session = soundscape("Broken")
        val speaker = FakeSpeaker(bank)
        var now = 1_000_000.0
        val atmosphere = Atmosphere(bank, speaker, FakeDefaults(), clock = { now }, random = Random(3))
        val mix = SoundMix()
        atmosphere.update(session, 400.0, 800.0, mix)
        val wind = speaker.track("wind.wav")
        wind.failed = true
        atmosphere.update(session, 400.0, 800.0, mix)
        assertTrue(wind.stopped)
        now += 4
        atmosphere.update(session, 400.0, 800.0, mix)
        assertEquals(1, speaker.asked.count { it == "wind.wav" })
        now += 1.5
        atmosphere.update(session, 400.0, 800.0, mix)
        val again = speaker.track("wind.wav")
        assertTrue(again !== wind && again.playing)
        assertEquals(mix.volume * mix.environment * 0.8f, again.volume, 1e-6f)
        // It cannot open yet, so it rests again, then opens.
        again.ready = false
        again.failed = true
        atmosphere.update(session, 400.0, 800.0, mix)
        assertTrue(again.stopped)
        now += 5.5
        atmosphere.update(session, 400.0, 800.0, mix)
        assertEquals(3, speaker.asked.count { it == "wind.wav" })
        assertTrue(speaker.track("wind.wav").playing)
    }

    // River crossing, with the camera on the river.
    private suspend fun Checking.soundscape(name: String): Session {
        val store = store(name)
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        session.camera = Camera(250.0, 400.0, 1.2)
        return session
    }

    @Test
    fun `cue names match the bank`() {
        assertEquals("roadStart", Cue.ROAD_START.sound)
        assertEquals("tick", Cue.TICK.sound)
    }

    internal class FakeDefaults : Defaults {
        val values = mutableMapOf<String, String>()
        override fun string(key: String) = values[key]
        override fun set(key: String, value: String) {
            values[key] = value
        }
    }

    internal class FakeTrack(override val file: String, val looping: Boolean) : Track {
        override var ready = true
        override var failed = false
        override var playing = false
        override var volume = 1f
        var stopped = false
        override fun setVolume(level: Float, fade: Double) {
            volume = level
        }

        override fun play(): Boolean {
            playing = true
            return true
        }

        override fun pause() {
            playing = false
        }

        override fun stop() {
            playing = false
            stopped = true
        }
    }

    internal class FakeSpeaker(private val bank: SoundBank?) : Speaker {
        val played = mutableListOf<Pair<Voice, Float>>()
        val buzzes = mutableListOf<Haptic>()
        val tracks = mutableListOf<FakeTrack>()
        var starts = 0
        var stops = 0
        // Files that cannot open, and every file asked for.
        var refuse = emptySet<String>()
        // Files whose players break before they open.
        var breaking = emptySet<String>()
        val asked = mutableListOf<String>()
        // The side and the pitch of each street sound.
        val voices = mutableListOf<Pair<Float, Float>>()

        // The last player of this file.
        fun track(file: String) = tracks.last { it.file == file }

        override suspend fun load() = bank
        override fun start(): Boolean {
            starts += 1
            return true
        }

        override fun stop() {
            stops += 1
        }

        override fun play(voice: Voice, level: Float) {
            played += voice to level
        }

        override fun track(file: String, looping: Boolean): FakeTrack? {
            asked += file
            if (file in refuse) return null
            return FakeTrack(file, looping).also {
                if (file in breaking) {
                    it.ready = false
                    it.failed = true
                }
                tracks += it
            }
        }

        override fun voice(file: String, pan: Float, pitch: Float): Track? {
            voices += pan to pitch
            return track(file, looping = false)
        }

        override fun buzz(haptic: Haptic) {
            buzzes += haptic
        }

        override fun close() {}
    }

    // The frames of an MP3 file, each MPEG-1 layer III at 44.1 kHz in one
    // channel, from its tag to its end. An ID3v1 tag may close the file.
    // Zero when a frame is missing or of another kind.
    private fun mp3Frames(file: File): Int {
        val bytes = file.readBytes()
        var end = bytes.size
        if (end >= 128 && bytes.decodeToString(end - 128, end - 125) == "TAG") end -= 128
        var at = 0
        if (bytes.decodeToString(0, 3) == "ID3") {
            at = 10 + (0 until 4).fold(0) { size, k -> (size shl 7) or (bytes[6 + k].toInt() and 0x7f) }
        }
        val kbps = intArrayOf(0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0)
        var frames = 0
        while (at < end) {
            if (end - at < 4) return 0
            val header = (0 until 4).map { bytes[at + it].toInt() and 0xff }
            val frame = header[0] == 0xff && header[1] and 0xfe == 0xfa
            val rate44k = (header[2] shr 2) and 3 == 0
            val mono = header[3] shr 6 == 3
            val bitrate = kbps[header[2] shr 4]
            if (!frame || !rate44k || !mono || bitrate == 0) return 0
            at += 144 * bitrate * 1000 / 44100 + ((header[2] shr 1) and 1)
            frames += 1
        }
        return if (at == end) frames else 0
    }

    // The length of an MPEG-4 file in seconds, from the header of its movie.
    // Its boxes must cover the whole file, and one must hold the media.
    private fun songSeconds(file: File): Double {
        val data = ByteBuffer.wrap(file.readBytes())
        val top = boxes(data)
        check(top.any { it.type == "mdat" && it.end - it.body > 8 }) { "$file holds no media" }
        val movie = top.single { it.type == "moov" }
        val header = boxes(data.slice(movie.body, movie.end - movie.body)).single { it.type == "mvhd" }
        val mvhd = data.slice(movie.body + header.body, header.end - header.body)
        // A version 1 header has times of 8 bytes, version 0 of 4.
        val long = mvhd.get().toInt() == 1
        mvhd.position(if (long) 20 else 12)
        val scale = mvhd.getInt()
        val duration = if (long) mvhd.getLong() else mvhd.getInt().toLong() and 0xffffffffL
        return duration.toDouble() / scale
    }

    // An MPEG-4 box: its type, and where its body starts and it ends.
    private class Box(val type: String, val body: Int, val end: Int)

    // The boxes that fill `data` from start to end, or a failure.
    private fun boxes(data: ByteBuffer): List<Box> {
        val found = mutableListOf<Box>()
        data.position(0)
        while (data.remaining() > 0) {
            val start = data.position()
            check(data.remaining() >= 8) { "A box is cut short" }
            var size = data.getInt().toLong() and 0xffffffffL
            val type = ByteArray(4).also(data::get).decodeToString()
            if (size == 1L) size = data.getLong() else if (size == 0L) size = (data.limit() - start).toLong()
            check(size >= data.position() - start && start + size <= data.limit()) { "The $type box is broken" }
            found += Box(type, data.position(), (start + size).toInt())
            data.position((start + size).toInt())
        }
        return found
    }

    // The loudest sample of a 16-bit wave file, from 0 to 1.
    private fun wavePeak(file: File): Float {
        val data = ByteBuffer.wrap(file.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
        check(data.getShort(20).toInt() == 1 && data.getShort(34).toInt() == 16) { "$file is not 16-bit PCM" }
        var peak = 0
        data.position(44)
        while (data.remaining() >= 2) peak = maxOf(peak, abs(data.getShort().toInt()))
        return peak / 32768f
    }
}
