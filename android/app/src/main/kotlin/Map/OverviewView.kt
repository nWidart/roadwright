package com.playroadwright

import android.annotation.SuppressLint
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.View
import androidx.core.graphics.createBitmap
import com.playroadwright.game.Bounds
import com.playroadwright.game.Camera
import com.playroadwright.game.MapImageRegion
import com.playroadwright.game.MapPaths
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// The map that stands still: land, water, roads and buildings. Zoomed
// out, it shows a picture made in advance. One picture covers the whole
// town. Two sharper ones cover recent camera positions without making a
// town-sized bitmap at each zoom. Zoomed in, it draws the map fresh, with
// its lane markings. The map view makes it in code, so it needs none of
// the constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class OverviewView(context: Context, lots: LotArt) : View(context), ComponentCallbacks2 {
    private class Layer(val region: MapImageRegion, val image: Bitmap)

    private val density = resources.displayMetrics.density
    private val art = MapArtwork(lots)
    // Only the worker draws with this one.
    private val painter = MapArtwork(lots)
    private val signs = JunctionMap()
    private val image = Paint(Paint.FILTER_BITMAP_FLAG)
    private val frame = RectF()
    private var scope: CoroutineScope? = null
    private var source: MapShapes? = null
    private var camera = Camera(0.0, 0.0, 1.0)
    private var base: Layer? = null
    private var baseWork: Job? = null
    private var details = emptyList<Layer>()
    private var pending: MapImageRegion? = null
    private var work: Job? = null
    // The picture on screen. Null while the map is drawn fresh.
    private var shown: Layer? = null

    init {
        // Without a layer of its own, this view would draw the whole map
        // again for every frame of traffic above it.
        setLayerType(LAYER_TYPE_HARDWARE, null)
    }

    // Show this map from this camera. Call it on every change of either.
    fun update(shapes: MapShapes?, view: Camera) {
        if (source === shapes && camera == view) return
        camera = view
        if (source !== shapes) {
            source = shapes
            base = null
            discardDetails()
            prepare()
        }
        choose()
        invalidate()
    }

    // True once this view shows `paths` and has no picture left to paint.
    // The screenshot tests wait for it.
    internal fun settled(paths: MapPaths?): Boolean =
        paths != null && source?.paths === paths && base != null && pending == null

    // What this view shows now, for the map benchmark. Reading it changes
    // nothing.
    internal fun showing() = OverviewShowing(
        source?.paths, camera, width / density.toDouble(), height / density.toDouble(), density.toDouble(),
        base?.region, shown?.region, pending != null,
        base?.image?.allocationByteCount?.toLong() ?: 0, details.sumOf { it.image.allocationByteCount.toLong() })

    // Paint the whole town, off the main thread.
    private fun prepare() {
        baseWork?.cancel()
        val shapes = source ?: return
        baseWork = scope?.launch {
            val layer = withContext(queue) {
                val region = shapes.paths.overview
                Layer(region, render(region, shapes))
            }
            if (source === shapes) {
                base = layer
                choose()
            }
        }
    }

    private fun discardDetails() {
        cancelRequest()
        details = emptyList()
    }

    private fun cancelRequest() {
        work?.cancel()
        work = null
        pending = null
    }

    private fun request(region: MapImageRegion, shapes: MapShapes) {
        cancelRequest()
        pending = region
        work = scope?.launch {
            // During a pinch, reuse the best available layer. Refine the view
            // once it settles instead of queuing a render for every touch.
            delay(65.milliseconds)
            val layer = withContext(queue) { Layer(region, render(region, shapes)) }
            if (source !== shapes || pending != region) return@launch
            pending = null
            work = null
            details = (listOf(layer) + details).take(2)
            choose()
        }
    }

    private fun render(region: MapImageRegion, shapes: MapShapes): Bitmap {
        val world = region.world
        val picture = createBitmap(maxOf(1, region.width), maxOf(1, region.height))
        picture.setHasAlpha(false)
        val canvas = Canvas(picture)
        canvas.drawColor(MapArtwork.GRASS)
        val scale = (region.width / world.width).toFloat()
        canvas.scale(scale, (region.height / world.height).toFloat())
        canvas.translate(-world.minX.toFloat(), -world.minY.toFloat())
        painter.draw(canvas, shapes, 0f, scale)
        // Send it to the graphics card now, not during the first frame.
        picture.prepareToDraw()
        return picture
    }

    // Pick the picture for this camera, and ask for a sharper one if the
    // best is too coarse.
    private fun choose() {
        val shapes = source
        val base = base
        val zoom = camera.zoom
        if (shapes == null || base == null || width == 0 || height == 0 || zoom >= MapArtwork.MARKING_ZOOM) {
            cancelRequest()
            show(null)
            return
        }
        val world = base.region.world
        val scale = zoom * density
        val wide = width / density / zoom
        val high = height / density / zoom
        val visible = Bounds.of(camera.x - wide / 2, camera.y - high / 2, wide, high).intersection(world)
        if (visible == null || base.region.covers(visible, scale)) {
            cancelRequest()
            show(base)
            return
        }
        val sharp = details.firstOrNull { it.region.covers(visible, scale) }
        if (sharp != null) {
            cancelRequest()
            show(sharp)
            return
        }
        if (pending?.covers(visible, scale) != true) {
            val crop = MapImageRegion.detail(world, visible, scale)
            if (crop == null) {
                cancelRequest()
                show(null)
                return
            }
            request(crop, shapes)
        }
        show(details.firstOrNull { it.region.world.contains(visible) } ?: base)
    }

    private fun show(layer: Layer?) {
        if (shown === layer) return
        // A picture is cheap to draw again. Fresh drawing is not.
        if ((shown == null) != (layer == null)) {
            setLayerType(if (layer == null) LAYER_TYPE_HARDWARE else LAYER_TYPE_NONE, null)
        }
        shown = layer
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val shapes = source ?: return
        val zoom = camera.zoom.toFloat()
        val midX = width / density / 2
        val midY = height / density / 2
        canvas.scale(density, density)
        val layer = shown
        if (layer != null) {
            // Beyond the picture there is only grass, shaded if the town
            // has locked land.
            if (shapes.paths.locked) canvas.drawColor(MapArtwork.LOCKED)
            val world = layer.region.world
            frame.set(
                midX + ((world.minX - camera.x) * zoom).toFloat(), midY + ((world.minY - camera.y) * zoom).toFloat(),
                midX + ((world.maxX - camera.x) * zoom).toFloat(), midY + ((world.maxY - camera.y) * zoom).toFloat())
            canvas.drawBitmap(layer.image, null, frame, image)
        }
        canvas.look(camera, width / density, height / density)
        if (layer == null) art.draw(canvas, shapes, zoom, zoom * density)
        art.landBoundary(canvas, shapes, zoom)
        signs.controls(shapes.paths.signs, canvas, zoom)
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(width, height, oldWidth, oldHeight)
        choose()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        context.registerComponentCallbacks(this)
        if (base == null) prepare()
    }

    override fun onDetachedFromWindow() {
        context.unregisterComponentCallbacks(this)
        scope?.cancel()
        scope = null
        baseWork = null
        cancelRequest()
        super.onDetachedFromWindow()
    }

    // The sharp pictures went while the app was out of sight. Ask again.
    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        if (visibility == VISIBLE) choose()
    }

    // Android is short of memory, or the app left the screen. Let go of the
    // sharp pictures and keep the one of the whole town.
    override fun onTrimMemory(level: Int) {
        discardDetails()
        if (shown != null) show(base)
    }

    @Deprecated("Android calls onTrimMemory in its place")
    override fun onLowMemory() = onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_COMPLETE)

    override fun onConfigurationChanged(newConfig: Configuration) {}

    private companion object {
        // One picture is painted at a time, in the order they were asked for.
        val queue = Dispatchers.Default.limitedParallelism(1)
    }
}

// What the map view shows, as `OverviewView.showing` reads it. `paths` is
// the map it draws, `camera` and the size in points what it shows of it.
// `town` is the picture of the whole town, `picture` the one on screen,
// null while it draws fresh. `pending` is a sharper picture on its way.
// The bytes are those of the whole-town picture and the sharper ones.
internal class OverviewShowing(
    val paths: MapPaths?,
    val camera: Camera,
    val width: Double,
    val height: Double,
    val density: Double,
    val town: MapImageRegion?,
    val picture: MapImageRegion?,
    val pending: Boolean,
    val townBytes: Long,
    val detailBytes: Long,
)
