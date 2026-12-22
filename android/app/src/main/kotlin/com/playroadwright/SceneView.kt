package com.playroadwright

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import androidx.core.graphics.withSave
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.Session
import com.playroadwright.game.VehicleLevels
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Magnifier
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.world
import com.playroadwright.game.towns.Camera
import com.playroadwright.junctions.JunctionMap
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.look
import uniffi.roadwright_native.Status

// What the open tool's partner draws: previews and pins. Under the
// finger, the magnifier. It sits on
// top of the traffic, which stands still while a tool is open, so tools
// always show above the cars. The map view makes it in code, so it needs
// none of the constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class SceneView(context: Context, private val session: Session, private val partners: Partners, private val lots: LotArt) : View(context) {
    private val density = resources.displayMetrics.density
    // The lens draws the map itself, at its own scale, and the tool draws
    // its buildings and arrows with it.
    private val art = MapArtwork(lots)
    private val signs = JunctionMap(lots)
    private val vehicles by lazy(LazyThreadSafetyMode.NONE) { VehicleLayer(lots.vehicles) }
    private val levels = VehicleLevels()

    // The magnifier shows which way the lanes of highways go.
    var lanes = false
    private var partner: ToolPartner? = null
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val lensClip = Path()
    private var shapes: MapShapes? = null
    private var camera = Camera(0.0, 0.0, 1.0)
    // The last status. Every reader shares its float arrays, so never
    // write to them.
    private var status: Status? = null
    private var lensSide: Magnifier.Side? = null
    // The middle of the view, in points.
    private var center = Point(0.0, 0.0)

    // Where the finger is, in points, while it draws or aims. Null hides the lens.
    var finger: Point? = null
        set(value) {
            if (value == null) lensSide = null
            field = value
            invalidate()
        }

    // The map layer on one level, which the lens draws over the roads of
    // that level, in metres at a zoom. Then what goes over all of them.
    var layer: ((Canvas, Int, Float) -> Unit)? = null
    var selected: ((Canvas, Float) -> Unit)? = null

    // The view clear of the system bars and the cutout. The lens also
    // keeps clear of the tool bar, by as much as the tool asks.
    var safeArea = Bounds(0.0, 0.0, 0.0, 0.0)

    // Read what the tool shows. The map view calls this where Compose
    // watches what it reads, so a change in the tool draws again.
    fun update(shapes: MapShapes?, camera: Camera, status: Status?) {
        this.shapes = shapes
        this.camera = camera
        this.status = status
        partner = session.tool?.let(partners::of)
        partner?.read()
        invalidate()
    }

    // The magnifier has a sprite in its right size.
    private val sharper: () -> Unit = { if (finger != null) postInvalidate() }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        lots.vehicles.painted.watchers += sharper
    }

    override fun onDetachedFromWindow() {
        lots.vehicles.painted.watchers -= sharper
        super.onDetachedFromWindow()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        center = Point(w / density / 2.0, h / density / 2.0)
    }

    override fun onDraw(canvas: Canvas) {
        val shapes = shapes ?: return
        val tool = partner ?: return
        canvas.scale(density, density)
        canvas.withSave {
            look(camera, center)
            tool.draw(this, shapes, art, camera.zoom.toFloat())
        }
        val finger = finger ?: return
        val room = tool.lensRoom ?: return
        val area = safeArea.copy(maxY = safeArea.maxY - room)
        val lens = Magnifier(finger, area, tool.lines(camera, center, finger), lensSide)
        lensSide = lens.side
        // The lens looks at the point under the finger, closer in.
        val anchor = camera.world(finger, center)
        val scale = camera.zoom * Magnifier.SCALE
        val zoom = scale.toFloat()
        val x = lens.center.x.toFloat()
        val y = lens.center.y.toFloat()
        val radius = (lens.frame.width / 2).toFloat()
        canvas.withSave {
            lensClip.rewind()
            lensClip.addCircle(x, y, radius, Path.Direction.CW)
            clipPath(lensClip)
            translate(x, y)
            scale(zoom, zoom)
            translate(-anchor.x.toFloat(), -anchor.y.toFloat())
            art.grass(this, zoom, zoom * density)
            art.ground(this, shapes, zoom, zoom * density)
            // The clock stands still while a tool is open.
            val decks = status?.let { levels.place(it.raised, it.positions.size / VehiclePose.STRIDE, 1f) }
            for (level in listOf(0) + shapes.levels) {
                if (level > 0) art.deck(this, shapes, level, zoom, zoom * density)
                if (lanes) art.directions(this, shapes, level, zoom * density)
                layer?.invoke(this, level, zoom)
                status?.let { vehicles.draw(this, it.positions, it.motion, scale, 1f, decks, level) }
            }
            art.landBoundary(this, shapes, zoom)
            selected?.invoke(this, zoom)
            signs.controls(shapes.paths.signs, this, zoom)
            status?.let { signs.controls(it.lamps, this, zoom) }
            tool.draw(this, shapes, art, zoom)
        }
        ring.color = Color.WHITE
        ring.strokeWidth = 6f
        canvas.drawCircle(x, y, radius, ring)
        ring.color = MapArtwork.OUTLINE
        ring.strokeWidth = 2f
        canvas.drawCircle(x, y, radius, ring)
        fill.color = MapArtwork.OUTLINE
        canvas.drawCircle(x, y, 2f, fill)
    }
}
