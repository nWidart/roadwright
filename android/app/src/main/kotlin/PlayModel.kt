package com.playroadwright

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.TownStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

// Holds the town for as long as the app is open, so a turn of the phone
// does not load it again. The session lives on the main thread.
class PlayModel(app: Application) : AndroidViewModel(app) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    // Towns are kept in a folder of the app's own files. The first launch
    // opens the starter town that ships with the app.
    val session = Session(TownStore(app.filesDir.resolve("towns")), scope) {
        app.assets.open("River.json").use { it.readBytes() }
    }
    // The sheet over the map, kept through a turn of the phone.
    val sheets = Sheets()
    val lots = LotArt { app.assets.open("lots.json").use { it.readBytes().decodeToString() } }

    init {
        // An app opened again at once can find the last town still saving.
        // Read it once it is saved, or this session would write it back
        // older.
        val saving = closing?.takeIf { it.isActive }
        if (saving == null) {
            session.load(Source.Resume)
        } else {
            scope.launch {
                saving.join()
                session.load(Source.Resume)
            }
        }
        scope.launch(Dispatchers.Default) { lots.warm() }
    }

    // The app left the screen, and Android may end it at any time. Pause
    // and save. Coming back leaves the town paused.
    fun stop() {
        session.playing = false
        scope.launch { session.flush() }
    }

    // The session closes with its scope. Save first. A model that closed
    // just before this one may still be saving the town this one never
    // got to open, so the next model must wait for both.
    override fun onCleared() {
        session.playing = false
        val earlier = closing
        closing = scope.launch {
            earlier?.join()
            session.flush()
            scope.cancel()
        }
    }

    internal companion object {
        // The save of the last model that closed. Only the main thread
        // reads and writes it. The screenshot tests wait for it.
        var closing: Job? = null
            private set
    }
}
