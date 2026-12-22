package com.playroadwright.towns

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.os.Build
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.core.graphics.createBitmap
import com.playroadwright.buildings.LocalLots
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.viewing
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Slot
import com.playroadwright.largeFont
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.look
import java.io.File
import java.io.OutputStream
import java.lang.ref.WeakReference
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// A small picture of each town for the list of towns: the middle of what
// the player last saw. It is drawn when the list opens and when the app
// leaves the screen. One that is missing or damaged is drawn from the file of
// its town when the list asks for it. The pictures stay on this phone, in a folder that
// Android backs up nowhere, as the game can always draw them again.
class TownPictures(
    private val context: Context,
    private val session: Session,
    private val lots: LotArt,
    private val scope: CoroutineScope,
) {
    private val folder = File(context.noBackupFilesDir, "town-pictures")

    // One at a time, so a copy finds the picture it is made from.
    private val queue = Dispatchers.IO.limitedParallelism(1)

    // What the last picture shows. The same view needs no new one. Only the
    // queue reads and writes it. It keeps no old map in memory.
    private var last: Triple<UUID, WeakReference<MapPaths>, Camera?>? = null
    private var towns = emptyList<Slot>()

    // How often the picture of a town changed, so that its row reads it
    // again.
    private val versions = mutableStateMapOf<UUID, Int>()

    fun version(id: UUID): Int = versions[id] ?: 0

    private fun file(id: UUID) = File(folder, name(id))

    // Draw the open town as it is now. A sandbox has no place in the list.
    fun take() {
        val paths = session.map ?: return
        val id = session.slots.firstOrNull()?.id ?: return
        val seen = session.camera
        if (session.loading || session.sandbox) return
        change {
            val same = last?.let { it.first == id && it.second.get() === paths && it.third == seen } == true
            if (same || !write(file(id), draw(paths, seen))) return@change null
            last = Triple(id, WeakReference(paths), seen)
            id
        }
    }

    // The list of towns changed. A copy made with "Save a copy" goes second
    // and starts with the picture of the town it came from. The picture of
    // a town that is gone goes too.
    fun follow(slots: List<Slot>) {
        val before = towns
        towns = slots
        // A save may bring a new revision of a town, but no new picture.
        if (slots.isEmpty() || slots.map { it.id }.toSet() == before.map { it.id }.toSet()) return
        val copy = slots.getOrNull(1)?.takeIf { added ->
            before.firstOrNull()?.id == slots[0].id && before.none { it.id == added.id }
        }
        change {
            val kept = slots.map { file(it.id).name }.toSet()
            folder.listFiles().orEmpty().filter { it.name !in kept }.forEach { it.delete() }
            val source = file(slots[0].id)
            if (copy == null || !source.exists()) return@change null
            source.copyTo(file(copy.id), overwrite = true)
            copy.id
        }
    }

    // Pictures on their way. The screenshot tests wait until there are none.
    internal var pending = 0
        private set

    private suspend fun <T> counted(work: suspend () -> T): T {
        pending += 1
        return try {
            work()
        } finally {
            pending -= 1
        }
    }

    // `work` answers the town that has a new picture, or null. A town
    // without a picture is no failure, so nothing here reports one.
    private fun change(work: () -> UUID?) {
        scope.launch {
            counted {
                val id = withContext(queue) { runCatching(work).getOrNull() } ?: return@counted
                versions[id] = version(id) + 1
            }
        }
    }

    // Null for a town that no picture can be drawn of.
    suspend fun read(slot: Slot): ImageBitmap? = counted {
        withContext(queue) { stored(slot.id) }?.let { return@counted it }
        val (paths, seen) = session.look(slot) ?: return@counted null
        withContext(queue) {
            // The town may have gone while its file was read. `follow` takes
            // away its picture, so do not write another one.
            if (session.slots.none { it.id == slot.id }) return@withContext null
            stored(slot.id) ?: runCatching { write(file(slot.id), draw(paths, seen)) }.let { stored(slot.id) }
        }
    }

    private fun stored(id: UUID): ImageBitmap? = BitmapFactory.decodeFile(file(id).path)?.asImageBitmap()

    // `seen` is where the player left the map, or null for the whole town.
    private fun draw(paths: MapPaths, seen: Camera?): Bitmap {
        val screen = context.resources.configuration
        val width = screen.screenWidthDp.toDouble()
        val height = screen.screenHeightDp.toDouble()
        val camera = Camera.viewing(
            seen, paths.openingFrame, paths.snapshot.tiles, width, height, Bounds(0.0, 0.0, width, height))
        // How much of the screen the picture shows, in dp.
        val wide = minOf(width, height * WIDTH / HEIGHT)
        val picture = createBitmap(WIDTH, HEIGHT)
        val scale = camera.zoom * WIDTH / wide
        val canvas = Canvas(picture)
        canvas.look(camera.copy(zoom = scale), WIDTH.toFloat(), HEIGHT.toFloat())
        MapArtwork(lots).draw(canvas, lots.shapes.built(paths) ?: MapShapes(paths, lots), scale.toFloat(), scale.toFloat())
        return picture
    }

    private fun write(file: File, picture: Bitmap): Boolean {
        folder.mkdirs()
        @Suppress("DEPRECATION")
        val format = if (Build.VERSION.SDK_INT >= 30) Bitmap.CompressFormat.WEBP_LOSSY else Bitmap.CompressFormat.WEBP
        return try {
            replacePicture(file, context.cacheDir) { picture.compress(format, 80, it) }
        } finally {
            picture.recycle()
        }
    }

    internal companion object {
        // Raise this when the map looks different, so that every picture is
        // drawn again.
        private const val ART = 2

        fun name(id: UUID) = "$id-$ART.webp"

        // The size of the web game's pictures.
        private const val WIDTH = 224
        private const val HEIGHT = 144
    }
}

// Put what `fill` writes in the place of `file` once all of it is there.
// `fill` answers whether it could. The draft is a new file in `drafts`,
// since the game of a closed screen may still draw beside the next one.
internal fun replacePicture(file: File, drafts: File, fill: (OutputStream) -> Boolean): Boolean {
    val draft = File.createTempFile("town-picture", null, drafts)
    try {
        return draft.outputStream().use(fill) && draft.renameTo(file)
    } finally {
        draft.delete()
    }
}

// What the list says about a town, beside its picture, or below it where a
// large font needs the whole row. A town without one shows plain grass.
@Composable
internal fun Pictured(
    pictures: TownPictures, slot: Slot, modifier: Modifier = Modifier, words: @Composable ColumnScope.() -> Unit,
) {
    val image by produceState<ImageBitmap?>(null, slot.id, pictures.version(slot.id)) { value = pictures.read(slot) }

    @Composable
    fun Picture() {
        Box(Modifier.size(84.dp, 54.dp).clip(RoundedCornerShape(10.dp)).background(Color(LocalLots.current.grass))) {
            // The name of the town says it all to a screen reader.
            image?.let { Image(it, contentDescription = null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
        }
    }
    if (largeFont()) {
        Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Picture()
            Column(verticalArrangement = Arrangement.spacedBy(4.dp), content = words)
        }
    } else {
        Row(modifier, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Picture()
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp), content = words)
        }
    }
}
