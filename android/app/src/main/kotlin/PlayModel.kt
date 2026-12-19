package com.playroadwright

import android.app.Application
import android.net.Uri
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.AndroidViewModel
import com.playroadwright.game.Cue
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.TownError
import com.playroadwright.game.TownStore
import java.io.ByteArrayOutputStream
import java.io.InputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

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
    val sheets = Sheets { session.cue(Cue.TOOL) }
    val partners = Partners()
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

    // A town file sent to the app, such as a web export opened from Files.
    // It becomes a new town in the list and opens. A town that is still
    // on its way in goes first.
    fun open(file: Uri) {
        scope.launch {
            val data = try {
                withContext(Dispatchers.IO) {
                    getApplication<Application>().contentResolver.openInputStream(file)?.use { it.readUpTo(TownStore.LIMIT + 1) }
                }
            } catch (_: Exception) {
                null
            }
            if (data == null) {
                session.error = TownError(TownError.Reason.DAMAGED).message
                return@launch
            }
            snapshotFlow { session.loading }.first { !it }
            session.load(Source.Import(data))
        }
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

// Read at most `limit` bytes, so a huge file cannot fill the memory.
private fun InputStream.readUpTo(limit: Int): ByteArray {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    while (out.size() < limit) {
        val count = read(buffer, 0, minOf(buffer.size, limit - out.size()))
        if (count < 0) break
        out.write(buffer, 0, count)
    }
    return out.toByteArray()
}
