package com.playroadwright

import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Session
import com.playroadwright.game.towns.TownStore
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.HistoryButtons
import com.playroadwright.shared.LabelledHistoryButtons
import com.playroadwright.shared.ToolLabel
import kotlin.io.path.createTempDirectory
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

// Ports checkHistoryButtons from ios/RoadOptionsCheck.swift: Undo and
// Redo, two points apart, take 90 by 44 points at the usual font size and
// at the largest, so the road options never move as the text grows. In a
// tool bar, Close and the labelled Undo and Redo take 144 by 48.
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class HistoryButtonsCheck {
    @Test
    fun `History buttons keep their size`() {
        val root = createTempDirectory("history").toFile()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        try {
            val session = Session(TownStore(root), scope)
            for (fontScale in listOf(1f, 2f)) {
                val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
                var size = IntSize.Zero
                var density = 1f
                activity.setContent {
                    val screen = LocalDensity.current
                    density = screen.density
                    CompositionLocalProvider(LocalDensity provides Density(screen.density, fontScale)) {
                        Row(Modifier.onSizeChanged { size = it }, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                            HistoryButtons(session)
                        }
                    }
                }
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals("History buttons moved at font scale $fontScale", 90 to 44,
                    Math.round(size.width / density) to Math.round(size.height / density))

                val bar = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
                bar.setContent {
                    val screen = LocalDensity.current
                    CompositionLocalProvider(LocalDensity provides Density(screen.density, fontScale)) {
                        Row(Modifier.onSizeChanged { size = it }, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                            Box(Modifier.size(52.dp, 48.dp)) { ToolLabel("Close", Glyph.CLOSE) }
                            LabelledHistoryButtons(session)
                        }
                    }
                }
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals("Tool buttons moved at font scale $fontScale", 144 to 48,
                    Math.round(size.width / density) to Math.round(size.height / density))
            }
        } finally {
            scope.cancel()
            root.deleteRecursively()
        }
    }
}
