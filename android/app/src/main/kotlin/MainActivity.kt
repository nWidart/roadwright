package com.playroadwright

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status

private val ink = Color(0xFF2B3350)
private val paper = Color(0xFFFFFCF5)

// The first screen only proves that the phone runs the Rust town. The map
// replaces it.
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val status by produceState<Status?>(null) {
                // Keep the town off the main thread, as the iOS worker does.
                withContext(Dispatchers.Default) {
                    val game = Game(37u)
                    while (true) {
                        value = game.advance(2u)
                        delay(100)
                    }
                }
            }
            Box(
                Modifier.fillMaxSize().background(paper).safeDrawingPadding(),
                contentAlignment = Alignment.Center,
            ) {
                BasicText(
                    status?.let { "${it.clock} · tick ${it.tick} · ${it.people} people" } ?: "Opening the town…",
                    style = TextStyle(color = ink, fontSize = 20.sp),
                )
            }
        }
    }
}
