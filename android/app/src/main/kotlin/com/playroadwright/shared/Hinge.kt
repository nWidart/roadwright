package com.playroadwright.shared

import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.window.layout.FoldingFeature
import androidx.window.layout.WindowInfoTracker

// The fold of a foldable phone, in the window's pixels. It is
// `separating` when it splits the screen in two: half open, or a hinge
// that hides a strip of it. A `vertical` fold runs from top to bottom,
// as in a book.
data class Fold(val bounds: IntRect, val vertical: Boolean, val separating: Boolean)

// Where the controls float over the map, in the window's pixels: `top`
// for the level and the balance, `bottom` for the bars, the cards, the
// menu and the sheets.
data class FoldRoom(val top: IntRect, val bottom: IntRect)

// Nothing that floats over the map sits on a fold that splits the window.
// Held like a book, everything keeps to the wider side, or the right one
// where a right thumb reaches. On a table, the level and the balance keep
// above the fold and the rest below it, nearer the hands. The map stays
// under the whole window. A fold with no room on one side is ignored, as
// one at the edge of a window in split screen.
fun foldRoom(window: IntSize, fold: Fold?): FoldRoom {
    val whole = IntRect(0, 0, window.width, window.height)
    if (fold == null || !fold.separating) return FoldRoom(whole, whole)
    val bounds = fold.bounds
    if (fold.vertical) {
        val left = IntRect(0, 0, bounds.left, window.height)
        val right = IntRect(bounds.right, 0, window.width, window.height)
        if (left.width <= 0 || right.width <= 0) return FoldRoom(whole, whole)
        val side = if (left.width > right.width) left else right
        return FoldRoom(side, side)
    }
    val above = IntRect(0, 0, window.width, bounds.top)
    val below = IntRect(0, bounds.bottom, window.width, window.height)
    if (above.height <= 0 || below.height <= 0) return FoldRoom(whole, whole)
    return FoldRoom(above, below)
}

// The fold of the app's window, as PlayView reads it, or null.
val LocalFold = staticCompositionLocalOf<Fold?> { null }

// Reads the fold from Jetpack WindowManager while the screen shows. It
// changes as the phone folds, unfolds or the window moves.
@Composable
fun rememberFold(): Fold? {
    val activity = LocalActivity.current
    val layouts = remember(activity) { activity?.let { WindowInfoTracker.getOrCreate(it).windowLayoutInfo(it) } }
    val info by (layouts ?: return null).collectAsState(null)
    val feature = info?.displayFeatures?.filterIsInstance<FoldingFeature>()?.firstOrNull() ?: return null
    val bounds = feature.bounds
    return Fold(
        IntRect(bounds.left, bounds.top, bounds.right, bounds.bottom),
        vertical = feature.orientation == FoldingFeature.Orientation.VERTICAL,
        separating = feature.isSeparating)
}

// Which controls: the level and the balance at the top, or the rest.
enum class FoldPart { TOP, BOTTOM }

// The space between the window's edges and the part of it that `part`
// keeps to. Inside the safe drawing padding, only what goes past that
// padding pads, as with any window insets. What pads by it must fill the
// window, apart from padding that its parents used up.
@Composable
fun foldInsets(part: FoldPart): WindowInsets {
    val window = LocalWindowInfo.current.containerSize
    val room = foldRoom(window, LocalFold.current)
    val box = if (part == FoldPart.TOP) room.top else room.bottom
    return WindowInsets(box.left, box.top, window.width - box.right, window.height - box.bottom)
}

// The width of the part of the window the bars keep to.
@Composable
fun barRoomWidth(): Dp {
    val room = foldRoom(LocalWindowInfo.current.containerSize, LocalFold.current)
    return with(LocalDensity.current) { room.bottom.width.toDp() }
}

// Places something that floats over the map at `alignment` in its part of
// the window, as `foldInsets` gives it. It takes no touches of its own.
fun Modifier.floating(insets: WindowInsets, alignment: Alignment): Modifier =
    fillMaxSize().windowInsetsPadding(insets).wrapContentSize(alignment)

// A dialog in the middle of the part of the window the bars keep to, off
// a fold that splits the window, with a margin on each side. While the
// keyboard shows, the dialog sits above it, as any dialog does. With no
// such fold it is a plain dialog. A dialog that shows only once stays open
// after a tap beside it, with `outsideCloses` false.
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FoldDialog(onDismissRequest: () -> Unit, outsideCloses: Boolean = true, content: @Composable () -> Unit) {
    val window = LocalWindowInfo.current.containerSize
    val room = foldRoom(window, LocalFold.current).bottom
    val density = LocalDensity.current
    // A dialog sits in the middle of the window less its system bars,
    // moved by x and y.
    val bars = WindowInsets.systemBars
    val direction = LocalLayoutDirection.current
    val left = bars.getLeft(density, direction)
    val right = window.width - bars.getRight(density, direction)
    val top = bars.getTop(density)
    val bottom = window.height - bars.getBottom(density)
    val x = room.center.x - (left + right) / 2
    val y = room.center.y - (top + bottom) / 2
    val width = with(density) { room.width.toDp() } - 32.dp
    val split = room != IntRect(0, 0, window.width, window.height)
    Dialog(onDismissRequest, DialogProperties(dismissOnClickOutside = outsideCloses)) {
        val dialog = (LocalView.current.parent as? DialogWindowProvider)?.window
        val typing = WindowInsets.isImeVisible
        // A fold that opens flat while the dialog shows sends it back to
        // the middle.
        val across = if (split) x else 0
        val down = if (split && !typing) y else 0
        SideEffect {
            val place = dialog?.attributes ?: return@SideEffect
            if (place.x != across || place.y != down) {
                place.x = across
                place.y = down
                dialog.attributes = place
            }
        }
        // The same Box with or without a fold, so what the dialog holds,
        // such as a name being typed, outlasts the fold.
        Box(Modifier.widthIn(max = if (split) width else Dp.Unspecified)) { content() }
    }
}
