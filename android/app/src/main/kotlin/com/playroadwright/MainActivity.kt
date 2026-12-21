package com.playroadwright

import android.content.ContentResolver
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.lifecycle.ViewModelProvider
import com.playroadwright.cloud.CloudLifecycle
import com.playroadwright.feedback.FeedbackLifecycle
import com.playroadwright.towns.TownFiles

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
        // The town screens reach the file picker and saver through TownFiles.
        setContent { TownFiles(model) { PlayView(model) } }
        lifecycle.addObserver(FeedbackLifecycle(model.feedback, model.session, intent))
        lifecycle.addObserver(CloudLifecycle(this, model, savedInstanceState))
        // A turn of the phone brings the same intent again, and so does a
        // launch from Recents after Back closed the app. Open it once.
        val fromHistory = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null && !fromHistory) receive(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        receive(intent)
    }

    // Another app asked Roadwright to open a town file. Only a file that
    // app hands over itself, never a path Roadwright would read with its
    // own rights.
    private fun receive(intent: Intent?) {
        val file = intent?.data
        if (intent?.action == Intent.ACTION_VIEW && file?.scheme == ContentResolver.SCHEME_CONTENT) model.open(file)
    }

    override fun onStop() {
        super.onStop()
        // A turn of the phone stops the activity too. The town plays on.
        if (!isChangingConfigurations) model.stop()
    }
}
