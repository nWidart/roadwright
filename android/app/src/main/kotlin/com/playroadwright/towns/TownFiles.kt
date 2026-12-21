package com.playroadwright.towns

import android.content.ClipData
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.FileProvider
import androidx.lifecycle.viewModelScope
import com.playroadwright.PlayModel
import com.playroadwright.game.towns.Slot
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// What the town screens ask of Android: the system file picker to import
// a town, the file saver to export one, and the share sheet to send one
// to another app. Each export is the town file exactly as the app keeps
// it, so a town that will not open can still be recovered.
class TownFiles(
    val import: () -> Unit,
    // Save the town as a file, or send it to another app when `share`.
    val export: (slot: Slot, share: Boolean) -> Unit,
)

val LocalTownFiles = staticCompositionLocalOf<TownFiles> { error("Wrap the screen in TownFiles") }

// The kinds of file the picker offers. Files apps name a JSON file in
// more than one way.
private val townTypes = arrayOf("application/json", "text/plain", "application/octet-stream")

// Keeps the picker and the saver for as long as the activity shows, and
// hands them to the screens inside. A turn of the phone while one is
// open still brings its answer here.
@Composable
fun TownFiles(model: PlayModel, content: @Composable () -> Unit) {
    val session = model.session
    val context = LocalContext.current
    // The export on its way: the name of the file, and whether it goes to
    // the share sheet. `saving` is true while the saver is open.
    var waiting by rememberSaveable { mutableStateOf<Pair<String, Boolean>?>(null) }
    var saving by rememberSaveable { mutableStateOf(false) }
    // The picker reads the file as a file sent from another app is read,
    // with the same limits.
    val picker = rememberLauncherForActivityResult(OpenDocument()) { file -> file?.let(model::open) }
    val saver = rememberLauncherForActivityResult(CreateDocument("application/json")) { file ->
        val data = session.document
        session.document = null
        waiting = null
        saving = false
        if (file == null || data == null) return@rememberLauncherForActivityResult
        val resolver = context.applicationContext.contentResolver
        model.viewModelScope.launch {
            try {
                withContext(Dispatchers.IO) {
                    resolver.openOutputStream(file, "wt")?.use { it.write(data) } ?: error("The file could not be written.")
                }
            } catch (failure: Exception) {
                session.error = failure.message ?: failure.toString()
            }
        }
    }
    // The session reads the town file in its queue. Hand it on once it is there.
    LaunchedEffect(session.document, waiting) {
        val data = session.document ?: return@LaunchedEffect
        val (name, share) = waiting ?: return@LaunchedEffect
        if (saving) return@LaunchedEffect
        if (!share) {
            saving = true
            saver.launch("$name.json")
            return@LaunchedEffect
        }
        session.document = null
        waiting = null
        val app = context.applicationContext
        try {
            val file = withContext(Dispatchers.IO) {
                // The provider clears the folder when the app starts. A
                // second town of the same name sent in this run takes the
                // place of the first.
                val folder = app.cacheDir.resolve(TownFileProvider.FOLDER).apply { mkdirs() }
                folder.resolve("$name.json").apply { writeBytes(data) }
            }
            val link = FileProvider.getUriForFile(app, "${app.packageName}.files", file)
            val intent = Intent(Intent.ACTION_SEND).setType("application/json").putExtra(Intent.EXTRA_STREAM, link)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            intent.clipData = ClipData.newRawUri(name, link)
            context.startActivity(Intent.createChooser(intent, name))
        } catch (failure: Exception) {
            session.error = failure.message ?: failure.toString()
        }
    }
    val files = remember(model) {
        TownFiles(
            import = { picker.launch(townTypes) },
            export = { slot, share ->
                waiting = slot.filename to share
                session.export(slot.id)
            },
        )
    }
    CompositionLocalProvider(LocalTownFiles provides files, content = content)
}
