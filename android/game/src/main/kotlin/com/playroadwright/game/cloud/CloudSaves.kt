package com.playroadwright.game.cloud

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import kotlin.coroutines.cancellation.CancellationException
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Google sign-in and the backups of the towns on this device. Local edits
// never wait for the network. Only one job at a time may rotate the
// login, read the history, upload or download. Signing out cancels that
// job. Use it from the session's thread, as the session: its jobs run in
// `scope`. `build` names the app in each upload, such as "Android 0.1.0".
// Ported from the iOS CloudSaves. The app watches the network and calls
// `sync` when it comes back.
class CloudSaves(
    private val api: Supabase,
    private val credentials: LoginStore,
    private val scope: CoroutineScope,
    private val build: String,
) {
    var user by mutableStateOf<Login.User?>(null)
        private set
    var history by mutableStateOf(emptyList<CloudTown>())
        private set
    var busy by mutableStateOf(false)
        private set
    // The backup being downloaded, by its path.
    var downloading by mutableStateOf<String?>(null)
        private set
    var notice by mutableStateOf<String?>(null)
        private set
    var canSignIn by mutableStateOf(true)
        private set
    private var login: Login? = null
    private var job: Job? = null
    private var again = false
    private var started = false
    private var scheduled: Job? = null

    // Read the login kept from the last launch. An app that closed may
    // still write that login: `earlier` as it closes, and its refresh after
    // it closed. Read it once both end, and stay busy and signed out until
    // then. Otherwise a sign-out here could be undone, and the old refresh
    // token sent twice. The saves of `session` made meanwhile found no
    // login, so a login read late syncs them.
    fun start(session: Session, earlier: Job? = null) {
        if (started) return
        started = true
        if (earlier?.isActive != true && refreshing == null) return readLogin()
        busy = true
        scope.launch {
            earlier?.join()
            while (true) (refreshing ?: break).join()
            busy = false
            readLogin()
            if (login != null) sync(session)
        }
    }

    private fun readLogin() {
        try {
            login = credentials.read()
            user = login?.user
        } catch (_: LoginStore.ReadError) {
            canSignIn = false
            notice = "This device can’t keep a login safe. Google sign-in is unavailable. You can still save on this device."
        } catch (_: Exception) {
            notice = "Couldn’t load your Google session. Sign in again."
        }
    }

    // Sign in with the code that `authorize` brings back from the browser
    // for this attempt. It throws CancellationException when the player
    // closed the browser. A login after the app was closed during sign-in
    // passes the attempt it kept.
    fun signIn(
        session: Session,
        attempt: GoogleLogin = GoogleLogin(),
        authorize: suspend (GoogleLogin) -> String,
    ) {
        if (!canSignIn || user != null || busy) return
        busy = true
        notice = null
        job = scope.launch {
            try {
                val code = authorize(attempt)
                remember(api.exchange(attempt, code))
                busy = false
                sync(session)
            } catch (failure: Exception) {
                busy = false
                if (failure !is CancellationException) {
                    notice = "Couldn’t sign in. Try Google again. Your towns are still here."
                }
            }
        }
    }

    private suspend fun remember(new: Login) {
        currentCoroutineContext().ensureActive()
        credentials.write(new)
        login = new
        user = new.user
    }

    // Supabase rotates the refresh token as it answers, so once asked the
    // refresh runs to its end and keeps the new login, even when the app
    // closes meanwhile. A sign-out meanwhile keeps none.
    private suspend fun refresh(old: Login) = withContext(NonCancellable) {
        val job = coroutineContext.job
        refreshing = job
        try {
            val new = api.refresh(old)
            if (login !== old) return@withContext
            remember(new)
        } finally {
            if (refreshing === job) refreshing = null
        }
    }

    fun signOut() {
        try {
            credentials.write(null)
        } catch (_: Exception) {
            notice = "Couldn’t clear your login. Unlock the phone and try again."
            return
        }
        job?.cancel()
        scheduled?.cancel()
        scheduled = null
        again = false
        downloading = null
        busy = false
        login?.let { old -> scope.launch { runCatching { api.signOut(old) } } }
        login = null
        user = null
        notice = null
        history = emptyList()
    }

    // Group the frequent saves of a playing town: upload a minute later.
    fun schedule(session: Session) {
        val owner = user?.id ?: return
        if (scheduled != null || session.slots.none { it.pending(owner) }) return
        scheduled = scope.launch {
            delay(60.seconds)
            scheduled = null
            sync(session)
        }
    }

    // Read the history and upload every town that waits for this account.
    fun sync(session: Session) {
        if (login == null) return
        scheduled?.cancel()
        scheduled = null
        if (busy) {
            again = true
            return
        }
        run(session) { login ->
            fetchHistory(login)
            for (slot in session.slots.filter { it.pending(login.user.id) }) {
                try {
                    val town = session.upload(slot, login.user.id, build) ?: continue
                    val details = town.details
                    fun held() = history.any { it.details.id == details.id && it.details.revision == details.revision }
                    if (!held()) {
                        api.upload(town, login)
                        fetchHistory(login)
                    }
                    currentCoroutineContext().ensureActive()
                    if (!held()) {
                        throw CloudError(CloudError.Reason.UNAVAILABLE)
                    }
                    session.confirm(slot)
                    val paths = CloudTown.obsolete(history, details)
                    if (paths.isNotEmpty()) {
                        api.prune(paths, login)
                        currentCoroutineContext().ensureActive()
                        history = history.filter { it.path !in paths }
                    }
                } catch (failure: CloudError) {
                    if (failure.reason != CloudError.Reason.TOO_LARGE) throw failure
                    notice = "“${slot.title}” exceeds the 50 MiB cloud limit. Export it locally."
                }
            }
        }
    }

    private suspend fun fetchHistory(login: Login) {
        val rows = api.history(login)
        currentCoroutineContext().ensureActive()
        history = rows
    }

    // Leaving the cloud page while downloading must not replace a later game.
    fun cancelRestore() {
        downloading = null
    }

    // Download a backup and open it as a new town on this device. `loaded`
    // runs once it is on its way, to close the sheets.
    fun restore(town: CloudTown, session: Session, loaded: () -> Unit) {
        if (busy || session.loading || history.none { it.path == town.path }) return
        downloading = town.path
        run(session) { login ->
            val data = api.download(town, login)
            currentCoroutineContext().ensureActive()
            if (downloading != town.path) return@run
            session.load(Source.Restore(data))
            loaded()
        }
    }

    private fun run(session: Session, action: suspend (Login) -> Unit) {
        val login = login ?: return
        busy = true
        notice = null
        job = scope.launch {
            try {
                if (login.expiresAt <= System.currentTimeMillis() / 1000.0 + 90) refresh(login)
                ensureActive()
                val current = this@CloudSaves.login ?: return@launch
                action(current)
            } catch (failure: Exception) {
                if (!isActive) return@launch
                if ((failure as? CloudError)?.reason == CloudError.Reason.EXPIRED) {
                    signOut()
                    notice = "Sign in again to continue backing up your towns."
                    return@launch
                }
                notice = if (downloading == null) {
                    "Cloud saves unavailable. Your local towns are safe. Try Sync now when connected."
                } else {
                    "Couldn’t download this save. Check your connection and try again."
                }
                schedule(session)
            }
            if (!isActive) return@launch
            downloading = null
            busy = false
            if (again) {
                again = false
                sync(session)
            }
        }
    }

    suspend fun waitForSync() {
        while (busy) job?.join()
    }

    private companion object {
        // The refresh on its way in this process, by any CloudSaves. It
        // goes on after its app closes and may write a new login, so every
        // CloudSaves waits for it before it reads the login. Use it from
        // one thread, as the rest.
        var refreshing: Job? = null
    }
}
