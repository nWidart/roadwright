package com.playroadwright

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.lifecycle.ViewModelProvider

class MainActivity : ComponentActivity() {
    // A factory of its own for each activity. The shared one keeps the
    // first app it sees for good, which breaks the screenshot tests: each
    // of them starts an app of its own.
    internal val model: PlayModel by viewModels { ViewModelProvider.AndroidViewModelFactory(application) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // The map is light under both bars, so their icons stay dark.
        val clear = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
        enableEdgeToEdge(clear, clear)
        setContent { PlayView(model) }
    }

    override fun onStop() {
        super.onStop()
        // A turn of the phone stops the activity too. The town plays on.
        if (!isChangingConfigurations) model.stop()
    }
}
