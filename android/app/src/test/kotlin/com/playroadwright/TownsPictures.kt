package com.playroadwright

import androidx.compose.ui.semantics.SemanticsProperties
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.viewing
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Slot
import com.playroadwright.help.showHelp
import com.playroadwright.progression.LevelHints
import com.playroadwright.towns.TownPictures
import com.playroadwright.towns.replacePicture
import com.playroadwright.towns.showTowns
import java.io.IOException
import java.io.RandomAccessFile
import java.nio.file.Files
import java.time.Duration
import java.util.UUID
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.townFileNotes

// The menu, the town library, new games, copies and the sandbox.
class TownsPictures : Pictures() {
    @Test fun menu() = picture("menu") { click("Menu") }

    @Test
    @Config(qualifiers = "+land")
    fun menuLandscape() = picture("menu-landscape") { click("Menu") }

    // The Menu button waits while a town loads, as the iOS bar does. A long
    // run of steps keeps the town's worker busy, so the load waits behind
    // it while the screen draws a frame.
    @Test fun menuWaitsForLoad() = app {
        session.playing = false
        session.step(UShort.MAX_VALUE.toInt())
        session.load(Source.Resume)
        Picture.frames(Duration.ofMillis(16))
        assertTrue(session.loading)
        assertTrue(SemanticsProperties.Disabled in find("Menu").second.config)
        settle()
        assertFalse(SemanticsProperties.Disabled in find("Menu").second.config)
    }

    // Settings shows always, as on iOS, and holds the sound settings.
    @Test fun settings() = picture("settings") {
        click("Menu")
        click("Settings")
        find("Sound & haptics")
    }

    // Fit town forgets the view, and the town fits the screen again.
    @Test fun fitTown() = app {
        click("Menu")
        click("Fit town")
        assertNull(session.camera)
        assertFalse(model.menu)
    }

    // The sounds of the town come from what the map shows. This town has
    // streets and buildings beyond its first tile, and the map fits them all.
    @Test fun fitTownView() = app {
        open(playtest("level-25"))
        session.fitTown()
        settle()
        val metrics = activity.resources.displayMetrics
        val wide = metrics.widthPixels / metrics.density.toDouble()
        val high = metrics.heightPixels / metrics.density.toDouble()
        val paths = session.map!!
        fun Camera.shows(at: Point): Boolean =
            abs(at.x - x) <= wide / zoom / 2 && abs(at.y - y) <= high / zoom / 2
        val homes = paths.lots.map { Point(it.bounds.midX, it.bounds.midY) }
        val tile = Camera.viewing(null, null, paths.snapshot.tiles, wide, high, Bounds.EMPTY)
        assertFalse(homes.all(tile::shows))
        assertNull(session.camera)
        assertTrue(homes.all(session.viewed!!::shows))
        // Building on does not move the map, so the sounds stay with it.
        val before = session.viewed
        session.camera = Camera(1.0, 2.0, 3.0)
        settle()
        assertEquals(Camera(1.0, 2.0, 3.0), session.viewed)
        session.fitTown()
        settle()
        assertEquals(before, session.viewed)
    }

    // Every topic of Help, and what a search leaves of them.
    @Test fun help() = picture("help") {
        click("Menu")
        click("Help")
        find("Lane usage")
    }

    @Test
    @Config(qualifiers = "+land")
    fun helpLandscape() = picture("help-landscape") { showHelp(model) }

    @Test fun helpSearch() = picture("help-search") {
        click("Menu")
        click("Help")
        type("bridge radius")
        find("No results")
        type("radius")
        find("1 result")
        find("Hold radius")
    }

    // The hints come back beside the level, and the map with them.
    @Test fun helpHints() = app {
        val hints = LevelHints.of(activity)
        hints.show(false)
        click("Menu")
        click("Help")
        click("Show hints again")
        assertTrue(hints.shown)
        assertNull(model.sheets.shown)
        assertFalse(model.menu)
    }

    @Test fun towns() = picture("towns") {
        click("Menu")
        click("Saved games")
    }

    // Each town has a picture of where the player left it, its people and
    // the size of its file.
    @Test fun townsSaved() = picture("towns-saved") { savedTowns() }

    // A named copy shows below the current town, which keeps autosaving.
    @Test fun townsCopy() = picture("towns-copy") {
        click("Menu")
        click("Saved games")
        click("Save a copy")
        click("Save copy")
        assertEquals(listOf("River crossing", "River crossing copy"), session.slots.map { it.title })
    }

    // The note names the copy only once it is saved, and goes with it.
    @Test fun townsCopyNote() = app {
        val note = "Saved “River crossing copy” below. Autosave stays here."
        click("Menu")
        click("Saved games")
        assertThrows(IllegalStateException::class.java) { click(note) }
        click("Save a copy")
        click("Save copy")
        click(note)
        click("Delete River crossing copy from this device")
        click("Delete local save")
        assertEquals(listOf("River crossing"), session.slots.map { it.title })
        assertThrows(IllegalStateException::class.java) { click(note) }
    }

    // A copy starts with the picture of its town, which goes with the copy.
    // The sandbox draws none.
    @Test fun townsPictures() = app {
        val folder = activity.noBackupFilesDir.resolve("town-pictures")
        fun files() = folder.listFiles().orEmpty().map { it.name }.toSet()
        fun names() = session.slots.map { TownPictures.name(it.id) }.toSet()
        savedGames()
        Picture.run("the picture") { files() == names() && files().size == 1 }
        val drawn = folder.listFiles()!!.single()
        assertTrue(drawn.length() in 200..20_000)
        click("Save a copy")
        click("Save copy")
        Picture.run("the copy's picture") { files() == names() && files().size == 2 }
        assertEquals(1, folder.listFiles()!!.map { it.readBytes().toList() }.distinct().size)
        click("Delete River crossing copy from this device")
        click("Delete local save")
        Picture.run("the picture to go") { files() == names() && files().size == 1 }
        val before = drawn.lastModified()
        session.load(Source.Sandbox)
        settle()
        model.pictures.take()
        settle()
        assertEquals(before, drawn.lastModified())
    }

    // A backed-up town gets a new revision with each save, which leaves the
    // pictures as they are. A copy brings one new picture.
    @Test fun townsPictureVersions() = app {
        val town = session.slots.single()
        val other = town.copy(id = UUID.randomUUID())
        val copy = town.copy(id = UUID.randomUUID())
        fun versions(vararg slots: Slot) = slots.map { model.pictures.version(it.id) }
        model.pictures.take()
        model.pictures.follow(listOf(town, other))
        Picture.run("the picture") { versions(town, other) == listOf(1, 0) }
        model.pictures.follow(listOf(town.copy(revision = UUID.randomUUID()), other))
        model.pictures.follow(listOf(town, copy, other))
        Picture.run("the copy's picture") { versions(copy) == listOf(1) }
        settle()
        assertEquals(listOf(1, 1, 0), versions(town, copy, other))
    }

    // The old picture stays until the new one is whole.
    @Test fun townsPictureReplaced() {
        val folder = Files.createTempDirectory("pictures").toFile()
        val picture = folder.resolve("picture").apply { writeText("old") }
        fun drafts() = folder.list()!!.filter { it != "picture" }
        assertFalse(replacePicture(picture, folder) {
            it.write(1)
            false
        })
        assertThrows(IOException::class.java) { replacePicture(picture, folder) { throw IOException("full") } }
        assertEquals("old", picture.readText())
        assertTrue(replacePicture(picture, folder) {
            // Another one that is being written has a draft of its own.
            assertTrue(replacePicture(picture, folder) { other -> other.write("other".toByteArray()).let { true } })
            it.write("new".toByteArray())
            true
        })
        assertEquals("new", picture.readText())
        assertEquals(emptyList<String>(), drafts())
        folder.deleteRecursively()
    }

    // A picture that could not be written is drawn again, though the player
    // did not move.
    @Test fun townsPictureRetry() = app {
        val folder = activity.noBackupFilesDir.resolve("town-pictures")
        folder.writeText("in the way")
        model.pictures.take()
        settle()
        // Reading waits for the picture before it.
        assertNull(runBlocking { model.pictures.read(session.slots[0]) })
        assertTrue(folder.isFile && folder.delete())
        model.pictures.take()
        Picture.run("the picture") { folder.list().orEmpty().toList() == listOf(TownPictures.name(session.slots[0].id)) }
    }

    // A picture that cannot be read, or shows an older look of the map, is
    // drawn again from the file of the town, open or not.
    @Test fun townsPictureRedrawn() = app {
        val folder = activity.noBackupFilesDir.resolve("town-pictures").apply { mkdirs() }
        session.camera = Camera(160.0, 410.0, 1.6)
        session.saveCopy("Old plan")
        settle()
        val town = session.slots[1]
        val old = listOf("${town.id}.webp", "${town.id}-0.webp").map(folder::resolve)
        old.forEach { it.writeText("old") }
        fun picture() = folder.listFiles()!!.single { it.name.startsWith("${town.id}") && it !in old }
        assertNotNull(runBlocking { model.pictures.read(town) })
        val drawn = picture().readBytes()
        assertTrue(drawn.size in 200..20_000)
        picture().writeText("damaged")
        assertNotNull(runBlocking { model.pictures.read(town) })
        assertEquals(drawn.toList(), picture().readBytes().toList())
        model.pictures.follow(session.slots)
        Picture.run("the old pictures to go") { old.none { it.exists() } }
        assertTrue(picture().exists())
    }

    // The town went while its file was read for a picture.
    @Test fun townsPictureGone() = app {
        val folder = activity.noBackupFilesDir.resolve("town-pictures")
        val gone = session.slots[0].copy(id = UUID.randomUUID(), revision = session.slots[0].file)
        assertTrue(saved(gone).exists())
        assertNull(runBlocking { model.pictures.read(gone) })
        assertTrue(folder.list().orEmpty().none { it.startsWith("${gone.id}") })
    }

    // A save reads the file of the open town again, and no other.
    @Test fun townsSavedFacts() = app {
        savedTowns()
        val file = saved(session.slots[1])
        val people = Regex("\"people\": ?(\\d+)").find(file.readText())!!.groupValues[1].toUInt()
        val facts = townFileNotes(people, file.length().toULong()).let { "${it.people} · ${it.size}" }
        waitFor(facts)
        file.writeText("{}")
        step(1)
        assertFalse(session.saved)
        session.save()
        settle()
        assertTrue(session.saved)
        repeat(20) {
            Picture.frames(Duration.ofMillis(16))
            Thread.sleep(10)
        }
        find(facts)
    }

    // The clock runs on behind the list, so the town is ahead of its save.
    // Its size shows all the same, and follows the next save.
    @Test fun townsUnsavedFacts() = app {
        step(1)
        assertFalse(session.saved)
        savedGames()
        val file = saved(session.slots[0])
        fun size() = townFileNotes(null, file.length().toULong()).size + " on this device"
        val before = size()
        waitFor(before)
        step(3000)
        assertFalse(session.saved)
        find(before)
        session.save()
        settle()
        assertNotEquals(before, size())
        waitFor(size())
        step(1)
        find(size())
    }

    // An autosave of a town that plays fast lands after the next step, so the
    // town is never as it was saved. The size follows each save all the same.
    @Test fun townsPlayingFacts() = app {
        open(playtest("level-5"))
        savedGames()
        val file = saved(session.slots[0])
        fun size() = townFileNotes(null, file.length().toULong()).size + " on this device"
        val before = size()
        waitFor(before)
        session.step((100uL - session.status!!.tick % 100uL).toInt() + 1)
        settle()
        val last = session.status!!.tick + 1000uL
        // One more step is queued before each autosave begins.
        session.watch(object : Session.Watcher {
            override fun shown(previous: Status?, status: Status) {
                if (session.playing && status.tick % 100uL == 0uL) session.step(1)
            }
        })
        val states = mutableListOf<Boolean>()
        session.play(Playback.Speed.FASTEST)
        val playing = CoroutineScope(Dispatchers.Main).launch {
            session.play { deadline ->
                states += session.saved
                if (session.status!!.tick >= last) session.playing = false
                deadline
            }
        }
        Picture.run("the town to play") { playing.isCompleted }
        settle()
        assertTrue(states.none { it } && !session.saved)
        assertNotEquals(before, size())
        waitFor(size())
    }

    // Nobody has read this town, but it is no broken save.
    @Test fun townsLarge() = app {
        session.saveCopy("Metropolis")
        settle()
        val file = saved(session.slots[1])
        RandomAccessFile(file, "rw").use { it.setLength(20L shl 20) }
        savedGames()
        waitFor(townFileNotes(null, 20uL shl 20).size)
    }

    @Test fun townsRename() = picture("towns-rename") {
        click("Menu")
        click("Saved games")
        click("Rename town")
    }

    @Test fun townsExport() = picture("towns-export") {
        click("Menu")
        click("Saved games")
        click("Export River crossing")
    }

    @Test fun townsDelete() = picture("towns-delete") {
        session.saveCopy("Old plan")
        click("Menu")
        click("Saved games")
        click("Delete Old plan from this device")
    }

    @Test fun newGame() = picture("new-game") {
        click("Menu")
        click("Saved games")
        click("New game")
    }

    @Test
    @Config(qualifiers = "+land")
    fun townsSavedLandscape() = picture("towns-saved-landscape") {
        savedTowns()
        drag(450f, 360f, 450f, 40f)
    }

    @Test
    @Config(qualifiers = "+land")
    fun townsLandscape() = picture("towns-landscape") {
        click("Menu")
        click("Saved games")
    }

    // A turned phone shows New game only once the library scrolls up.
    @Test
    @Config(qualifiers = "+land")
    fun newGameLandscape() = picture("new-game-landscape") {
        click("Menu")
        click("Saved games")
        drag(450f, 360f, 450f, 60f)
        click("New game")
        assertTrue(model.sheets.shown != null)
    }

    // A new game opens, and its name goes to the top of the library.
    @Test fun newGameStarts() = app {
        click("Menu")
        click("Saved games")
        click("New game")
        click("Freight district")
        click("Start game")
        assertEquals("Freight district", session.slots.first().title)
        assertEquals(2, session.slots.size)
        assertNull(model.sheets.shown)
        assertFalse(model.menu)
    }

    @Test fun practice() = picture("practice") {
        click("Menu")
        click("All-tools copy")
    }

    // The copy opens with every tool. The town it came from stays.
    @Test fun practiceOpens() = app {
        click("Menu")
        click("All-tools copy")
        click("Create and open copy")
        assertEquals(listOf("River crossing copy", "River crossing"), session.slots.map { it.title })
        assertEquals(5u, session.status?.level)
        assertTrue(session.status?.freeBuild == true)
    }

    // System Back from the all-tools sheet goes back to the library, as
    // Cancel does.
    @Test fun practiceBack() = app {
        showTowns(model)
        click("All-tools copy")
        activity.onBackPressedDispatcher.onBackPressed()
        click("Save a copy")
        assertTrue(model.sheets.shown != null)
    }

    @Test fun sandboxAsk() = picture("sandbox-ask") {
        click("Menu")
        click("Start sandbox")
    }

    // The balance says Sandbox, and the menu offers only the way out.
    @Test fun sandbox() = picture("sandbox") {
        click("Menu")
        click("Start sandbox")
        click("Start sandbox")
        assertTrue(session.sandbox)
        click("Menu")
    }

    @Test fun sandboxLeaves() = app {
        session.load(Source.Sandbox)
        settle()
        click("Menu")
        click("Exit sandbox")
        click("Exit sandbox")
        assertFalse(session.sandbox)
        assertEquals(listOf("River crossing"), session.slots.map { it.title })
    }

    // The file of a saved town.
    private fun Picture.saved(slot: Slot) = activity.filesDir.resolve("towns").listFiles()!!
        .single { it.name.startsWith(slot.file.toString(), ignoreCase = true) }
}
