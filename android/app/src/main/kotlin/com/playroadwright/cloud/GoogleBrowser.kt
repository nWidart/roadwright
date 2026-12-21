package com.playroadwright.cloud

import android.app.Application
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.core.net.toUri
import androidx.core.os.bundleOf
import androidx.core.util.Consumer
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import com.playroadwright.PlayModel
import com.playroadwright.game.Session
import com.playroadwright.game.cloud.CloudError
import com.playroadwright.game.cloud.CloudRequest
import com.playroadwright.game.cloud.CloudResponse
import com.playroadwright.game.cloud.CloudSaves
import com.playroadwright.game.cloud.GoogleLogin
import com.playroadwright.game.cloud.Supabase
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope

// The cloud saves of this phone: the login sealed in the app's own files,
// and the version of the app in each upload. The session backs up through
// them from the first town it opens. The login is read once the model
// that closed last has saved, as the town is, and once any refresh it
// started has ended.
fun phoneCloud(app: Application, session: Session, scope: CoroutineScope): CloudSaves {
    val version = try {
        app.packageManager.getPackageInfo(app.packageName, 0).versionName
    } catch (_: PackageManager.NameNotFoundException) {
        null
    }
    val logins = keystoreLogins(app.noBackupFilesDir.resolve("google-login"))
    val api = (app as? CloudNetwork)?.let { Supabase(it::send) } ?: Supabase()
    return CloudSaves(api, logins, scope, "Android ${version ?: "dev"}").also {
        session.cloud = it
        it.start(session, earlier = PlayModel.closing)
    }
}

// An application that answers for Supabase itself, as the tests' one does,
// so that no test needs an account or a network. The app's own does not.
interface CloudNetwork {
    suspend fun send(request: CloudRequest): CloudResponse
}

// Google sign-in in a Custom Tab. The view model keeps it, so a turn of
// the phone keeps the attempt. Android may close the app while the
// browser is open. The attempt's one-use verifier then waits in the
// activity's saved state, and the redirect finishes the sign-in.
class GoogleBrowser(private val scheme: String = GoogleLogin.SCHEME) {
    fun newLogin() = GoogleLogin(scheme = scheme)

    private var attempt: GoogleLogin? = null
    private var waiting: CompletableDeferred<String>? = null

    // Open the sign-in page over the app and wait for its redirect.
    suspend fun authorize(context: Context, login: GoogleLogin): String {
        val answer = CompletableDeferred<String>()
        attempt = login
        waiting = answer
        try {
            context.startActivity(customTab(login.url))
            return answer.await()
        } finally {
            if (waiting === answer) {
                waiting = null
                attempt = null
            }
        }
    }

    // The browser came back to the app. An address with no attempt
    // waiting for it is not ours to use.
    fun redirected(url: String, cloud: CloudSaves, session: Session) {
        val login = attempt ?: return
        attempt = null
        val code = login.code(url)
        val answer = waiting
        when {
            answer == null -> cloud.signIn(session, login) { code ?: throw CloudError(CloudError.Reason.LOGIN) }
            code == null -> answer.completeExceptionally(CloudError(CloudError.Reason.LOGIN))
            else -> answer.complete(code)
        }
    }

    // The app shows again. With no redirect first, the player left the
    // browser: drop the attempt quietly, as iOS does when the sheet closes.
    fun returned() {
        attempt = null
        waiting?.cancel()
        waiting = null
    }

    fun saved(): Bundle = bundleOf(VERIFIER to attempt?.verifier)

    fun restore(state: Bundle) {
        if (attempt == null) attempt = state.getString(VERIFIER)?.let { GoogleLogin(it, scheme) }
    }

    private companion object {
        const val VERIFIER = "verifier"

        // The Custom Tabs protocol without its library: a session extra,
        // even an empty one, asks the browser for a tab over the app. A
        // browser without Custom Tabs opens the page as usual.
        fun customTab(url: String) = Intent(Intent.ACTION_VIEW, url.toUri())
            .putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
    }
}

// What the cloud does as the app comes and goes, as on iOS: sync when the
// app shows again and whenever a network comes back, keep the current
// town when the app leaves during a download, open a download that ends
// while the app is away paused, and take the browser's redirect. Add one
// to each activity's lifecycle in onCreate.
class CloudLifecycle(
    private val activity: ComponentActivity,
    private val model: PlayModel,
    saved: Bundle?,
) : DefaultLifecycleObserver {
    private val main = Handler(Looper.getMainLooper())
    private val connectivity = activity.getSystemService(ConnectivityManager::class.java)
    private val network = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            main.post { model.cloud.sync(model.session) }
        }
    }
    private val redirects = Consumer<Intent> { redirected(it) }

    init {
        val state = activity.savedStateRegistry
        state.consumeRestoredStateForKey(STATE)?.let(model.browser::restore)
        state.registerSavedStateProvider(STATE, model.browser::saved)
        activity.addOnNewIntentListener(redirects)
        // A redirect that started the app afresh finds no attempt.
        if (saved == null) redirected(activity.intent)
    }

    private fun redirected(intent: Intent?) {
        val url = intent?.data?.takeIf { intent.action == Intent.ACTION_VIEW } ?: return
        if (url.scheme == activity.packageName) model.browser.redirected(url.toString(), model.cloud, model.session)
    }

    // Android tells of the network there is now at once, so this syncs on
    // the way back too.
    override fun onStart(owner: LifecycleOwner) {
        model.session.sceneActive = true
        connectivity.registerDefaultNetworkCallback(network)
    }

    override fun onResume(owner: LifecycleOwner) = model.browser.returned()

    override fun onStop(owner: LifecycleOwner) {
        connectivity.unregisterNetworkCallback(network)
        if (activity.isChangingConfigurations) return
        model.session.sceneActive = false
        model.cloud.cancelRestore()
    }

    override fun onDestroy(owner: LifecycleOwner) = activity.removeOnNewIntentListener(redirects)

    private companion object {
        const val STATE = "google-sign-in"
    }
}
