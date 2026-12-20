package com.playroadwright

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.playroadwright.game.Source
import com.playroadwright.game.StartMap
import com.playroadwright.game.TownStore
import java.io.File
import java.io.FileNotFoundException
import java.time.Duration
import java.util.Base64
import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Robolectric
import org.robolectric.RuntimeEnvironment
import org.robolectric.shadows.ShadowChoreographer

// What the player reads when a town file will not open: from Import, a
// file another app sends, Download & Play and the town that opens at
// launch. Each time the open town and the list stay as they were. The
// files are made up from River crossing.
class BadFilePictures : Pictures() {
    @Test fun importDamaged() = app {
        imports(SentFiles.put(river().copyOf(river().size / 2)), DAMAGED)
        shoot("bad-file-import-damaged")
    }

    @Test fun importNewer() = app {
        imports(SentFiles.put(newer()), NEWER)
        shoot("bad-file-import-newer")
    }

    // The sending app gives the size, so the file is refused unread. Read,
    // this one would open: it is River crossing.
    @Test fun importTooLarge() = app {
        imports(SentFiles.put(river(), size = TownStore.IMPORT_LIMIT + 1L), TOO_LARGE)
        shoot("bad-file-import-too-large")
    }

    // A file the sending app never gives, or that it lost on the way.
    @Test fun importUnreadable() = app { imports(SentFiles.put(null), DAMAGED) }

    // Without a size, the file is read until it passes the limit. Here it
    // is River crossing with spaces at the end, which would otherwise open.
    @Test fun importTooLargeUnsized() = app {
        val padded = river() + ByteArray(TownStore.IMPORT_LIMIT + 1 - river().size) { ' '.code.toByte() }
        imports(SentFiles.put(padded, size = null), TOO_LARGE)
    }

    // Download & Play of a backup that the server hands back damaged.
    // The sheet closes and the message shows over the town.
    @Test fun downloadDamaged() = app {
        val town = activity.assets.open("River.json").use { it.readBytes() }
        val server = CloudPictureServer(CloudPictureServer.backups, town.copyOf(town.size / 2))
        (activity.application as CloudTestApp).server = server::respond
        model.cloud.signIn(session) { "example" }
        Picture.run("the cloud") { !model.cloud.busy }
        settle()
        assertNotNull(model.cloud.user)
        val before = session.slots
        val map = session.map
        showTowns(model, TownPage.CLOUD)
        settle()
        // Tap the button's own action: a tap waits for the town, which
        // would fail on the message this picture is for.
        find("Download and play Harbour").second.config.getOrNull(SemanticsActions.OnClick)!!.action!!.invoke()
        Picture.run("the message") { !model.cloud.busy && !session.loading && session.error != null }
        assertEquals(DAMAGED, session.error)
        assertNull(model.cloud.notice)
        assertNull(model.sheets.shown)
        assertEquals(before, session.slots)
        assertSame(map, session.map)
        assertTrue(!session.playing)
        // The level button left with the sheet over it, and reads its hint
        // again on the worker's thread.
        Picture.run("the level hint") { runCatching { find("Bridge the river") }.isSuccess }
        shoot("bad-file-download-damaged")
    }

    // The last town will not open at launch. The message shows, and the
    // bar offers Saved games in place of the clock. The other town opens.
    @Test fun launchDamaged() = launch(river().copyOf(river().size / 2)) { other ->
        assertEquals(DAMAGED, session.error)
        shoot("bad-file-launch")
        session.error = null
        Picture.frames(Duration.ofMillis(200))
        find("Saved games")
        assertNull(session.map)
        session.load(Source.Open(other))
        settle()
        assertEquals(other, session.slots.first().id)
        assertNotNull(session.map)
    }

    @Test fun launchNewer() = launch(newer()) {
        assertEquals(NEWER, session.error)
        session.error = null
        Picture.frames(Duration.ofMillis(200))
        find("Saved games")
    }

    // Another app sends a damaged file as the app starts. The starter
    // town opens, and the message shows over it.
    @Test fun sentDamaged() {
        val file = SentFiles.put(river().copyOf(river().size / 2))
        start(Intent(Intent.ACTION_VIEW, file)) {
            Picture.run("the message") { !session.loading && session.error != null && session.map != null }
            assertEquals(DAMAGED, session.error)
            assertEquals(listOf("River crossing"), session.slots.map { it.title })
            assertEquals(session.slots, TownStore(towns()).slots())
            session.error = null
            settle()
        }
    }

    // Hand a file to the app as the file picker and other apps do, and
    // check that only a message comes of it.
    private fun Picture.imports(file: Uri, message: String) {
        val before = session.slots
        val map = session.map
        val files = towns().list()!!.toSet()
        model.open(file)
        Picture.run("the message") { !session.loading && session.error != null }
        assertEquals(message, session.error)
        assertEquals(before, session.slots)
        assertEquals(before, TownStore(towns()).slots())
        assertSame(map, session.map)
        assertEquals(files, towns().list()!!.toSet())
        // The message shows over the town.
        Picture.frames(Duration.ofMillis(200))
        find(message)
    }

    // Start the app with two towns, the last one played holding `data`.
    // The towns are written before the app starts, so this does not wait
    // for a town to show as `app` does. `body` gets the other town.
    private fun launch(data: ByteArray, body: Picture.(UUID) -> Unit) {
        val store = TownStore(towns())
        val other = store.add(river()).id
        store.create(StartMap.Seed(42u), "Sunny Hollow")
        val last = store.slots().first()
        File(towns(), "${last.file.toString().uppercase()}.json").writeBytes(data)
        val slots = store.slots()
        start(null) {
            Picture.run("the message") { !session.loading && session.error != null }
            Picture.frames(Duration.ofMillis(200))
            assertEquals(slots, session.slots)
            assertEquals(slots, store.slots())
            body(other)
            assertTrue(File(towns(), "${last.file.toString().uppercase()}.json").readBytes().contentEquals(data))
        }
    }

    // Start the app, with `intent` when another app sends one, and run
    // `body` at once, as `app` does once its town shows.
    private fun start(intent: Intent?, body: Picture.() -> Unit) {
        ShadowChoreographer.setPaused(true)
        ShadowChoreographer.setFrameDelay(Duration.ofMillis(16))
        val activity = Robolectric.buildActivity(MainActivity::class.java, intent).setup()
        try {
            Picture(activity.get()).use(body)
        } finally {
            activity.pause().stop().destroy()
            Picture.run("the town to save") { PlayModel.closing?.isActive != true }
            Picture.frames(Duration.ofMillis(16))
        }
    }

    // Write the screen as `take` does, without waiting for a town to show
    // and with the message on screen.
    @OptIn(ExperimentalRoborazziApi::class)
    private fun shoot(name: String) {
        Picture.frames(Duration.ofMillis(200))
        val file = File(System.getProperty("roadwright.shots")!!, "$name.png")
        check(!file.exists()) { "Two pictures are named $name" }
        captureScreenRoboImage(file.path)
    }

    private fun towns() = RuntimeEnvironment.getApplication().filesDir.resolve("towns")

    private fun river() = File(System.getProperty("roadwright.assets")!!, "River.json").readBytes()

    // River crossing, saved by a Roadwright whose save format is one ahead.
    private fun newer(): ByteArray {
        val text = river().decodeToString()
        val game = Regex(""""game":"([^"]+)"""").find(text)!!.groupValues[1]
        val bytes = Base64.getDecoder().decode(game)
        val version = (bytes[0].toInt() and 0xFF) or ((bytes[1].toInt() and 0xFF) shl 8) or
            ((bytes[2].toInt() and 0xFF) shl 16) or ((bytes[3].toInt() and 0xFF) shl 24)
        val next = version + 1
        for (i in 0 until 4) bytes[i] = (next shr (8 * i)).toByte()
        return text.replace(game, Base64.getEncoder().encodeToString(bytes)).encodeToByteArray()
    }

    private companion object {
        const val DAMAGED = "This town could not be opened. Check the original file."
        const val NEWER = "This town needs a newer version of Roadwright."
        const val TOO_LARGE = "Choose a town file smaller than 16 MiB."
    }
}

// Files that another app shares with this one, by a content address, as
// the file picker and the share sheet hand them over. A file may come
// with a size, and may not open at all.
class SentFiles : ContentProvider() {
    private class Sent(val data: ByteArray?, val size: Long?)

    override fun onCreate() = true

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, arguments: Array<out String>?, order: String?): Cursor {
        val sent = files.getValue(uri)
        return MatrixCursor(arrayOf(OpenableColumns.SIZE)).apply { addRow(arrayOf(sent.size)) }
    }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val data = files.getValue(uri).data ?: throw FileNotFoundException("$uri is gone")
        val file = File.createTempFile("sent", ".json").apply { writeBytes(data) }
        // The open descriptor still reads the file once it is deleted.
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).also { file.delete() }
    }

    override fun getType(uri: Uri) = "application/json"
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun delete(uri: Uri, selection: String?, arguments: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, arguments: Array<out String>?) = 0

    companion object {
        private const val AUTHORITY = "com.playroadwright.test.sent"
        private val files = mutableMapOf<Uri, Sent>()

        // Share `data` and give its address. A file with no data fails to
        // open. The size is that of the data unless given.
        fun put(data: ByteArray?, size: Long? = data?.size?.toLong()): Uri {
            Robolectric.setupContentProvider(SentFiles::class.java, AUTHORITY)
            val uri = Uri.parse("content://$AUTHORITY/${files.size}.json")
            files[uri] = Sent(data, size)
            return uri
        }
    }
}
