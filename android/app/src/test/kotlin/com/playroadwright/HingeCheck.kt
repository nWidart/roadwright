package com.playroadwright

import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import com.playroadwright.shared.Fold
import com.playroadwright.shared.FoldRoom
import com.playroadwright.shared.foldRoom
import org.junit.Assert.assertEquals
import org.junit.Test

// Where the controls float over the map when a fold splits the window.
// Robolectric cannot fold, so these hand the rule a fake fold.
class HingeCheck {
    private val window = IntSize(2208, 1840)
    private val whole = IntRect(0, 0, 2208, 1840)

    @Test
    fun `No fold leaves the whole window`() {
        assertEquals(FoldRoom(whole, whole), foldRoom(window, null))
    }

    @Test
    fun `A flat fold leaves the whole window`() {
        assertEquals(FoldRoom(whole, whole), foldRoom(window, Fold(IntRect(1104, 0, 1104, 1840), vertical = true, separating = false)))
    }

    // A book: everything keeps to one side of the hinge, the right one
    // when both are as wide.
    @Test
    fun `A vertical fold keeps everything to one side`() {
        val right = IntRect(1104, 0, 2208, 1840)
        assertEquals(FoldRoom(right, right), foldRoom(window, Fold(IntRect(1104, 0, 1104, 1840), vertical = true, separating = true)))
    }

    @Test
    fun `A vertical fold keeps to the wider side`() {
        val left = IntRect(0, 0, 1300, 1840)
        assertEquals(FoldRoom(left, left), foldRoom(window, Fold(IntRect(1300, 0, 1340, 1840), vertical = true, separating = true)))
    }

    // A hinge that hides a strip of the screen: nothing goes under it.
    @Test
    fun `A wide hinge keeps clear of the strip it hides`() {
        val right = IntRect(1150, 0, 2208, 1840)
        assertEquals(FoldRoom(right, right), foldRoom(window, Fold(IntRect(1058, 0, 1150, 1840), vertical = true, separating = true)))
    }

    // Tabletop: the pills at the top keep above the fold, and the bars,
    // cards and sheets below it.
    @Test
    fun `A horizontal fold splits the top from the bottom`() {
        assertEquals(
            FoldRoom(IntRect(0, 0, 2208, 920), IntRect(0, 920, 2208, 1840)),
            foldRoom(window, Fold(IntRect(0, 920, 2208, 920), vertical = false, separating = true)))
    }

    // A fold at the edge of a window, as split screen can give, leaves
    // no room on one side. Ignore it rather than squeeze the controls.
    @Test
    fun `A fold at the edge of the window is ignored`() {
        assertEquals(FoldRoom(whole, whole), foldRoom(window, Fold(IntRect(0, 0, 0, 1840), vertical = true, separating = true)))
        assertEquals(FoldRoom(whole, whole), foldRoom(window, Fold(IntRect(0, 1840, 2208, 1840), vertical = false, separating = true)))
    }

    // A window in split screen that the fold does not cross.
    @Test
    fun `A fold outside the window is ignored`() {
        assertEquals(FoldRoom(whole, whole), foldRoom(window, Fold(IntRect(3000, 0, 3000, 1840), vertical = true, separating = true)))
        assertEquals(FoldRoom(whole, whole), foldRoom(window, Fold(IntRect(0, -40, 2208, -40), vertical = false, separating = true)))
    }
}
