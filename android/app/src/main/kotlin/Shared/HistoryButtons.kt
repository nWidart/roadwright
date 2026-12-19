package com.playroadwright

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Session

// Undo, and Redo once there is something to redo. `reserveRedo` keeps
// room for Redo so the bar does not shift.
@Composable
fun HistoryButtons(session: Session, reserveRedo: Boolean = false) {
    HistoryButton(Glyph.UNDO, "Undo", session.canUndo, session::undo)
    if (reserveRedo || session.canRedo) HistoryButton(Glyph.REDO, "Redo", session.canRedo, session::redo)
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
