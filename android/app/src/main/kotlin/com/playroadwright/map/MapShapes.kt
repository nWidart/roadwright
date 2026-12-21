package com.playroadwright.map

import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import com.playroadwright.game.MapPaths
import com.playroadwright.game.map.Point
import com.playroadwright.game.towns.Camera

// An opaque colour from 0xRRGGBB, as the web game and iOS write them.
fun paint(rgb: Int): Int = rgb or (0xFF shl 24)

// The same colour, partly see-through.
fun paint(rgb: Int, alpha: Float): Int = rgb or ((alpha * 255).toInt() shl 24)

// The dark blue of every outline, line and label, as 0xRRGGBB.
const val INK = 0x2b3350

// Draw in metres from here on, as `camera` shows them on a view `width`
// by `height` points. iOS does the same in `transform`.
fun Canvas.look(camera: Camera, width: Float, height: Float) = look(camera, Point(width / 2.0, height / 2.0))

// The same, with the camera's point at `center` instead of the middle.
fun Canvas.look(camera: Camera, center: Point) {
    val zoom = camera.zoom.toFloat()
    translate(center.x.toFloat(), center.y.toFloat())
    scale(zoom, zoom)
    translate(-camera.x.toFloat(), -camera.y.toFloat())
}

// The drawing half of MapPaths: the decoded lines as paths, built once
// per map change. Nothing here changes afterwards, so the overview worker
// may draw the same paths from its own thread.
class MapShapes(val paths: MapPaths) {
    val terrain: List<Path> = paths.terrain.map { it.line.path() }
    val roads: List<Path> = paths.roads.map { it.line.path() }
    val bridges: List<Path> = paths.bridges.map { it.line.path() }
    val markings: List<Path> = paths.markings.map { it.line.path() }

    // The colour of a ramp runs from one level to the other along the
    // road. Null for a road that stays on one level.
    val ramps: List<Shader?> = paths.roads.map { road ->
        val line = road.line
        if (road.from == road.to || line.size < 4) return@map null
        val ground = MapArtwork.surface(road.speed)
        LinearGradient(
            line[0], line[1], line[line.size - 2], line[line.size - 1],
            MapArtwork.deck(road.from, ground), MapArtwork.deck(road.to, ground), Shader.TileMode.CLAMP)
    }

    val unlocked: List<RectF> = paths.unlocked.map {
        RectF(it.minX.toFloat(), it.minY.toFloat(), it.maxX.toFloat(), it.maxY.toFloat())
    }

    // The edge of the player's land, or null when all of it is open.
    val boundary: Path? = paths.boundary.takeIf { it.isNotEmpty() }?.let { edges ->
        Path().apply {
            for (i in edges.indices step 4) {
                moveTo(edges[i], edges[i + 1])
                lineTo(edges[i + 2], edges[i + 3])
            }
        }
    }
}

// A path through a line of x and y pairs.
fun FloatArray.path(): Path {
    val path = Path()
    for (i in 0 until size - 1 step 2) {
        if (i == 0) path.moveTo(this[i], this[i + 1]) else path.lineTo(this[i], this[i + 1])
    }
    return path
}
