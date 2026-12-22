package com.playroadwright.game

import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.feedback.GameFeedback
import com.playroadwright.game.feedback.TownNews
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.letters.LetterMark
import com.playroadwright.game.letters.home
import com.playroadwright.game.letters.nextLetter
import com.playroadwright.game.letters.pin
import com.playroadwright.game.letters.readMark
import com.playroadwright.game.letters.selectedLetter
import com.playroadwright.game.letters.showLetterHome
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.map.world
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import com.playroadwright.game.towns.Camera
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

// The towns that ios/roundtrip.mjs writes beside River crossing.
@Serializable
private class LetterTowns(
    val before: String,
    val nearly: String,
    val free: String,
    val full: String,
    val said: String,
    val thanked: String,
    val quick: UInt,
    val drives: UInt,
    val pays: UInt,
    val most: Int,
    private val home: List<Double>,
    private val pin: List<Double>,
) {
    val homePoint get() = Point(home[0], home[1])
    val pinPoint get() = Point(pin[0], pin[1])
}

// Removes the building at a point, as the iOS building tool does, which
// is not here yet.
private class Remover(private val session: Session) : Tool {
    fun remove(at: Point) = session.enqueue {
        session.commit { game ->
            val target = game.buildingTarget(at.x.toFloat(), at.y.toFloat())
            target != null && game.removeBuilding(target)
        }
    }

    override fun touch(stroke: Stroke, ended: Boolean) {}
    override fun cancelTouch() {}
    override fun back() = false
    override val canGoBack = false
    override val hint: Hint? = null
}

// Ports ios/LettersCheck.swift. iOS opens the menu before each letter, to
// show that a letter closes it. The menu belongs to the app, so
// InspectionPictures.overviewLetters shows that instead.
class LettersCheck {
    // A home that goes up by itself rings a bell, but only in view.
    @Test
    fun `a home that grows is heard where it can be seen`() = checking {
        val session = session(store("Growth"))
        val heard = mutableListOf<Cue>()
        session.cue = { heard += it }
        var view: Bounds? = Bounds(-1e4, -1e4, 1e4, 1e4)
        TownNews(session) { view }
        session.load(Source.Import(river))
        session.settle()
        session.offerJobs()
        heard.clear()
        session.growHome()
        assertEquals(listOf(Cue.GROW), heard.filter { it == Cue.GROW })
        view = Bounds(5e3, 5e3, 6e3, 6e3)
        heard.clear()
        session.growHome()
        assertTrue(Cue.GROW !in heard)
    }

    // "Fit town" leaves the camera to the map, and so does a town that was
    // saved without one.
    @Test
    fun `a home that grows is heard before the map has moved`() = checking {
        val session = session(store("Growth unmoved"))
        val heard = mutableListOf<Cue>()
        session.cue = { heard += it }
        val feedback = GameFeedback(FeedbackCheck.FakeSpeaker(null), FeedbackCheck.FakeDefaults())
        TownNews(session, feedback)
        session.load(Source.Import(river))
        session.settle()
        session.offerJobs()
        session.camera = null
        session.shown = Camera(130.0, 400.0, 0.5)
        feedback.update(session, 400.0, 800.0)
        heard.clear()
        session.growHome()
        assertEquals(listOf(Cue.GROW), heard.filter { it == Cue.GROW })
        // The map fits what is built, which may be far from the first tile.
        session.shown = Camera(5e3, 5e3, 0.5)
        heard.clear()
        session.growHome()
        assertTrue(Cue.GROW !in heard)
    }

    // The homes of another town grew earlier, so they are no news.
    @Test
    fun `a town with more grown homes opens in silence`() = checking {
        val store = store("Growth switch")
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        session.offerJobs()
        session.growHome()
        session.flush()
        val grown = session.slots.single()
        val heard = mutableListOf<Cue>()
        session.cue = { heard += it }
        TownNews(session) { Bounds(-1e4, -1e4, 1e4, 1e4) }
        session.load(Source.Import(river))
        session.settle()
        assertEquals(0u, session.ask { it.grownHomes().count })
        session.load(Source.Open(grown.id))
        session.settle()
        assertTrue(session.ask { it.grownHomes().count }!! > 0u)
        session.step(1)
        session.settle()
        assertTrue(Cue.GROW !in heard)
    }

    // Homes grow by themselves only without the building cards, and only for
    // jobs that nobody has.
    private suspend fun Session.offerJobs() {
        enqueue {
            change { game ->
                game.setFreeBuild(true)
                game.allowAllBuildings()
                val office = game.buildingCatalogue().indexOfFirst { it.name == "Small office" }.toUInt()
                (300..600 step 40).count { game.buildingSite(146f, it.toFloat(), office, null, true).allowed } > 0
            }
        }
        settle()
    }

    // Play until one more home has grown.
    private suspend fun Session.growHome() {
        suspend fun homes() = ask { it.grownHomes().count }!!
        val before = homes()
        repeat(100) {
            step(200)
            settle()
            if (homes() > before) return
        }
        error("No home grew")
    }

    @Test
    fun checkLetters() = checking {
        val file = File(System.getProperty("roadwright.town") + ".letters")
        check(file.exists()) { "Run scripts/android.sh first. It writes $file." }
        val towns = Json { ignoreUnknownKeys = true }.decodeFromString<LetterTowns>(file.readText())
        val store = store("Letters")
        val session = session(store)
        val inspection = Inspection(session)
        val heard = mutableListOf<Cue>()
        session.cue = { heard += it }
        TownNews(session) { null }
        fun news() = heard.filter { it == Cue.LETTER || it == Cue.THANKS }.also { heard.clear() }
        suspend fun open(text: String) {
            store.add(text.encodeToByteArray())
            session.load(Source.Resume)
            session.settle()
            assertNull(session.error)
            assertNull(inspection.letters.lastWriter)
        }
        suspend fun play(steps: ULong) {
            val end = session.status!!.tick + steps
            session.playing = true
            session.play { deadline ->
                if (session.status!!.tick == end) session.playing = false
                deadline
            }
            session.waitForInput()
        }

        // These are the exact towns used for the browser checks.
        open(towns.before)
        assertTrue(inspection.letters.open.isEmpty())
        play(200u)
        assertEquals(towns.said, inspection.letters.open.firstOrNull()?.said)
        // A new letter rings once. What a town holds when it opens is not
        // news.
        assertEquals(listOf(Cue.LETTER), news())

        open(towns.full)
        val all = inspection.letters.open
        assertEquals(towns.most, all.size)
        assertTrue(news().isEmpty())
        for (letter in all + all[0]) {
            inspection.nextLetter()
            session.settle()
            assertTrue(session.tool == null && inspection.inspector.expanded)
            assertEquals(letter.writer, inspection.inspector.detail?.frame?.writer)
            assertTrue(session.camera!!.x == letter.pin.x && session.camera!!.y == letter.pin.y)
        }
        val first = all[0]
        inspection.showLetterHome(first)
        session.settle()
        val home = inspection.inspector.detail!!.building!!
        // The building report prints Float coordinates as JSON decimals.
        assertTrue(home.point.x.toFloat() == first.homeX && home.point.y.toFloat() == first.homeY)
        assertTrue(home.people.any { it.id == first.writer && it.letter })
        inspection.inspectPerson(first.writer)
        session.settle()
        assertEquals(first.writer, inspection.selectedLetter?.writer)

        // The next button also works when we found a writer in a household.
        inspection.showLetterHome(all[1])
        session.settle()
        inspection.inspectPerson(all[1].writer)
        session.settle()
        inspection.nextLetter()
        session.settle()
        assertEquals(all[2].writer, inspection.selectedLetter?.writer)

        for (zoom in listOf(0.25, 4.0)) {
            val camera = Camera(first.pin.x, first.pin.y, zoom)
            val center = Point(180.0, 320.0)
            val tap = Point(180.0, 298.0)
            val tip = LetterMark.Envelope(all[1]).tip(camera, center)
            assertEquals(all[1].pin, camera.world(tip, center))
            assertNotNull(inspection.letters.hit(tap, camera, center))
            assertNull(inspection.letters.hit(Point(-5000.0, -5000.0), camera, center))
        }
        val budget = session.status!!.budget
        val remover = Remover(session)
        session.open(remover)
        remover.remove(first.home)
        session.settle()
        assertTrue(inspection.letters.open.none { it.writer == first.writer })
        assertTrue(inspection.letters.thanks.isEmpty() && inspection.inspector.detail == null)
        session.undo()
        session.settle()
        // Undo restores an empty home. Its former residents have left town.
        assertTrue(session.canRedo && session.status?.budget == budget)
        assertEquals(all.drop(1).map { it.writer }, inspection.letters.open.map { it.writer })
        assertTrue(inspection.letters.thanks.isEmpty())
        session.stopDrawing()
        inspection.showLetterHome(first)
        session.settle()
        assertEquals(true, inspection.inspector.detail?.building?.people?.isEmpty())

        for (free in listOf(false, true)) {
            open(if (free) towns.free else towns.nearly)
            val letter = inspection.letters.open[0]
            assertTrue(letter.home == towns.homePoint && letter.pin == towns.pinPoint)
            assertTrue(letter.quick == towns.quick && letter.needed == towns.drives)
            val paid = if (free) 0u else towns.pays
            assertEquals(paid, letter.reward)
            inspection.nextLetter()
            session.settle()
            assertTrue(inspection.inspector.detail!!.frame.usual.size >= 4)
            play(199u)
            val before = session.status!!
            assertTrue(news().isEmpty())
            play(1u)
            assertEquals(listOf(Cue.THANKS), news())
            val after = session.status!!
            assertTrue(inspection.inspector.detail == null && inspection.letters.open.isEmpty())
            assertEquals(paid.toInt(), after.budget - before.budget)
            val mail = after.mail!!
            assertTrue(mail.open.isEmpty() && mail.thanks.size == 1)
            val heart = mail.thanks[0]
            assertTrue(heart.home == letter.home && heart.paid == paid && heart.said == towns.thanked)
            assertEquals(1f, heart.left)
            var letters = inspection.letters
            assertEquals(free, letters.fresh[heart.at] == null)
            letters = letters.copy(reading = heart).receive(mail, after.tick)
            assertEquals(heart.said, letters.reading?.said)
            session.save()
            session.settle()
            session.load(Source.Resume)
            session.settle()
            assertNull(session.error)
            assertEquals(towns.thanked, inspection.letters.thanks.firstOrNull()?.said)
            assertTrue(inspection.letters.fresh.isEmpty() && session.status?.budget == after.budget)
            inspection.readMark(LetterMark.Heart(inspection.letters.thanks[0]))
            assertEquals(towns.thanked, inspection.letters.reading?.said)
            assertTrue(session.camera?.x == heart.home.x && session.camera?.y == heart.home.y)
            session.open(StreetTool(session))
            assertNull(inspection.letters.reading)
            val restored = store.resume()!!.game
            assertEquals(after.budget, restored.advance(0u).budget)
            restored.advance(2399u)
            assertTrue(restored.advance(0u).mail!!.thanks[0].left > 0)
            val expired = restored.advance(1u).mail!!
            assertTrue(expired.thanks.isEmpty())
            assertNull(letters.receive(expired, after.tick).reading)
        }
    }
}
