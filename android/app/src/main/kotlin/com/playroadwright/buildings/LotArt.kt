package com.playroadwright.buildings

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Path
import android.util.LruCache
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.core.graphics.createBitmap
import com.playroadwright.ShelterPictures
import com.playroadwright.VehicleSheets
import com.playroadwright.game.scenery.MapArt
import com.playroadwright.game.scenery.PlotLook
import com.playroadwright.game.scenery.PlotModel
import com.playroadwright.game.scenery.readMapArt
import com.playroadwright.game.scenery.readPlotArt
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.ShapeStore
import com.playroadwright.map.paint
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.ceil
import uniffi.roadwright_native.Plot

// The art of the flat map: its colours, textures and buildings, as
// scripts/android.sh writes them to the MapArt folder. `read` gives a file
// of that folder. Everything is read once, when first asked for. The map
// view and the threads that paint its pictures share one of these.
class LotArt(private val read: (String) -> ByteArray) {
    val map: MapArt by lazy { readMapArt(read("art.json").decodeToString()) }
    val plots: List<PlotModel> by lazy { readPlotArt(read("lots.json").decodeToString()) }

    // The colour of the bare ground.
    val grass: Int by lazy { paint(map.ground.grass.colour!!) }

    // The town's map as paths.
    val shapes = ShapeStore(this)

    // The sprites of vehicles and bus shelters, painted once for each size.
    val vehicles = VehicleSheets { map.vehicles }
    val shelters = ShelterPictures { map.shelters }

    // All of them, for who has to know when a sharper one comes.
    internal val sprites = listOf(vehicles.painted, shelters.painted)

    private val textures = ConcurrentHashMap<String, Bitmap>()
    private val looks = ConcurrentHashMap<PlotLook, List<Path>>()
    // The pictures of the building cards.
    private val roofs = object : LruCache<Pair<Plot, Int>, Bitmap>(6 * 1024 * 1024) {
        override fun sizeOf(key: Pair<Plot, Int>, value: Bitmap) = value.byteCount
    }

    // Every file has been read, so that nobody has to wait for one.
    @Volatile
    var ready = false
        private set

    // Read the files now, away from the main thread.
    fun warm() {
        plots
        val ground = map.ground
        for (layer in listOf(ground.grass, ground.field, ground.water, ground.asphalt).flatMap { it.layers }) {
            texture(layer.file)
            layer.far?.let(::texture)
        }
        vehicles.warm()
        shelters.warm()
        ready = true
    }

    // A square picture of the ground that repeats.
    fun texture(file: String): Bitmap = textures.getOrPut(file) {
        val bytes = read(file)
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size).also { it.setHasMipMap(true) }
    }

    // One path for each fill of a building.
    fun paths(look: PlotLook): List<Path> = looks.getOrPut(look) {
        look.fills.map { fill ->
            val path = Path()
            for (shape in fill.polygons) {
                if (shape.size == 3) {
                    path.addCircle(shape[0], shape[1], shape[2], Path.Direction.CW)
                    continue
                }
                path.moveTo(shape[0], shape[1])
                for (i in 2 until shape.size - 1 step 2) path.lineTo(shape[i], shape[i + 1])
                path.close()
            }
            path
        }
    }

    // The picture of a model for a card, with its entrance at the bottom
    // and one metre around the lot. Null for a model that has no art.
    fun roof(model: Int, pixelsPerMetre: Float): Bitmap? {
        val size = plots.getOrNull(model)?.plots?.first() ?: return null
        return roof(Plot(0, 0f, 0f, 0f, size.width, size.depth, model.toUInt()), pixelsPerMetre)
    }

    // The same for a building on the map, with the design it has there.
    fun roof(building: Plot, pixelsPerMetre: Float): Bitmap? {
        val plot = building.copy(x = 0f, y = 0f, facing = (Math.PI / 2).toFloat())
        if (plots.getOrNull(plot.model.toInt()) == null) return null
        val scale = minOf(ceil(pixelsPerMetre), FULL).toInt()
        val key = plot to scale
        roofs.get(key)?.let { return it }
        val image = createBitmap(((plot.width + 2) * scale).toInt(), ((plot.depth + 2) * scale).toInt())
        val canvas = Canvas(image)
        canvas.scale(scale.toFloat(), scale.toFloat())
        canvas.translate(plot.width / 2 + 1, plot.depth / 2 + 1)
        MapArtwork(this).building(canvas, plot, FULL_ART)
        roofs.put(key, image)
        return image
    }

    private companion object {
        // The most pixels for each metre of a card.
        const val FULL = 12f
    }
}

// Ask for this to get the art with every detail at any zoom, for the few
// buildings that a catalogue or a preview shows.
const val FULL_ART = Float.MAX_VALUE

// The building art of the town, for the map, its cards and the sheets.
val LocalLots = staticCompositionLocalOf<LotArt> { error("PlayView provides the building art") }
