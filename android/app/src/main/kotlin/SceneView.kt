package com.playroadwright

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import com.playroadwright.game.Bounds
import com.playroadwright.game.Camera
import com.playroadwright.game.Magnifier
import com.playroadwright.game.Point
import com.playroadwright.game.Session
import com.playroadwright.game.world
import uniffi.roadwright_native.Status

// What the open tool draws: previews, pins and the magnifier. It sits on
// top of the traffic, which stands still while a tool is open, so tools
// always show above the cars. The map view makes it in code, so it needs
// none of the constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class SceneView(context: Context, private val session: Session, lots: LotArt) : View(context) {
    private val density = resources.displayMetrics.density
    // The lens draws the map itself, at its own scale.
    private val art = MapArtwork(lots)
    private val signs = JunctionMap()
    private val vehicles = VehicleLayer()
    private val street = StreetScene()
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val lensClip = Path()
    private var shapes: MapShapes? = null
    private var camera = Camera(0.0, 0.0, 1.0)
    private var status: Status? = null
    private var positions = FloatArray(0)
    private var motion = FloatArray(0)
    private var lights = FloatArray(0)
    private var lensSide: Magnifier.Side? = null

    // Where the finger is, in points, while it draws or aims. Null hides the lens.
    var finger: Point? = null
        set(value) {
            if (value == null) lensSide = null
            field = value
            invalidate()
        }

    // The part of the view the lens may use: clear of the bars, the cutout
    // and the tool bar.
    var lensArea = Bounds(0.0, 0.0, 0.0, 0.0)

    // Read what the tool shows. The map view calls this where Compose
    // watches what it reads, so a change in the tool draws again.
    fun update(shapes: MapShapes?, camera: Camera, status: Status?) {
        this.shapes = shapes
        this.camera = camera
        if (this.status !== status) {
            this.status = status
            positions = status?.positions?.toFloatArray() ?: FloatArray(0)
            motion = status?.motion?.toFloatArray() ?: FloatArray(0)
            lights = status?.lamps?.toFloatArray() ?: FloatArray(0)
        }
        street.read(session)
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val shapes = shapes ?: return
        if (!session.drawing) return
        canvas.scale(density, density)
        val center = Point(width / density / 2.0, height / density / 2.0)
        canvas.save()
        canvas.look(camera, center)
        street.draw(canvas, shapes, camera.zoom.toFloat())
        canvas.restore()
        val finger = finger ?: return
        val lens = Magnifier(finger, lensArea, street.lines(camera, center, finger), lensSide)
        lensSide = lens.side
        val anchor = camera.world(finger, center)
        val zoomed = Camera(anchor.x, anchor.y, camera.zoom * Magnifier.SCALE)
        val zoom = zoomed.zoom.toFloat()
        val middle = lens.center
        val radius = (lens.frame.width / 2).toFloat()
        canvas.save()
        lensClip.rewind()
        lensClip.addCircle(middle.x.toFloat(), middle.y.toFloat(), radius, Path.Direction.CW)
        canvas.clipPath(lensClip)
        canvas.drawColor(MapArtwork.GRASS)
        canvas.look(zoomed, middle)
        art.draw(canvas, shapes, zoom, zoom * density)
        art.landBoundary(canvas, shapes, zoom)
        signs.controls(shapes.paths.signs, canvas, zoom)
        // The clock stands still while a tool is open.
        signs.controls(lights, canvas, zoom)
        vehicles.draw(canvas, positions, motion, zoomed.zoom, 1f)
        street.draw(canvas, shapes, zoom)
        canvas.restore()
        val x = middle.x.toFloat()
        val y = middle.y.toFloat()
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
