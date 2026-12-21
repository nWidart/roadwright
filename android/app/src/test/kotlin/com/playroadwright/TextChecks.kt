package com.playroadwright

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.text.TextLayoutResult
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue

// Checks without eyes that the pictures of any feature can use: whether a
// text reads whole and a control lies on screen.

// What shows `label` lies wholly inside its window.
fun Picture.assertOnScreen(label: String) {
    val (view, node) = find(label)
    val bounds = node.boundsInRoot
    val inside = bounds.left >= 0f && bounds.top >= 0f && bounds.right <= view.width && bounds.bottom <= view.height
    assertTrue("\"$label\" is off screen", !bounds.isEmpty && inside)
}

// What shows `text` lays it all out and shows it at a size one can read:
// no line past its limit, none ending in dots, none cut at the bottom, no
// part hidden by what holds it, no line broken but at a space, a hyphen,
// a dash or a slash, and no letter under 9 dp after shrinking. Compose's
// own hasVisualOverflow also counts a short line in a wide box. It does
// not see text that something else is drawn over.
fun Picture.assertWhole(text: String) = assertWhole(find(text).second, text)

fun assertWhole(node: SemanticsNode, text: String) {
    val layouts = mutableListOf<TextLayoutResult>()
    node.config[SemanticsActions.GetTextLayoutResult].action!!(layouts)
    val layout = layouts.single()
    val cut = layout.multiParagraph.didExceedMaxLines || layout.didOverflowHeight ||
        (0 until layout.lineCount).any(layout::isLineEllipsized)
    assertFalse("\"$text\" is cut off", cut)
    // The bounds are clipped by every parent; the size is not.
    val shown = node.boundsInRoot
    val hidden = shown.width < node.size.width - 1 || shown.height < node.size.height - 1
    assertFalse("\"$text\" is partly hidden by what holds it", hidden)
    for (line in 0 until layout.lineCount - 1) {
        val last = text[layout.getLineEnd(line) - 1]
        val atBreak = (last.isWhitespace() && last != '\u00A0') || last in "-/\u2013\u2014"
        assertTrue("\"$text\" breaks a line inside a word", atBreak)
    }
    val input = layout.layoutInput
    val size = input.style.fontSize
    if (size.isSp) {
        val shownSize = size.value * input.density.fontScale
        assertTrue("\"$text\" shrinks to $shownSize dp", shownSize >= 9f)
    }
}
