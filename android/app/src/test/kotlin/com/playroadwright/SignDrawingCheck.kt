package com.playroadwright

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import com.playroadwright.buildings.LotArt
import com.playroadwright.junctions.JunctionMap
import java.io.File
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

// The signs turn with the traffic they are for, as on the web's flat map.
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class SignDrawingCheck {
    private val signs = JunctionMap(LotArt { File(System.getProperty("roadwright.assets"), "MapArt/$it").readBytes() })

    // How far a sign of size 100 reaches from its middle at `turn` past the
    // way its traffic goes.
    private fun reach(kind: Int, facing: Double, turn: Double): Int {
        val picture = Bitmap.createBitmap(400, 400, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(picture)
        canvas.translate(200f, 200f)
        // A sign is at least 2.4 metres.
        canvas.scale(100 / 2.4f, 100 / 2.4f)
        signs.controls(floatArrayOf(kind.toFloat(), 0f, 0f, facing.toFloat(), 0f, 0f), canvas, 10f)
        val angle = facing + turn
        return (0..199).last { Color.alpha(picture.getPixel((200 + it * cos(angle)).toInt(), (200 + it * sin(angle)).toInt())) > 127 }
    }

    @Test
    fun `the point of a give-way sign is the way its traffic goes`() {
        for (facing in listOf(0.0, 1.0, PI / 2, 2.5, PI, -2.0)) {
            val point = reach(4, facing, 0.0)
            assertEquals("the point at $facing", 140.0, point.toDouble(), 5.0)
            assertEquals("the back at $facing", point / 2.0, reach(4, facing, PI).toDouble(), 5.0)
        }
    }

    // A corner of the diamond and a side of the eight-sided stop sign.
    @Test
    fun `the priority and stop signs turn with the traffic`() {
        for (facing in listOf(0.0, 0.3, PI / 4, 2.0)) {
            assertEquals(113.0, reach(6, facing, 0.0).toDouble(), 8.0)
            assertEquals(83.0, reach(6, facing, PI / 4).toDouble(), 5.0)
            assertEquals(105.0, reach(5, facing, 0.0).toDouble(), 3.0)
            assertEquals(113.0, reach(5, facing, PI / 8).toDouble(), 5.0)
        }
    }
}
