package com.playroadwright.map

import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import androidx.core.graphics.withMatrix
import androidx.core.graphics.withTranslation
import com.playroadwright.buildings.FULL_ART
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.RoadArrow
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.scenery.GroundArt
import com.playroadwright.game.scenery.PlottedArt
import com.playroadwright.game.scenery.art
import kotlin.math.cos
import kotlin.math.sin
import uniffi.roadwright_native.Plot
import uniffi.roadwright_native.Texture

// Paints the map as the web game does, from the shared art and what Rust
// says of the scenery. docs/native-handoff.md gives the order. The same
// painter runs on the map view and off the main thread for the pictures.
// Its paints are not safe to share, so each thread keeps a painter of its
// own. The canvas counts in metres. `zoom` is points for a metre and
// decides how much of a texture shows. `pixelsPerMetre` decides what is
// big enough to paint.
class MapArtwork(private val lots: LotArt) {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    // The edge of a picked or placed building, with square corners.
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val clip = Rect()
    private val lot = RectF()
    private val shade = Path()
    private val joined = Path()
    private val matrix = Matrix()
    private val textures = HashMap<String, BitmapShader>()
    private val crowns by lazy(LazyThreadSafetyMode.NONE) { lots.map.trees.map { tree -> tree.coats.map { it.shapes.path() } } }
    private var edgeZoom = 0f
    private var edgeDash: DashPathEffect? = null

    // All of the map that stands still, with the raised roads on top.
    fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float, pixelsPerMetre: Float) {
        grass(canvas, zoom, pixelsPerMetre)
        ground(canvas, shapes, zoom, pixelsPerMetre)
        for (level in shapes.levels) deck(canvas, shapes, level, zoom, pixelsPerMetre)
    }

    // The grass under everything.
    fun grass(canvas: Canvas, zoom: Float, pixelsPerMetre: Float) {
        canvas.drawColor(lots.grass)
        val grass = lots.map.ground.grass
        layers(grass, zoom, pixelsPerMetre, 0f, 1f) { canvas.drawPaint(it) }
    }

    // Everything on the ground, from the fields to the trees. It leaves
    // the grass showing where there is nothing else.
    fun ground(canvas: Canvas, shapes: MapShapes, zoom: Float, pixelsPerMetre: Float) {
        val visible = visible(canvas) ?: return
        lay(canvas, shapes.country, visible, zoom, pixelsPerMetre)
        lay(canvas, shapes.roadside, visible, zoom, pixelsPerMetre)
        shapes.paths.lots.forEachIndexed { i, place ->
            val plot = place.plot
            val art = shapes.buildings[i] ?: return@forEachIndexed
            val reach = art.reach
            if (plot.x + reach < visible.minX || plot.x - reach > visible.maxX) return@forEachIndexed
            if (plot.y + reach < visible.minY || plot.y - reach > visible.maxY) return@forEachIndexed
            building(canvas, plot, art, pixelsPerMetre)
        }
        val haze = lots.map.roads.farKerb.alpha(zoom)
        if (haze > 0) {
            // One layer for all of them, or crossings would be darker.
            layer(canvas, visible, haze) { lay(canvas, shapes.farKerbs, visible, zoom, pixelsPerMetre) }
        }
        lay(canvas, shapes.kerbs, visible, zoom, pixelsPerMetre)
        lay(canvas, shapes.surfaces, visible, zoom, pixelsPerMetre)
        asphalt(canvas, shapes.surfaces, visible, zoom, pixelsPerMetre)
        lay(canvas, shapes.markings, visible, zoom, pixelsPerMetre)
        lay(canvas, shapes.arrows[0], visible, zoom, pixelsPerMetre)
        trees(canvas, shapes.trees, visible, pixelsPerMetre)
    }

    // One level of raised roads, with its shadow on what is below.
    fun deck(canvas: Canvas, shapes: MapShapes, level: Int, zoom: Float, pixelsPerMetre: Float) {
        val deck = shapes.decks.firstOrNull { it.level == level } ?: return
        val visible = visible(canvas) ?: return
        if (!deck.bounds.intersects(visible)) return
        layer(canvas, visible, deck.shadowAlpha) { lay(canvas, deck.shadow, visible, zoom, pixelsPerMetre) }
        lay(canvas, deck.coats, visible, zoom, pixelsPerMetre)
        lay(canvas, deck.markings, visible, zoom, pixelsPerMetre)
        lay(canvas, shapes.arrows[level], visible, zoom, pixelsPerMetre)
    }

    // Which way every lane of the highways goes, on one level. Only for
    // the tools that change roads.
    fun directions(canvas: Canvas, shapes: MapShapes, level: Int, pixelsPerMetre: Float) {
        val visible = visible(canvas) ?: return
        lay(canvas, shapes.directions[level], visible, 0f, pixelsPerMetre)
    }

    // Stretches of finished road that are not on the map yet: their edges
    // first, so that they run into each other, then their surfaces with
    // the asphalt that shows up close. `colour` is as `surface` gives it,
    // and `blend` the paint of a road that changes colour on its way.
    class Stretch(val path: Path, val width: Float, val colour: Int, val blend: Shader? = null)

    fun roads(canvas: Canvas, stretches: List<Stretch>, zoom: Float, pixelsPerMetre: Float) {
        val roads = lots.map.roads
        line.strokeCap = Paint.Cap.BUTT
        for (it in stretches) stroke(canvas, it.path, OUTLINE, it.width + 2 * roads.kerb)
        for (it in stretches) {
            line.shader = it.blend
            stroke(canvas, it.path, it.colour, it.width)
            line.shader = null
        }
        layers(lots.map.ground.asphalt, zoom, pixelsPerMetre, 0f, 1f) { paint ->
            outlined(paint, 0f)
            once(canvas, visible(canvas) ?: return@layers, paint) {
                for (it in stretches) {
                    paint.strokeWidth = it.width
                    canvas.drawPath(it.path, paint)
                }
            }
            paint.style = Paint.Style.FILL
        }
        line.strokeCap = Paint.Cap.ROUND
    }

    // The colour of a road by its speed limit in metres a second and its
    // level.
    fun surface(speed: Float, level: Int = 0): Int = paint(lots.map.roads.surface(speed).at(level))

    private fun visible(canvas: Canvas): Bounds? =
        if (canvas.getClipBounds(clip)) Bounds(clip.left - 1.0, clip.top - 1.0, clip.right + 1.0, clip.bottom + 1.0) else null

    private inline fun layer(canvas: Canvas, visible: Bounds, alpha: Float, draw: () -> Unit) {
        val count = canvas.saveLayerAlpha(
            visible.minX.toFloat(), visible.minY.toFloat(), visible.maxX.toFloat(), visible.maxY.toFloat(), (alpha * 255).toInt())
        draw()
        canvas.restoreToCount(count)
    }

    private fun lay(canvas: Canvas, coats: List<MapCoat>, visible: Bounds, zoom: Float, pixelsPerMetre: Float) {
        for (coat in coats) {
            if (coat.from > pixelsPerMetre) continue
            val triangles = coat.triangles
            if (triangles != null) {
                triangles(canvas, triangles, visible)
                continue
            }
            // The corner of a line with sharp joins reaches further out.
            val reach = coat.width
            if (coat.colour != null) {
                styled(fill, coat)
                fill.color = paint(coat.colour, coat.alpha)
                fill.shader = coat.blend
                coat.paths.draw(canvas, visible, reach, fill, joined)
                fill.shader = null
            }
            val ground = when (coat.texture) {
                Texture.FIELD -> lots.map.ground.field
                Texture.WATER -> lots.map.ground.water
                null -> null
            }
            if (ground != null) {
                layers(ground, zoom, pixelsPerMetre, coat.angle, coat.alpha) {
                    styled(it, coat)
                    coat.paths.draw(canvas, visible, reach, it, joined)
                }
            }
        }
        fill.style = Paint.Style.FILL
        fill.pathEffect = null
    }

    private fun styled(paint: Paint, coat: MapCoat) {
        paint.style = if (coat.width > 0) Paint.Style.STROKE else Paint.Style.FILL
        paint.strokeWidth = coat.width
        paint.strokeCap = coat.cap
        paint.strokeJoin = coat.join
        paint.pathEffect = coat.dash
    }

    private fun outlined(paint: Paint, width: Float) {
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = width
        paint.strokeCap = Paint.Cap.BUTT
        paint.strokeJoin = Paint.Join.ROUND
    }

    // Worn asphalt inside the roads. It has no colour of its own. Where
    // two roads overlap it must not show twice.
    private fun asphalt(canvas: Canvas, surfaces: List<MapCoat>, visible: Bounds, zoom: Float, pixelsPerMetre: Float) =
        layers(lots.map.ground.asphalt, zoom, pixelsPerMetre, 0f, 1f) { paint ->
            once(canvas, visible, paint) {
                for (coat in surfaces) {
                    styled(paint, coat)
                    coat.paths.draw(canvas, visible, coat.width, paint, joined)
                }
            }
        }

    private inline fun once(canvas: Canvas, visible: Bounds, paint: Paint, draw: () -> Unit) = layer(canvas, visible, 1f) {
        paint.xfermode = REPLACE
        draw()
        paint.xfermode = null
    }

    // Draw with each picture of a ground that shows at this zoom, turned by
    // `angle` about the middle of the map.
    private inline fun layers(
        ground: GroundArt, zoom: Float, pixelsPerMetre: Float, angle: Float, alpha: Float, draw: (Paint) -> Unit,
    ) {
        for (picture in ground.layers) {
            val shows = picture.alpha(zoom) * alpha
            if (shows < 0.01f) continue
            val far = picture.far
            val file = if (far != null && pixelsPerMetre <= 1) far else picture.file
            val image = lots.texture(file)
            val shader = textures.getOrPut(file) { BitmapShader(image, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT) }
            matrix.setScale(picture.metres / image.width, picture.metres / image.height)
            matrix.postRotate(Math.toDegrees(angle.toDouble()).toFloat())
            shader.setLocalMatrix(matrix)
            texture.shader = shader
            texture.alpha = (shows * 255).toInt()
            draw(texture)
        }
        texture.pathEffect = null
        texture.style = Paint.Style.FILL
    }

    private val texture = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

    // The faces of a mountain. Each gets a hairline of its own colour, or
    // the ground would show between two of them.
    private fun triangles(canvas: Canvas, values: FloatArray, visible: Bounds) {
        fill.style = Paint.Style.FILL_AND_STROKE
        fill.strokeWidth = 0f
        fill.pathEffect = null
        for (i in 0..values.size - 7 step 7) {
            val x = values[i + 1]
            val y = values[i + 2]
            // No face is this wide.
            if (x < visible.minX - 60 || x > visible.maxX + 60 || y < visible.minY - 60 || y > visible.maxY + 60) continue
            joined.rewind()
            joined.moveTo(x, y)
            joined.lineTo(values[i + 3], values[i + 4])
            joined.lineTo(values[i + 5], values[i + 6])
            joined.close()
            fill.color = paint(values[i].toInt())
            canvas.drawPath(joined, fill)
        }
        fill.style = Paint.Style.FILL
    }

    // One coat over every tree before the next, so that crowns that touch
    // run together and shadows that overlap are no darker.
    private fun trees(canvas: Canvas, trees: FloatArray, visible: Bounds, pixelsPerMetre: Float) {
        val kinds = lots.map.trees
        for (i in 0 until kinds.maxOf { it.coats.size }) {
            for ((kind, tree) in kinds.withIndex()) {
                val coat = tree.coats.getOrNull(i) ?: continue
                joined.rewind()
                for (at in 0..trees.size - 5 step 5) {
                    if (trees[at + 3].toInt() != kind) continue
                    val x = trees[at]
                    val y = trees[at + 1]
                    val r = trees[at + 2]
                    if (x + 2 * r < visible.minX || x - 2 * r > visible.maxX) continue
                    if (y + 2 * r < visible.minY || y - 2 * r > visible.maxY) continue
                    // The glints on a small tree are not worth their time.
                    if (coat.alpha < 1 && i > 0 && r * pixelsPerMetre < 6) continue
                    matrix.setScale(r, r)
                    if (coat.shapes[0].poly != null) matrix.postRotate(Math.toDegrees(trees[at + 4].toDouble()).toFloat())
                    matrix.postTranslate(x + coat.x * r, y + coat.y * r)
                    joined.addPath(crowns[kind][i], matrix)
                }
                if (joined.isEmpty) continue
                fill.color = paint(coat.fill ?: continue, coat.alpha)
                canvas.drawPath(joined, fill)
            }
        }
    }

    // The arrow of a one-way road. It keeps its size on the screen.
    fun direction(canvas: Canvas, arrow: RoadArrow, zoom: Float) {
        if (arrow.length * zoom <= 24) return
        canvas.withTranslation(arrow.x, arrow.y) {
            rotate(Math.toDegrees(arrow.angle.toDouble()).toFloat())
            scale(1 / zoom, 1 / zoom)
            stroke(this, ARROW, Color.WHITE, 3.5f)
            stroke(this, ARROW, OUTLINE, 1.8f)
        }
    }

    // One building on its lot, as its saved design has it. The front faces
    // the road.
    fun building(canvas: Canvas, plot: Plot, pixelsPerMetre: Float) {
        building(canvas, plot, lots.plots.art(plot) ?: return, pixelsPerMetre)
    }

    private fun building(canvas: Canvas, plot: Plot, art: PlottedArt, pixelsPerMetre: Float) {
        // The art faces down, while a facing angle of zero points right.
        val turn = plot.facing - (Math.PI / 2).toFloat()
        val paths = lots.paths(art.look)
        val cos = cos(turn)
        val sin = sin(turn)
        art.look.fills.forEachIndexed { i, coat ->
            if (coat.size * pixelsPerMetre < SMALLEST) return@forEachIndexed
            // A shadow falls the same way for every building.
            val fall = coat.fall
            matrix.setValues(
                floatArrayOf(
                    cos * art.scaleX, -sin * art.scaleY, plot.x + (fall?.get(0) ?: 0f),
                    sin * art.scaleX, cos * art.scaleY, plot.y + (fall?.get(1) ?: 0f), 0f, 0f, 1f))
            canvas.withMatrix(matrix) {
                fill.color = paint(coat.colour(art.light), coat.alpha)
                drawPath(paths[i], fill)
            }
        }
    }

    // A building the player picks or places: the same roof as the
    // finished lot, with an edge of `outline`, as 0xRRGGBB.
    fun building(canvas: Canvas, plot: Plot, zoom: Float, outline: Int) {
        building(canvas, plot, FULL_ART)
        onPlot(canvas, plot) {
            fill.color = paint(outline, 0.22f)
            canvas.drawRect(lot, fill)
            edge.color = OUTLINE
            edge.strokeWidth = 4 / zoom
            canvas.drawRect(lot, edge)
            edge.color = paint(outline)
            edge.strokeWidth = 2.5f / zoom
            canvas.drawRect(lot, edge)
        }
    }

    // A place of work that closed, greyed out with all that stands on it.
    fun closed(canvas: Canvas, plot: Plot) = onPlot(canvas, plot) {
        fill.color = paint(lots.map.colours.closed, 0.7f)
        canvas.drawRect(lot, fill)
    }

    private inline fun onPlot(canvas: Canvas, plot: Plot, draw: () -> Unit) = canvas.withTranslation(plot.x, plot.y) {
        rotate(Math.toDegrees(plot.facing.toDouble()).toFloat() - 90)
        lot.set(-plot.width / 2, -plot.depth / 2, plot.width / 2, plot.depth / 2)
        draw()
    }

    // The land the player does not own yet, in the shade, and the edge of
    // what they own. These lines stay the same size at any zoom.
    fun landBoundary(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        val edge = shapes.boundary ?: return
        val visible = visible(canvas) ?: return
        shade.rewind()
        shade.fillType = Path.FillType.EVEN_ODD
        shade.addRect(
            visible.minX.toFloat(), visible.minY.toFloat(), visible.maxX.toFloat(), visible.maxY.toFloat(), Path.Direction.CW)
        for (tile in shapes.unlocked) shade.addRect(tile, Path.Direction.CW)
        fill.color = LOCKED
        canvas.drawPath(shade, fill)
        stroke(canvas, edge, paint(INK, 0.6f), 3 / zoom)
        if (edgeZoom != zoom) {
            edgeZoom = zoom
            edgeDash = DashPathEffect(floatArrayOf(6 / zoom, 6 / zoom), 0f)
        }
        line.pathEffect = edgeDash
        stroke(canvas, edge, paint(0xfff8dc), 1.5f / zoom)
        line.pathEffect = null
    }

    private fun stroke(canvas: Canvas, path: Path, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawPath(path, line)
    }

    companion object {
        // Closer than this, the map shows lane markings.
        const val MARKING_ZOOM = 0.65f
        // The red of a building that would go, as 0xRRGGBB.
        const val REMOVING = 0xf24b44
        val OUTLINE = paint(INK)
        private val LOCKED = paint(INK, 0.18f)
        private val REPLACE = PorterDuffXfermode(PorterDuff.Mode.SRC)
        // Shapes of a building that are smaller than this, in pixels, are
        // left out.
        private const val SMALLEST = 1.2f
        private val ARROW = Path().apply {
            moveTo(-5f, 0f)
            lineTo(5f, 0f)
            moveTo(1f, -3f)
            lineTo(5f, 0f)
            lineTo(1f, 3f)
        }

        // The colour a preview takes from its level. `ground` is what it
        // has on the ground.
        fun deck(level: Int, ground: Int): Int = when (level) {
            1 -> paint(0x85d7ff)
            2 -> paint(0xc3acff)
            else -> ground
        }
    }
}
