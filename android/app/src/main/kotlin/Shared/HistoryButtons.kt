package com.playroadwright

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Session

// Undo and Redo. Each is dimmed when there is nothing to take back or
// bring back, or while the tool is busy. Redo always shows, so an edit
// never moves the bar, as on iOS.
@Composable
fun HistoryButtons(session: Session) {
    HistoryButton(Glyph.UNDO, "Undo", session.canUndo, session::undo)
    HistoryButton(Glyph.REDO, "Redo", session.canRedo, session::redo)
}

@Composable
private fun HistoryButton(glyph: Glyph, name: String, enabled: Boolean, action: () -> Unit) {
    Box(
        Modifier.size(44.dp).clickable(enabled, role = Role.Button, onClick = action)
            .semantics { contentDescription = name }.alpha(if (enabled) 1f else 0.32f),
        contentAlignment = Alignment.Center,
    ) {
        GlyphImage(glyph, size = 18.dp)
    }
}

// The same with a word under each glyph, as the iOS tool bars show them.
@Composable
fun LabelledHistoryButtons(session: Session) {
    LabelledHistoryButton(Glyph.UNDO, "Undo", session.canUndo, session::undo)
    LabelledHistoryButton(Glyph.REDO, "Redo", session.canRedo, session::redo)
}

@Composable
private fun LabelledHistoryButton(glyph: Glyph, name: String, enabled: Boolean, action: () -> Unit) {
    ToolLabel(
        name, glyph,
        Modifier.clickable(enabled, role = Role.Button, onClick = action)
            .clearAndSetSemantics { contentDescription = name }.alpha(if (enabled) 1f else 0.32f))
}
