package com.playroadwright.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.paper
import kotlinx.coroutines.delay

// The one sheet the shell shows at a time, over the map and the bars.
// System Back closes it. The view model keeps it, so a turn of the phone
// keeps it open. Use it from the main thread. `opened` runs when a sheet
// opens over none. A `tall` sheet may use the whole height of the
// screen, as the large iOS sheets of the town library do.
class Sheets(private val opened: () -> Unit = {}, private val left: () -> Unit = {}) {
    var shown by mutableStateOf<(@Composable () -> Unit)?>(null)
        private set
    var tall by mutableStateOf(false)
        private set
    // What TalkBack calls the open sheet.
    var title by mutableStateOf(SHEET_TITLE)
        private set
    // The sheet has just made way for the map.
    internal var leaving by mutableStateOf(false)

    fun show(tall: Boolean = false, content: @Composable () -> Unit) = show(SHEET_TITLE, tall, content)

    // Shows a sheet that TalkBack names by its heading. When one sheet
    // opens in place of another, the new title is how TalkBack hears it.
    fun show(title: String, tall: Boolean = false, content: @Composable () -> Unit) {
        if (shown == null) opened()
        this.title = title
        this.tall = tall
        leaving = false
        shown = content
    }

    fun close() {
        shown = null
    }

    // A step or a letter on the sheet leads to the map.
    fun leave() {
        left()
        close()
        leaving = true
    }
}

// Shows the open sheet at the bottom of the screen, clear of the fold of
// a foldable as the bars are. A tap beside it closes it. It is as tall as
// its content, up to 490 points, as the iOS sheets open on a phone. In a
// wide window, such as a tablet's, it may grow to two thirds of the
// height, near the size of an iPad form sheet. On a short screen, when it is
// tall, or past the font size the bars stop at, it may use all of it, as
// iOS opens its sheets large at the accessibility sizes.
@Composable
fun SheetHost(sheets: Sheets) {
    if (sheets.leaving) Leaving(sheets)
    val content = sheets.shown ?: return
    val short = windowHeight() < 600.dp
    val large = largeFont()
    val highest = if (windowWidth() >= 600.dp) maxOf(490.dp, windowHeight() * 2 / 3) else 490.dp
    Box(
        Modifier.fillMaxSize().background(ink.copy(alpha = 0.22f))
            .pointerInput(sheets) { detectTapGestures { sheets.close() } }
            .windowInsetsPadding(foldInsets(FoldPart.BOTTOM)),
        contentAlignment = Alignment.BottomCenter,
    ) {
        val shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
        Column(
            Modifier.widthIn(max = 640.dp).fillMaxWidth()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                .then(if (short || large || sheets.tall) Modifier else Modifier.heightIn(max = highest))
                .background(paper, shape)
                // Taps on the sheet stay on the sheet.
                .pointerInput(Unit) { detectTapGestures { } }
                // TalkBack says a sheet opened, or that another took its
                // place, as it does for Android's own bottom sheets. What it
                // covers is hidden from TalkBack.
                .semantics { paneTitle = sheets.title }
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom)),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(Modifier.padding(top = 6.dp).size(36.dp, 5.dp).background(ink.copy(alpha = 0.2f), CircleShape))
            content()
        }
    }
}

// The button that led to the map went away under the finger. Keep the second
// of two quick taps from what the sheet covered, such as Undo.
@Composable
private fun Leaving(sheets: Sheets) {
    val doubleTap = LocalViewConfiguration.current.doubleTapTimeoutMillis
    LaunchedEffect(sheets) {
        delay(doubleTap)
        sheets.leaving = false
    }
    Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { } })
}

// What TalkBack calls a sheet with no title of its own.
const val SHEET_TITLE = "Bottom sheet"

// What lies under the open sheet. A screen reader stays on the sheet, as
// it does on iOS, and does not wander to the map and the bars.
fun Modifier.underSheet(sheets: Sheets): Modifier = if (sheets.shown != null) clearAndSetSemantics {} else this

// The height of the app's window.
@Composable
fun windowHeight(): Dp = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.height.toDp() }

// The width of the app's window.
@Composable
fun windowWidth(): Dp = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.width.toDp() }
