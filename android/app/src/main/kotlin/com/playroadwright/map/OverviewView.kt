package com.playroadwright.map

import android.annotation.SuppressLint
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.Process
import android.view.View
import androidx.core.graphics.createBitmap
import androidx.core.graphics.withSave
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.MapPaths
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MapImageRegion
import com.playroadwright.game.scenery.deckSquares
import com.playroadwright.game.towns.Camera
import java.lang.ref.WeakReference
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executors
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

// The map that stands still: land, water, roads and buildings. It has far
// more detail than a phone can draw in one frame, so it shows pictures
// painted off the main thread. One covers the whole town. Sharper ones
// cover the last few places the camera looked at. Only the grass and the
// edge of the land are drawn afresh. The map view makes it in
// code, so it needs none of the constructors that a layout file asks for.
// It keeps `kept` sharp pictures, which take 26 MB or more each.
@SuppressLint("ViewConstructor")
class OverviewView(context: Context, private val lots: LotArt, private val kept: Int = 2) : View(context), ComponentCallbacks2 {
    // Part of the map, clear where the grass shows. The raised roads are in
    // pictures of their own, as the traffic on the ground passes under them.
    // Those are small squares, only where there is such a road. A phone with
    // little memory for graphics can hold them beside the rest.
    private class Layer(val shapes: MapShapes, val region: MapImageRegion, val image: Bitmap, val decks: List<Deck>) {
        val bytes = image.allocationByteCount.toLong() + decks.sumOf { it.image.allocationByteCount.toLong() }

        fun recycle() {
            image.recycle()
            for (deck in decks) deck.image.recycle()
        }

        // It shows all that `other` does, and as sharply.
        fun replaces(other: Layer) =
            other.shapes === shapes && region.covers(other.region.world, other.region.width / other.region.world.width)
    }

    private class Deck(val level: Int, val world: Bounds, val image: Bitmap)

    // A picture that shows, with the squares of each level that are on screen.
    private class Sight(val layer: Layer, val decks: Map<Int, List<Deck>>)

    private val density = resources.displayMetrics.density
    private val art = MapArtwork(lots)
    private val image = Paint(Paint.FILTER_BITMAP_FLAG)
    private val frame = RectF()
    private var scope: CoroutineScope? = null
    private var source: MapShapes? = null
        set(value) {
            field = value
            sight = null
        }
    private var camera = Camera(0.0, 0.0, 1.0)
        set(value) {
            field = value
            sight = null
        }
    // The region of the whole town, and its picture. After an edit the
    // pictures from before it stay until there are new ones.
    private var town: MapImageRegion? = null
    private var base: Layer? = null
        set(value) {
            field = value
            sight = null
        }
    // The sharper pictures, the latest first. No other view has them, so
    // give back the memory of those that go, which are too big to leave to
    // the garbage collector. A frame on its way keeps what it draws.
    private var details = emptyList<Layer>()
        set(value) {
            for (layer in field) if (layer !in value) layer.recycle()
            field = value
            sight = null
        }
    // What the last frame showed. Traffic draws the raised roads in every
    // frame, while the camera and the pictures mostly stay the same.
    private var sight: List<Sight>? = null
    // The picture being painted, or about to be, and whether it has begun.
    private var pending: MapImageRegion? = null
    private var painting = false
    private var work: Job? = null
    // The camera of the last request, so that a still map asks only once
    // for room to pan.
    private var asked: Camera? = null
    // What the phone has memory for. The rest waits for `retry`.
    private enum class Memory { NONE, TOWN, ALL }

    private var memory = Memory.ALL
    private val retry = Runnable {
        // Out of sight, the sharp pictures would only cost memory. The map
        // asks again once it shows.
        if (windowVisibility == VISIBLE) plenty()
    }

    // Called when other pictures show, for the view that draws the decks.
    var changed: () -> Unit = {}

    // While the map rests, a layer of its own saves drawing this view again
    // for every frame of traffic above it. While the map moves, every frame
    // is different and the layer would only cost more.
    private val rest = Runnable { setLayerType(LAYER_TYPE_HARDWARE, null) }

    init {
        rest.run()
    }

    // Show this map from this camera. Call it on every change of either.
    fun update(shapes: MapShapes?, view: Camera) {
        if (source === shapes && camera == view) return
        if (camera != view) {
            setLayerType(LAYER_TYPE_NONE, null)
            removeCallbacks(rest)
            postDelayed(rest, SETTLED)
        }
        camera = view
        if (source !== shapes) {
            // Pictures of another town must not show, not even for a moment.
            if (shapes == null || source?.paths?.scenery?.country !== shapes.paths.scenery.country) {
                base = null
                details = emptyList()
            }
            source = shapes
            town = shapes?.paths?.overview
            // Towns & districts opens with the picture that the play screen has.
            shared.get()?.takeIf { it.shapes === shapes && it.region == town }?.let { base = it }
            asked = null
            cancelRequest()
        }
        choose()
        invalidate()
    }

    // True once this view shows `paths` and has no picture left to paint.
    // The screenshot tests wait for it.
    internal fun settled(paths: MapPaths?): Boolean = pending == null && showsTown(paths)

    // It has the picture of this whole town.
    internal fun showsTown(paths: MapPaths?): Boolean =
        paths != null && source?.paths === paths && base?.shapes === source

    // It paints a picture now.
    internal val busy: Boolean get() = painting

    // Where it paints. A check may set how long a picture takes.
    internal var workers: CoroutineDispatcher = threads

    // What this view shows now, for the map benchmark. Reading it changes
    // nothing.
    internal fun showing() = OverviewShowing(
        sight().firstOrNull()?.layer?.shapes?.paths, camera, source != null && sharp(visible(), source))

    // The bytes of the picture of the whole town and of the sharper ones,
    // for the map benchmark's memory samples. Reading them changes nothing.
    internal fun pictureBytes(): Pair<Long, Long> = (base?.bytes ?: 0) to details.sumOf { it.bytes }

    private fun cancelRequest() {
        work?.cancel()
        work = null
        pending = null
        painting = false
    }

    // The part of the map on screen.
    private fun visible(): Bounds {
        val wide = width / density / camera.zoom
        val high = height / density / camera.zoom
        return Bounds.of(camera.x - wide / 2, camera.y - high / 2, wide, high)
    }

    // A picture of `shapes` shows this part of the town as sharply as the
    // screen can.
    private fun sharp(visible: Bounds, shapes: MapShapes?): Boolean {
        val inside = visible.intersection(town?.world ?: return false) ?: return true
        val scale = camera.zoom * density
        return (details + listOfNotNull(base)).any { it.shapes === shapes && it.region.covers(inside, scale) }
    }

    // Ask for the picture the map needs most, if any: first what is on
    // screen, then the whole town. `waited` is true at the end of a wait.
    private fun choose(waited: Boolean = false) {
        val scope = scope ?: return
        val shapes = source ?: return
        val town = town ?: return
        if (width == 0 || height == 0 || painting || memory == Memory.NONE) return
        val visible = visible()
        val scale = camera.zoom * density
        val here = visible.intersection(town.world)
        val next = when {
            memory == Memory.TOWN -> town
            here != null && !sharp(visible, shapes) -> when {
                town.covers(here, scale) -> town
                // After an edit the player waits for this. Paint no more than
                // shows now, and the room around it at the end. Do that once:
                // a map that moves would ask for it again and again.
                base != null && base?.shapes !== shapes ->
                    MapImageRegion.exact(here, scale)?.takeIf { details.none { it.shapes === shapes } } ?: town
                else -> MapImageRegion.detail(town.world, visible, scale) ?: town
            }
            base?.shapes !== shapes -> town
            // Paint the next stretch of a pan before the map runs out.
            (waited || asked != camera) && MapImageRegion.ahead(town.world, visible, scale)?.let { sharp(it, shapes) } == false ->
                MapImageRegion.detail(town.world, visible, scale)
            else -> null
        }
        if (next == null || next === town && base?.shapes === shapes) return cancelRequest()
        if (pending == next && !waited) return
        // During a pinch, reuse the best picture there is. Paint once it
        // settles instead of for every touch. A pan waits too, unless the
        // picture of the whole town is far too coarse to show meanwhile.
        // It waits only once, or a map that follows a car would never turn
        // sharp.
        val pinched = asked?.zoom != camera.zoom
        val shown = base?.takeIf { it.shapes === shapes }
        val waits = !waited && shown != null && (pinched || shown.region.scale * COARSEST > scale)
        if (waits && !pinched && pending != null) return
        cancelRequest()
        pending = next
        asked = camera
        if (waits) {
            work = scope.launch {
                delay(65.milliseconds)
                work = null
                choose(waited = true)
            }
            return
        }
        work = scope.launch {
            // Paint this one to its end, even when the camera moves on.
            painting = true
            val layer = try {
                paint(next, shapes, camera.zoom.toFloat().takeIf { next !== town } ?: (next.scale / density))
            } catch (_: OutOfMemoryError) {
                null
            }
            if (source !== shapes) return@launch
            painting = false
            pending = null
            work = null
            if (layer == null) return@launch runShort(if (next === town) Memory.NONE else Memory.TOWN)
            painted++
            if (next === town) {
                // The room to pan comes now, also when the camera rests.
                if (base?.shapes !== shapes) asked = null
                base = layer
                shared = WeakReference(layer)
                details = details.filter { it.shapes === shapes }
            } else {
                // A picture inside this one is of no more use.
                details = (listOf(layer) + details.filterNot { layer.replaces(it) }).take(kept)
                if (base?.shapes !== shapes) asked = null
            }
            choose()
            changed()
            invalidate()
        }
    }

    // How many pictures it has painted, for the checks.
    internal var painted = 0
        private set

    // Let go of the sharp pictures to make room, and keep the one of the
    // whole town. Paint only what there is memory for, and try the rest again
    // later.
    private fun runShort(left: Memory) {
        details = emptyList()
        memory = left
        removeCallbacks(retry)
        postDelayed(retry, RETRY)
        choose()
        changed()
        invalidate()
    }

    private fun plenty() {
        removeCallbacks(retry)
        memory = Memory.ALL
        choose()
    }

    private val MapImageRegion.scale: Float get() = (width / world.width).toFloat()

    // The lock opens on another thread. A view that closes while it paints
    // must not keep the next one waiting for the main thread.
    private suspend fun paint(region: MapImageRegion, shapes: MapShapes, zoom: Float): Layer = withContext(workers) {
        one.withLock {
            // Another view may have painted the whole town just now.
            shared.get()?.takeIf { it.shapes === shapes && it.region == region }?.let { return@withLock it }
            val scale = region.scale
            val image = createBitmap(maxOf(1, region.width), maxOf(1, region.height))
            // First fill the paths, each painter the next that is left.
            val coats = ConcurrentLinkedQueue(shapes.coats(scale))
            together { _, _, _ -> while (true) (coats.poll() ?: break).paths.lay() }
            // Each painter has a band of the ground.
            together { painter, i, all ->
                paint(image, region.world, image.height * i / all, image.height * (i + 1) / all) { painter.ground(this, shapes, zoom, scale) }
            }
            // Their lines stay inside the roads.
            val squares = shapes.decks.flatMap { deck -> deckSquares(deck.from, region, SQUARE).map { deck.level to it } }
            val decks = together { painter, i, all ->
                squares.filterIndexed { place, _ -> place % all == i }.map { (level, square) ->
                    val picture = createBitmap(square.width, square.height)
                    paint(picture, square.world, 0, square.height) { painter.deck(this, shapes, level, zoom, scale) }
                    Deck(level, square.world, picture)
                }
            }.flatten()
            // Send them to the graphics card now, not during the first frame.
            image.prepareToDraw()
            for (deck in decks) deck.image.prepareToDraw()
            Layer(shapes, region, image, decks)
        }
    }

    // Let every painter do its share at the same time.
    private suspend fun <T> together(share: (painter: MapArtwork, i: Int, all: Int) -> T): List<T> = coroutineScope {
        painters.mapIndexed { i, painter -> async(workers) { share(painter, i, painters.size) } }.awaitAll()
    }

    // Draw on the rows of a picture of `world` from `top` to `bottom`.
    private inline fun paint(picture: Bitmap, world: Bounds, top: Int, bottom: Int, draw: Canvas.() -> Unit) {
        val canvas = Canvas(picture)
        canvas.clipRect(0, top, picture.width, bottom)
        canvas.scale((picture.width / world.width).toFloat(), (picture.height / world.height).toFloat())
        canvas.translate(-world.minX.toFloat(), -world.minY.toFloat())
        canvas.draw()
    }

    private val painters = List(PAINTERS) { MapArtwork(lots) }

    // The pictures to show, the best first, up to one that fills the screen.
    private fun layers(): List<Layer> {
        val base = base
        val whole = base?.region?.world ?: town?.world ?: return emptyList()
        val visible = visible().intersection(whole) ?: return listOfNotNull(base)
        val scale = camera.zoom * density
        // A picture of the map as it is now goes before one from before an
        // edit, and a picture that is sharp before one that is not.
        val order = compareBy<Layer> { it.shapes !== source }.thenBy(MapImageRegion.sharpest(visible, scale)) { it.region }
        val best = details.filter { it.region.world.intersects(visible) }.sortedWith(order) + listOfNotNull(base)
        val full = best.indexOfFirst { it.region.world.contains(visible) }
        return if (full < 0) best else best.take(full + 1)
    }

    private fun sight(): List<Sight> = sight ?: run {
        val visible = visible()
        layers().map { layer ->
            Sight(layer, layer.decks.filter { it.world.intersects(visible) }.groupBy { it.level })
        }.also { sight = it }
    }

    // Draw one level of the raised roads. The canvas counts in metres.
    fun drawDeck(canvas: Canvas, level: Int) {
        val sight = sight()
        if (sight.none { level in it.decks }) return
        canvas.withSave {
            for (part in sight) {
                part.decks[level]?.forEach { drawPicture(this, it.image, it.world) }
                clipOut(this, part.layer.region.world)
            }
        }
    }

    private fun drawPicture(canvas: Canvas, picture: Bitmap, world: Bounds) {
        frame.set(world.minX.toFloat(), world.minY.toFloat(), world.maxX.toFloat(), world.maxY.toFloat())
        canvas.drawBitmap(picture, null, frame, image)
    }

    // What lies under a picture must not show through its clear parts. It
    // may show for one pixel at the edge, or grass would show between the two.
    private fun clipOut(canvas: Canvas, world: Bounds) {
        val pixel = 1 / (camera.zoom * density)
        val under = world.inset(pixel, pixel)
        canvas.clipOutRect(under.minX.toFloat(), under.minY.toFloat(), under.maxX.toFloat(), under.maxY.toFloat())
    }

    override fun onDraw(canvas: Canvas) {
        if (!lots.ready) return
        val zoom = camera.zoom.toFloat()
        canvas.scale(density, density)
        canvas.look(camera, width / density, height / density)
        art.grass(canvas, zoom, zoom * density)
        val shapes = source ?: return
        canvas.withSave {
            for (part in sight()) {
                drawPicture(this, part.layer.image, part.layer.region.world)
                clipOut(this, part.layer.region.world)
            }
        }
        art.landBoundary(canvas, shapes, zoom)
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(width, height, oldWidth, oldHeight)
        sight = null
        choose()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        context.registerComponentCallbacks(this)
        choose()
    }

    override fun onDetachedFromWindow() {
        context.unregisterComponentCallbacks(this)
        scope?.cancel()
        scope = null
        removeCallbacks(retry)
        memory = Memory.ALL
        cancelRequest()
        details = emptyList()
        super.onDetachedFromWindow()
    }

    // The sharp pictures went while the app was out of sight. Ask again.
    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        if (visibility == VISIBLE) plenty()
    }

    // Android is short of memory, or the app left the screen. A picture of
    // the whole town that is on its way still comes: without it an edit would
    // not show.
    override fun onTrimMemory(level: Int) {
        if (pending !== town) cancelRequest()
        runShort(Memory.TOWN)
    }

    @Deprecated("Android calls onTrimMemory in its place")
    override fun onLowMemory() = onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_COMPLETE)

    override fun onConfigurationChanged(newConfig: Configuration) {}

    private companion object {
        // The last picture of a whole town. The views that show that town
        // share it. It goes when none of them needs it.
        @Volatile
        var shared = WeakReference<Layer>(null)
        // One picture is painted at a time, in the order they were asked for.
        val one = Mutex()
        val PAINTERS = Runtime.getRuntime().availableProcessors().coerceIn(1, 3)
        // They give way to the threads that draw the frames.
        val threads = Executors.newFixedThreadPool(PAINTERS) { work ->
            Thread {
                Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT + 5 * Process.THREAD_PRIORITY_LESS_FAVORABLE)
                work.run()
            }.apply { isDaemon = true }
        }.asCoroutineDispatcher()
        // The side of a picture of the raised roads, in pixels.
        const val SQUARE = 128
        // How long the camera is still, in milliseconds, before the map rests.
        const val SETTLED = 100L
        // How long to wait for memory, in milliseconds.
        const val RETRY = 2000L
        // How many times sharper than its picture the screen may be while
        // the map moves.
        const val COARSEST = 2
    }
}

// What the map view shows, as `OverviewView.showing` reads it: the map of
// the picture on screen, its camera, and whether that picture is as sharp
// as the screen.
internal class OverviewShowing(val paths: MapPaths?, val camera: Camera, val sharp: Boolean)
