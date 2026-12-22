package com.playroadwright.shared

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import com.playroadwright.game.map.Bounds

// A box in pixels, in points.
fun Rect.points(density: Float): Bounds = density.toDouble().let { Bounds(left / it, top / it, right / it, bottom / it) }

// Tell where this is in the window, in points, whenever it moves or grows.
@Composable
fun Modifier.placed(tell: (Bounds) -> Unit): Modifier {
    val density = LocalDensity.current.density
    return onGloballyPositioned { tell(it.boundsInWindow().points(density)) }
}
