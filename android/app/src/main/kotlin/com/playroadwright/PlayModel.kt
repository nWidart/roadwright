package com.playroadwright

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.AndroidViewModel
import com.playroadwright.buildings.LotArt
import com.playroadwright.cloud.GoogleBrowser
import com.playroadwright.cloud.phoneCloud
import com.playroadwright.feedback.PhoneDefaults
import com.playroadwright.feedback.PhoneSpeaker
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.feedback.GameFeedback
import com.playroadwright.game.feedback.TownNews
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.scenery.StreetScene
import com.playroadwright.game.study.MapStudy
import com.playroadwright.game.towns.TownError
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.towns.readTownFile
import com.playroadwright.shared.Sheets
import com.playroadwright.towns.TownPictures
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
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
    // The sheet over the map, kept through a turn of the phone. A step from
    // it to the map closes the menu too.
    val sheets = Sheets(opened = { session.cue(Cue.TOOL) }, left = { menu = false })
    // The card of what the player tapped on the map, and the letters.
    val inspection = Inspection(session)
    // The menu above the play bar is open.
    var menu by mutableStateOf(false)
    // The level, rewards, day reports and land of the open town.
    val progress = Progress(session, inspection)
    // Town files sent to the app open one at a time.
    private val opening = Mutex()
    val lots = LotArt { file -> app.assets.open("MapArt/$file").use { it.readBytes() } }
    // The small pictures in the list of towns.
    val pictures = TownPictures(app, session, lots, scope)
    // Parked cars and the people at bus stops.
    val streets = StreetScene(session) { lots.plots }
    // The noise and the air, and what else the map tells beside a layer.
    val study = MapStudy(session, progress.layers)
    val partners = Partners()
    // Sound and touch for what the player does. See Feedback.
    val feedback = GameFeedback(PhoneSpeaker(app), PhoneDefaults(app))
    // Google sign-in and cloud backups, ready before the first town
    // opens. See Cloud.
    val cloud = phoneCloud(app, session, scope)
    val browser = GoogleBrowser(app.packageName)

    init {
        session.cue = feedback::play
        inspection.picked = progress.layers::picked
        TownNews(session, feedback)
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
    // on its way in goes first, and files sent quickly one after another
    // each open in turn.
    fun open(file: Uri) {
        scope.launch {
            opening.withLock {
                val data = try {
                    withContext(Dispatchers.IO) { read(file) }
                } catch (failure: TownError) {
                    session.error = failure.message
                    return@withLock
                } catch (_: Exception) {
                    null
                }
                if (data == null) {
                    session.error = TownError(TownError.Reason.DAMAGED).message
                    return@withLock
                }
                snapshotFlow { session.loading }.first { !it }
                session.load(Source.Import(data))
                snapshotFlow { session.loading }.first { !it }
            }
        }
    }

    // The size the sending app gives, when it gives one, lets a file that
    // is too large be refused before it is read.
    private fun read(file: Uri): ByteArray? {
        val resolver = getApplication<Application>().contentResolver
        val size = resolver.query(file, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { row ->
            if (row.moveToFirst() && !row.isNull(0)) row.getLong(0).takeIf { it >= 0 } else null
        }
        return resolver.openInputStream(file)?.use { readTownFile(it, size) }
    }

    // The app left the screen, and Android may end it at any time. Pause
    // and save. Coming back leaves the town paused.
    fun stop() {
        session.playing = false
        pictures.take()
        scope.launch { session.flush() }
    }

    // The session closes with its scope. Save first. A model that closed
    // just before this one may still be saving the town this one never
    // got to open, so the next model must wait for both.
    override fun onCleared() {
        feedback.close()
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

