package com.playroadwright.shared

import android.content.Intent
import android.os.Bundle
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import com.playroadwright.heading
import com.playroadwright.towns.CHEVRON

// The pages of the website that Google Play wants within reach in the app.
const val PRIVACY_POLICY = "https://playroadwright.com/privacy/"
const val DELETE_ACCOUNT = "https://playroadwright.com/delete-account/"

// The Custom Tabs protocol without its library: a session extra, even an
// empty one, asks the browser for a tab over the app. A browser without
// Custom Tabs opens the page as usual.
fun customTab(url: String) = Intent(Intent.ACTION_VIEW, url.toUri())
    .putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })

// A row of a settings card that opens another page.
@Composable
fun PageRow(title: String, glyph: Glyph? = null, open: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button, onClick = open),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        glyph?.let { GlyphImage(it, Modifier.padding(end = 6.dp), size = 18.dp) }
        BasicText(title, Modifier.weight(1f), style = heading)
        GlyphImage(Glyph.CHEVRON, size = 14.dp)
    }
}
