package com.playroadwright

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.TownStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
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
    val lots = LotArt { app.assets.open("lots.json").use { it.readBytes().decodeToString() } }
    private var active = true

    init {
        session.load(Source.Resume)
        scope.launch(Dispatchers.Default) { lots.warm() }
    }

    fun start() {
        active = true
    }

    // The app left the screen, and Android may end it at any time. Pause
    // and save. Coming back leaves the town paused.
    fun stop() {
        active = false
        session.playing = false
        scope.launch { session.flush() }
    }

    // A tap that arrives after the app left the screen must not start play.
    fun changeSpeed() {
        if (active) session.play(session.speed.next)
    }

    // The session closes with its scope. Save first.
    override fun onCleared() {
        session.playing = false
        scope.launch {
            session.flush()
            scope.cancel()
        }
    }
}
