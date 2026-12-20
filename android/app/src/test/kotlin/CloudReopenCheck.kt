package com.playroadwright

import com.playroadwright.game.CloudSaves
import com.playroadwright.game.Login
import com.playroadwright.game.Session
import com.playroadwright.game.TownStore
import java.lang.ref.WeakReference
import java.nio.file.Files
import java.time.Duration
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.RuntimeEnvironment

// The cloud as the app makes it for each model, through phoneCloud: a
// model that closed during a refresh, and the models opened after it.
class CloudReopenCheck : Pictures() {
    private val app = RuntimeEnvironment.getApplication() as CloudTestApp
    private val file = app.noBackupFilesDir.resolve("google-login")
    private val towns = Files.createTempDirectory("towns").toFile()
    // What the server's refresh waits for.
    private val release = CompletableDeferred<Unit>()

    private class Model(val scope: CoroutineScope, val session: Session, val cloud: CloudSaves)

    private fun open(): Model {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        val session = Session(TownStore(towns), scope)
        return Model(scope, session, phoneCloud(app, session, scope))
    }

    // End the refresh even when a check failed: every later cloud in the
    // process would wait for it. A cloud made now waits for it too. Then
    // run what the test left on the main thread, as `app` does after each
    // picture. Compose keeps one dispatcher for every test, and a task it
    // lost would stop the next app's state from ever reaching the screen.
    @After fun finish() {
        release.complete(Unit)
        val last = open()
        Picture.run("the refresh to end") { !last.cloud.busy }
        last.scope.cancel()
        Picture.frames(Duration.ofMillis(16))
    }

    // The player closes the app during a slow refresh, opens it, closes it
    // again at once and opens it a third time. The third model reads the
    // login once the refresh has ended, so its sign-out sticks.
    @Test fun twoQuickReopens() {
        val server = CloudPictureServer(emptyList(), ByteArray(0))
        keystoreLogins(file).write(Login.decode(
            """{"user":{"id":"${server.owner}"},"access_token":"old","refresh_token":"first","expires_at":0}""",
        ))
        var refreshes = 0
        app.server = { request ->
            if (request.url.endsWith("grant_type=refresh_token")) {
                refreshes += 1
                release.await()
            }
            server.respond(request)
        }
        val first = open()
        first.cloud.sync(first.session)
        Picture.run("the refresh") { refreshes == 1 }
        first.scope.cancel()
        val second = open()
        assertTrue(second.cloud.busy && second.cloud.user == null)
        second.scope.cancel()
        val third = open()
        assertTrue(third.cloud.busy && third.cloud.user == null)
        release.complete(Unit)
        Picture.run("the login") { !third.cloud.busy }
        assertEquals(server.owner, third.cloud.user?.id.toString())
        third.cloud.signOut()
        assertNull(keystoreLogins(file).read())
        assertEquals(1, refreshes)
        third.scope.cancel()
    }

    // A model that closed leaves nothing of its cloud behind while the app
    // waits in the background.
    @Test fun closedModelKeepsNoCloud() {
        val closed = openAndClose()
        Picture.run("the cloud to go") {
            System.gc()
            closed.get() == null
        }
    }

    // In a function of its own, so no local of the test holds the model.
    private fun openAndClose(): WeakReference<CloudSaves> {
        val model = open()
        model.session.cloud = null
        model.scope.cancel()
        return WeakReference(model.cloud)
    }
}
