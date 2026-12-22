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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.core.graphics.createBitmap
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
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// A small picture of each town for the list of towns: the middle of what
// the player last saw. It is drawn when the list opens and when the app
// leaves the screen. The pictures stay on this phone, in a folder that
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

    // What the last picture shows. The same view needs no new one.
    private var last: Triple<UUID, MapPaths, Camera?>? = null
    private var towns = emptyList<Slot>()

    // Counts the pictures as they change, so the list reads them again.
    var changes by mutableIntStateOf(0)
        private set

    private fun file(id: UUID) = File(folder, "$id.webp")

    // Draw the open town as it is now. A sandbox has no place in the list.
    fun take() {
        val paths = session.map ?: return
        val id = session.slots.firstOrNull()?.id ?: return
        val next = Triple(id, paths, session.camera)
        if (session.loading || session.sandbox || last == next) return
        last = next
        val screen = context.resources.configuration
        val width = screen.screenWidthDp.toDouble()
        val height = screen.screenHeightDp.toDouble()
        val camera = Camera.viewing(
            session.camera, paths.openingFrame, paths.snapshot.tiles, width, height, Bounds(0.0, 0.0, width, height))
        change { write(file(id), draw(paths, camera, minOf(width, height * WIDTH / HEIGHT))) }
    }

    // The list of towns changed. A copy made with "Save a copy" goes second
    // and starts with the picture of the town it came from. The picture of
    // a town that is gone goes too.
    fun follow(slots: List<Slot>) {
        val before = towns
        towns = slots
        if (slots.isEmpty()) return
        val copy = slots.getOrNull(1)?.takeIf { added ->
            before.firstOrNull()?.id == slots[0].id && before.none { it.id == added.id }
        }
        change {
            val source = file(slots[0].id)
            if (copy != null && source.exists()) source.copyTo(file(copy.id), overwrite = true)
            val kept = slots.map { file(it.id).name }.toSet()
            folder.listFiles().orEmpty().filter { it.name !in kept }.forEach { it.delete() }
        }
    }

    // A town without a picture is no failure, so nothing here reports one.
    private fun change(work: () -> Unit) {
        scope.launch {
            withContext(queue) { runCatching(work) }
            changes += 1
        }
    }

    // Null for a town that has not been open since the game draws pictures.
    suspend fun read(slot: Slot): ImageBitmap? = withContext(queue) {
        BitmapFactory.decodeFile(file(slot.id).path)?.asImageBitmap()
    }

    // `wide` is how much of the screen the picture shows, in dp.
    private fun draw(paths: MapPaths, camera: Camera, wide: Double): Bitmap {
        val picture = createBitmap(WIDTH, HEIGHT)
        val scale = (camera.zoom * WIDTH / wide).toFloat()
        val canvas = Canvas(picture)
        canvas.drawColor(MapArtwork.GRASS)
        canvas.translate(WIDTH / 2f, HEIGHT / 2f)
        canvas.scale(scale, scale)
        canvas.translate(-camera.x.toFloat(), -camera.y.toFloat())
        MapArtwork(lots).draw(canvas, MapShapes(paths), scale, scale)
        return picture
    }

    private fun write(file: File, picture: Bitmap) {
        folder.mkdirs()
        val draft = File(folder, "draft")
        @Suppress("DEPRECATION")
        val format = if (Build.VERSION.SDK_INT >= 30) Bitmap.CompressFormat.WEBP_LOSSY else Bitmap.CompressFormat.WEBP
        draft.outputStream().use { picture.compress(format, 80, it) }
        picture.recycle()
        draft.renameTo(file)
    }

    private companion object {
        // The size of the web game's pictures.
        const val WIDTH = 224
        const val HEIGHT = 144
    }
}

// What the list says about a town, beside its picture, or below it where a
// large font needs the whole row. A town without one shows plain grass.
@Composable
internal fun Pictured(
    pictures: TownPictures, slot: Slot, modifier: Modifier = Modifier, words: @Composable ColumnScope.() -> Unit,
) {
    val image by produceState<ImageBitmap?>(null, slot.id, pictures.changes) { value = pictures.read(slot) }

    @Composable
    fun Picture() {
        Box(Modifier.size(84.dp, 54.dp).clip(RoundedCornerShape(10.dp)).background(Color(MapArtwork.GRASS))) {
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
