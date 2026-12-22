package com.playroadwright

import android.graphics.Bitmap
import android.graphics.Canvas
import com.playroadwright.game.MapPaths
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Town
import com.playroadwright.map.look
import com.playroadwright.map.paint
import com.playroadwright.overlays.OverlayPainter
import com.playroadwright.overlays.OverlayView
import java.io.File
import java.lang.ref.WeakReference
import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

// The drawing parts of ios/OverlayCheck.swift and ios/SurveyCheck.swift,
// which need Android's canvas. The game module's checks port the rest.
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class OverlayDrawingCheck {
    private fun town(file: File) = Town.open(UUID.randomUUID(), file.readBytes()).game

    // The middle of the first road stays green at both zoom limits.
    @Test
    fun `Congestion paints the first road green at every zoom`() {
        val game = town(File(System.getProperty("roadwright.assets"), "River.json"))
        val map = MapPaths(game.map())
        val roads = TrafficOverlay.read(game, MapLayer.CONGESTION, map, previous = null, filter = null, size = 100.0)
        val bounds = roads.geometry.lines[0].bounds
        for (zoom in listOf(0.03f, 8f)) {
            val bitmap = Bitmap.createBitmap(20, 20, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bitmap)
            canvas.look(Camera(bounds.midX, bounds.midY, zoom.toDouble()), 20f, 20f)
            OverlayPainter().draw(canvas, roads, zoom)
            assertEquals(paint(0x8fe07a), bitmap.getPixel(10, 10))
        }
    }

    // A layer that is off must not keep the whole map of its town.
    @Test
    fun `a hidden layer lets go of its town`() {
        val view = OverlayView(RuntimeEnvironment.getApplication())
        val map = show(view)
        view.update(null, Camera(0.0, 0.0, 1.0))
        for (i in 1..20) {
            if (map.get() == null) return
            System.gc()
            Thread.sleep(20)
        }
        fail("The map is still there")
    }

    private fun show(view: OverlayView): WeakReference<MapPaths> {
        val game = town(File(System.getProperty("roadwright.assets"), "River.json"))
        val map = MapPaths(game.map())
        view.update(TrafficOverlay.read(game, MapLayer.CONGESTION, map, previous = null, filter = null, size = 100.0), Camera(0.0, 0.0, 1.0))
        view.drawLevel(Canvas(Bitmap.createBitmap(20, 20, Bitmap.Config.ARGB_8888)), 0, 1f)
        return WeakReference(map)
    }

    // Each match that Find next shows on a busy morning paints something.
    @Test
    fun `Find next shows a painted match on every layer`() {
        val game = town(File(System.getProperty("roadwright.playtests"), "level-5.json"))
        game.advance(2000u)
        val map = MapPaths(game.map())
        for (layer in listOf(
            MapLayer.ACCESS, MapLayer.NOISE, MapLayer.AIR, MapLayer.MOOD, MapLayer.DEMAND, MapLayer.LIVE,
            MapLayer.LOGISTICS,
        )) {
            var overlay = TrafficOverlay.read(game, layer, map, previous = null, filter = null, size = 100.0)
            val band = overlay.counts.indexOfLast { it > 0 }
            if (band < 0) continue
            overlay = TrafficOverlay.read(game, layer, map, previous = overlay, filter = band, size = 100.0)
            for ((width, height) in listOf(350 to 600, 600 to 180)) {
                val (next, focus) = overlay.findNext(width.toDouble(), height.toDouble(), 1.0)!!
                overlay = next
                val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
                val canvas = Canvas(bitmap)
                canvas.look(focus, width.toFloat(), height.toFloat())
                OverlayPainter().draw(canvas, overlay, focus.zoom.toFloat())
                val pixels = IntArray(width * height)
                bitmap.getPixels(pixels, 0, width, 0, 0, width, height)
                assertTrue("$layer painted nothing", pixels.any { it != 0 })
            }
        }
    }
}
