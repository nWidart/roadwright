package com.playroadwright.map

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.game.scenery.ArtShape
import com.playroadwright.game.scenery.ShapeCoat

// The shapes of a coat from art.json as one path.
internal fun List<ArtShape>.path(): Path {
    val path = Path()
    for (shape in this) {
        shape.box?.let { (x, y, w, h) -> path.addRoundRect(x, y, x + w, y + h, shape.round, shape.round, Path.Direction.CW) }
        shape.oval?.let { (x, y, rx, ry) -> path.addOval(x - rx, y - ry, x + rx, y + ry, Path.Direction.CW) }
        shape.poly?.let { points ->
            path.moveTo(points[0], points[1])
            for (i in 2 until points.size - 1 step 2) path.lineTo(points[i], points[i + 1])
            path.close()
        }
    }
    return path
}

// Draw a vehicle, a shelter or a person as art.json has it. This makes its
// paths afresh, so draw once and keep the picture.
internal fun Canvas.drawArt(coats: List<ShapeCoat>) {
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    for (coat in coats) {
        val stroke = coat.stroke
        paint.style = if (stroke == null) Paint.Style.FILL else Paint.Style.STROKE
        paint.color = paint(coat.fill ?: stroke ?: continue, coat.alpha)
        paint.strokeWidth = coat.width
        paint.strokeCap = cap(coat.cap)
        paint.strokeJoin = join(coat.join)
        drawPath(coat.shapes.path(), paint)
    }
}
