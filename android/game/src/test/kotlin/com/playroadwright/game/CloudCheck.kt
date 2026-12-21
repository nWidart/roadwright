package com.playroadwright.game

import com.playroadwright.game.cloud.CloudGame
import com.playroadwright.game.cloud.CloudRequest
import com.playroadwright.game.cloud.CloudResponse
import com.playroadwright.game.cloud.CloudSaves
import com.playroadwright.game.cloud.GoogleLogin
import com.playroadwright.game.cloud.Login
import com.playroadwright.game.cloud.LoginStore
import com.playroadwright.game.cloud.Supabase
import com.playroadwright.game.cloud.lower
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownStore
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URI
import java.net.URLDecoder
import java.security.MessageDigest
import java.util.Base64
import java.util.UUID
import kotlin.concurrent.thread
import kotlin.coroutines.cancellation.CancellationException
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import uniffi.roadwright_native.saveVersion

// A session whose saves back up through `cloud`.
internal fun Checking.session(store: TownStore, cloud: CloudSaves) = session(store).also { it.cloud = cloud }

// Cloud saves that talk to a fake server and keep the login in `credentials`.
internal fun Checking.cloud(credentials: LoginStore, server: () -> CloudServer) =
    CloudSaves(Supabase { server().respond(it) }, credentials, this, "Android check")

// A login kept nowhere, as the Swift checks keep theirs.
internal val forgetful = LoginStore({ null }, {})

// Wait for the queue, then the cloud, then what the cloud queued.
internal suspend fun Session.settle(cloud: CloudSaves) {
    waitForInput()
    cloud.waitForSync()
    waitForInput()
    assertNull(error)
}

// Ports ios/CloudCheck.swift: the login at launch, the backup queue on
// disk, the sign-in address and the sync against a fake server. The
// cloud half of ios/CameraSaveCheck.swift is here too.
class CloudCheck {
    @Test
    fun checkCloud() = checking {
        val store = TownStore(root)
        // Android has no locked keychain: a login file opens whenever the
        // app runs. A damaged file stands in for the Swift check's empty data.
        val reads = listOf<() -> Login?>({ null }, { throw LoginStore.ReadError() }, { error("Damaged") })
        for ((case, read) in reads.withIndex()) {
            val cloud = CloudSaves(Supabase(), LoginStore(read) { error("Startup must not write credentials") }, this, "")
            cloud.start(session(store, cloud))
            assertNull(cloud.user)
            assertEquals(case == 0, cloud.notice == null)
            assertEquals(case != 1, cloud.canSignIn)
            if (case == 1) assertTrue(cloud.notice!!.contains("Google sign-in is unavailable"))
        }
        val alice = UUID.randomUUID()
        val bob = UUID.randomUUID()
        val old = store.add(river)
        val fresh = store.create(StartMap.Classic(ClassicMap.HAMLET), "Rivière", alice)
        val initial = store.slots()
        assertNull(initial[1].backup)
        val first = initial[0]
        assertTrue(first.pending(alice) && !first.pending(bob))
        val upload = store.upload(first, alice, "Android check")!!
        assertTrue(upload.details.title == "Rivière" && upload.details.format == saveVersion())
        assertNull(store.upload(first, bob, "Android check"))
        assertNotEquals(fresh.id.lower, upload.details.revision)
        // An edit, a relink or a stopped backup invalidates an in-flight receipt.
        val edited = store.rename(fresh, "East")
        store.confirm(first)
        val next = store.slots()[0]
        assertTrue(next.pending(alice) && next.revision != first.revision)
        assertNull(store.upload(first, alice, "Android check"))
        store.confirm(next)
        store.save(edited)
        val current = store.slots()[0]
        assertFalse(current.pending(alice))
        store.setBackup(current.id, bob, enabled = false)
        assertEquals(current.backup, store.slots()[0].backup)
        store.setBackup(current.id, alice, enabled = false)
        store.confirm(next)
        assertNull(store.slots()[0].backup)
        assertEquals("East", store.resume()?.name)
        store.setBackup(old.id, alice, enabled = true)
        assertTrue(store.slots()[1].pending(alice))
        assertContentEquals(river, store.raw(old.id))
        val restored = store.add(upload.body)
        assertTrue(restored.id != fresh.id && restored.name == "Rivière")
        assertNull(store.slots()[0].backup)

        val production = GoogleLogin(scheme = "com.playroadwright.android")
        val callback = "com.playroadwright.android://auth/callback"
        assertTrue(URLDecoder.decode(production.url, "UTF-8").contains("redirect_to=$callback&"))
        assertEquals("ok", production.code("$callback?code=ok"))
        assertNull(production.code(GoogleLogin.CALLBACK + "?code=ok"))
        val login = GoogleLogin()
        assertNull(login.code("$callback?code=ok"))
        assertTrue(login.url.startsWith(Supabase.ROOT + "auth/v1/authorize?"))
        val query = URI(login.url).rawQuery.split("&").map {
            val (name, value) = it.split("=")
            name to URLDecoder.decode(value, "UTF-8")
        }
        assertTrue(("redirect_to" to GoogleLogin.CALLBACK) in query)
        assertTrue(("code_challenge_method" to "s256") in query)
        // Not in the Swift check: the challenge is the hash of the verifier.
        val hash = MessageDigest.getInstance("SHA-256").digest(login.verifier.encodeToByteArray())
        assertTrue(("code_challenge" to Base64.getUrlEncoder().withoutPadding().encodeToString(hash)) in query)
        assertTrue(("provider" to "google") in query)
        assertFalse(login.url.contains(login.verifier))
        assertNotEquals(GoogleLogin().verifier, login.verifier)
        assertEquals("ok", login.code(GoogleLogin.CALLBACK + "?code=ok"))
        for (invalid in listOf(
            "https://example.com/?code=ok", "com.playroadwright.dev://auth/other?code=a",
            GoogleLogin.CALLBACK + "?error=denied&code=ok", GoogleLogin.CALLBACK + "?code=",
            // Not in the Swift check: two codes, or none.
            GoogleLogin.CALLBACK + "?code=a&code=b", GoogleLogin.CALLBACK,
        )) {
            assertNull(login.code(invalid))
        }
    }

    @Test
    fun checkSync() = checking {
        val store = TownStore(root)
        val server = CloudServer()
        val old = store.add(river)
        var token: Login? = null
        val credentials = LoginStore({ token }, { token = it })
        val cloud = cloud(credentials) { server }
        val session = session(store, cloud)
        suspend fun settle() = session.settle(cloud)
        session.load(Source.Resume)
        settle()
        cloud.signIn(session) { throw CancellationException() }
        settle()
        assertTrue(cloud.user == null && cloud.notice == null)
        cloud.signIn(session) { "example" }
        settle()
        assertTrue(token?.refreshToken == "rotated" && cloud.history.isEmpty())
        assertNull(session.slots[0].backup)
        server.interruptNextUpload()
        session.setBackup(old.id, enabled = true)
        settle()
        assertTrue(cloud.notice != null && session.slots[0].pending(server.owner))
        cloud.sync(session)
        settle()
        assertTrue(server.uploadCount() == 1 && cloud.history.size == 1)
        assertTrue(cloud.notice == null && !session.slots[0].pending(server.owner))
        session.load(Source.New(StartMap.Classic(ClassicMap.RIVER), "West"))
        settle()
        for (name in listOf("North", "South", "East")) {
            session.rename(name)
            settle()
        }
        val rows = cloud.history
        assertTrue(rows.size == 4 && rows.take(3).map { it.details.title } == listOf("East", "South", "North"))
        assertNotEquals(rows[0].details.id, rows[3].details.id)
        val games = CloudGame.group(rows)
        assertTrue(games.size == 2 && games[0].latest == rows[0])
        assertEquals(listOf(rows[1], rows[2]), games[0].earlier)
        assertTrue(games[1].earlier.isEmpty())
        val slots = session.slots
        cloud.restore(rows[1], session) { error("Left the library") }
        assertEquals(rows[1].path, cloud.downloading)
        cloud.cancelRestore()
        settle()
        assertTrue(session.slots == slots && !session.playing && cloud.downloading == null)
        server.failNextDownload()
        cloud.restore(rows[0], session) { error("Failed download") }
        settle()
        assertTrue(cloud.notice != null && cloud.downloading == null && session.slots == slots)
        // The Swift check also opens the menu here, which the app keeps.
        session.play(Playback.Speed.FASTEST)
        cloud.restore(games[0].earlier[0], session) {}
        settle()
        assertTrue(session.playing && session.speed == Playback.Speed.NORMAL)
        assertTrue(cloud.downloading == null && !session.loading)
        assertTrue(session.slots.first().title == "South" && session.slots.first().backup == null)
        assertTrue(session.slots.drop(1) == slots && cloud.history.size == 4)
        session.playing = false
        session.load(Source.Restore("damaged".encodeToByteArray()))
        session.waitForInput()
        assertTrue(session.error != null && !session.playing && session.slots.first().title == "South")
        session.error = null
        // Pending work on this phone remains tied to the account that created it.
        server.interruptNextUpload()
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Pending"))
        settle()
        assertTrue(session.slots[0].pending(server.owner))
        cloud.signOut()
        assertTrue(cloud.user == null && token == null && cloud.history.isEmpty())
        val otherServer = CloudServer()
        val other = cloud(credentials) { otherServer }
        val reopened = session(store, other)
        reopened.load(Source.Resume)
        reopened.waitForInput()
        other.signIn(reopened) { "example" }
        other.waitForSync()
        assertTrue(otherServer.uploadCount() == 0 && other.history.isEmpty())
        assertTrue(reopened.slots[0].pending(server.owner))
        assertEquals(4, store.slots().size)
    }

    // The cloud half of ios/CameraSaveCheck.swift: a camera save or a
    // checkpoint waits to upload, and an explicit save syncs at once.
    @Test
    fun checkCameraSaves() = checking {
        val store = TownStore(root)
        val server = CloudServer()
        var account = server
        val cloud = cloud(forgetful) { account }
        val session = session(store, cloud)
        suspend fun settle() {
            session.settle(cloud)
            assertNull(cloud.notice)
        }
        val town = store.add(river, server.owner)
        session.load(Source.Resume)
        settle()
        cloud.signIn(session) { "example" }
        settle()
        val original = session.slots[0]
        val first = Camera(70.0, 80.0, 2.0)
        val second = Camera(120.0, 100.0, 3.0)
        fun move(view: Camera) {
            session.camera = view
            session.saveCamera()
        }

        // A burst leaves the input queue free. The first deadline still saves the last view.
        move(first)
        val pending = session.cameraSave
        session.cancelTouch()
        settle()
        assertTrue(!session.saved && session.slots[0] == original)
        move(second)
        assertTrue(pending != null && session.cameraSave === pending)
        pending.join()
        settle()
        assertTrue(session.saved && session.slots[0].pending(server.owner))
        assertEquals(second, store.resume()?.camera)
        assertEquals(1, server.uploadCount())

        // Explicit and background saves still flush and sync immediately.
        session.save()
        settle()
        assertTrue(server.uploadCount() == 2 && !session.slots[0].pending(server.owner))

        // A view saved after signing out stays with the account that made it.
        move(first)
        cloud.signOut()
        account = CloudServer()
        cloud.signIn(session) { "example" }
        settle()
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Other"))
        settle()
        val old = Town.open(town.id, store.raw(town.id))
        assertTrue(old.camera == first && session.slots[1].pending(server.owner))
        assertEquals(listOf("Other"), cloud.history.map { it.details.title })

        // The regular checkpoint absorbs the pending view without forcing a sync.
        session.play(Playback.Speed.FASTEST)
        session.play { deadline ->
            if (session.status?.tick == 99uL) move(second)
            if (session.status?.tick == 100uL) throw CancellationException()
            deadline
        }
        session.playing = false
        settle()
        val checkpoint = store.resume()!!
        assertTrue(checkpoint.camera == second && checkpoint.game.advance(0u).tick == 100uL)
        assertTrue(session.saved && session.cameraSave == null && session.slots[0].pending(account.owner))
        assertNotNull(cloud.user)
    }

    // Not in the Swift checks: no restore, download, retry, expired login
    // or sign-out writes over a town on this device or deletes one.
    @Test
    fun `the cloud never overwrites or deletes a town on this device`() = checking {
        val store = TownStore(root)
        val server = CloudServer()
        var expired = false
        val cloud = CloudSaves(
            Supabase { if (expired) CloudResponse(401, ByteArray(0)) else server.respond(it) }, forgetful, this, "Android check")
        val session = session(store, cloud)
        suspend fun settle() = session.settle(cloud)
        session.load(Source.Import(river))
        settle()
        cloud.signIn(session) { "example" }
        settle()
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Backed up"))
        settle()
        session.setBackup(session.slots[1].id, enabled = true)
        settle()
        assertEquals(2, cloud.history.size)
        // Every file on the device, by slot, with what each holds.
        fun files() = store.slots().associate { it.id to store.raw(it.id).toList() }
        val before = files()

        // A failed upload and its retry.
        server.interruptNextUpload()
        session.rename("Renamed")
        settle()
        assertNotNull(cloud.notice)
        val renamed = files()
        assertEquals(before.keys, renamed.keys)
        cloud.sync(session)
        settle()
        assertEquals(renamed, files())

        // A failed download, a download left behind and a download that opens.
        server.failNextDownload()
        cloud.restore(cloud.history[0], session) { error("Failed download") }
        settle()
        cloud.restore(cloud.history[0], session) { error("Left the library") }
        cloud.cancelRestore()
        settle()
        assertEquals(renamed, files())
        cloud.restore(cloud.history.last(), session) {}
        settle()
        session.playing = false
        val restored = files()
        assertEquals(renamed.keys + session.slots[0].id, restored.keys)
        assertEquals(renamed, restored - session.slots[0].id)

        // A sign-in the server refuses, and a login that expires during a
        // sync, sign out and keep every town. Saving the open town only
        // writes that town.
        cloud.signOut()
        expired = true
        cloud.signIn(session) { "example" }
        settle()
        assertTrue(cloud.user == null && cloud.notice != null)
        expired = false
        cloud.signIn(session) { "example" }
        settle()
        expired = true
        session.save()
        settle()
        assertTrue(cloud.user == null && cloud.notice == "Sign in again to continue backing up your towns.")
        val open = session.slots[0].id
        assertEquals(restored - open, files() - open)
        expired = false
        cloud.signIn(session) { "example" }
        settle()
        cloud.signOut()
        assertEquals(restored - open, files() - open)
        assertEquals(restored.keys, session.slots.map { it.id }.toSet())
    }

    // Supabase rotates the refresh token as it answers. A refresh that the
    // app cancels after that answer, as when it closes, must still keep
    // the new login, or the next launch signs the player out. A sign-out
    // during the refresh keeps no login at all.
    @Test
    fun `a cancelled refresh keeps the rotated login`() = checking {
        val store = TownStore(root)
        for (signOut in listOf(false, true)) {
            val server = CloudServer()
            var token: Login? = null
            val parent = Job()
            val jobs = CoroutineScope(coroutineContext + parent)
            lateinit var cloud: CloudSaves
            val api = Supabase { request ->
                val response = server.respond(request)
                if (request.url.endsWith("grant_type=refresh_token")) {
                    if (signOut) cloud.signOut() else jobs.cancel()
                }
                response
            }
            cloud = CloudSaves(api, LoginStore({ token }, { token = it }), jobs, "Android check")
            val session = session(store, cloud)
            cloud.signIn(session) { "example" }
            while (parent.children.any()) parent.children.toList().joinAll()
            if (signOut) assertNull(token) else assertEquals("rotated", token?.refreshToken)
        }
    }

    // An app that closes during a refresh may still write the new login
    // after the player opened the app again, even twice. Every new app
    // reads the login only once that refresh ends, so a sign-out there
    // sticks, and the old refresh token goes to the server only once.
    @Test
    fun `new apps wait for the refresh of an app that closed`() = holding { held ->
        val store = TownStore(root)
        val old = held.closedDuringRefresh(this, store)
        // Opened again, and closed again before the refresh ends.
        val second = CoroutineScope(coroutineContext + Job())
        val brief = held.cloud(second)
        brief.start(session(store, brief))
        assertTrue(brief.user == null && brief.busy)
        second.cancel()
        val fresh = held.cloud(this)
        fresh.start(session(store, fresh))
        assertTrue(fresh.user == null && fresh.busy)
        held.release.complete(Unit)
        while (fresh.busy) yield()
        assertEquals(held.server.owner, fresh.user?.id)
        fresh.signOut()
        assertTrue(old.user != null && held.token == null)
        assertEquals(1, held.refreshes)
    }

    // An app that is still closing may start a refresh as it saves, after
    // the next app was made. That app reads the login only once the closing
    // ends, and then waits for the refresh too, so the old refresh token
    // goes to the server only once and a sign-out sticks.
    @Test
    fun `a new app waits for an app that is still closing`() = holding { held ->
        val store = TownStore(root)
        held.token = Login.decode(
            """{"user":{"id":"${held.server.owner}"},"access_token":"old","refresh_token":"first","expires_at":0}""",
        )
        val old = held.cloud(this)
        val closingSession = session(store, old)
        old.start(closingSession)
        val closing = Job()
        val fresh = held.cloud(this)
        fresh.start(session(store, fresh), earlier = closing)
        // The old app's sync starts the refresh while the app closes.
        old.sync(closingSession)
        held.reached.await()
        closing.complete()
        yield()
        assertTrue(fresh.user == null && fresh.busy)
        held.release.complete(Unit)
        while (fresh.busy) yield()
        assertEquals(held.server.owner, fresh.user?.id)
        fresh.signOut()
        assertTrue(held.token == null && held.refreshes == 1)
    }

    // The saves made while a new app waits for that refresh find no
    // login. Once it reads the login, it sends them.
    @Test
    fun `a login read late sends the saves made meanwhile`() = holding { held ->
        val store = TownStore(root)
        store.create(StartMap.Classic(ClassicMap.HAMLET), "Rivière", held.server.owner)
        held.closedDuringRefresh(this, store)
        val fresh = held.cloud(this)
        val session = session(store, fresh)
        fresh.start(session)
        session.load(Source.Resume)
        session.waitForInput()
        assertTrue(session.slots[0].pending(held.server.owner))
        held.release.complete(Unit)
        while (fresh.busy) yield()
        session.settle(fresh)
        assertTrue(held.server.uploadCount() == 1 && !session.slots[0].pending(held.server.owner))
    }

    // A check with a refresh held on `release`. A failed check still ends
    // the refresh, which every later cloud of the process would wait for.
    private fun holding(body: suspend Checking.(HeldRefresh) -> Unit) = checking {
        val held = HeldRefresh(CloudServer())
        try {
            body(held)
        } finally {
            held.release.complete(Unit)
        }
    }

    // A server whose refresh waits for `release`, and one login file.
    private class HeldRefresh(val server: CloudServer) {
        var token: Login? = null
        val credentials = LoginStore({ token }, { token = it })
        var refreshes = 0
        val reached = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        val api = Supabase { request ->
            if (request.url.endsWith("grant_type=refresh_token")) {
                refreshes += 1
                reached.complete(Unit)
                release.await()
            }
            server.respond(request)
        }

        fun cloud(scope: CoroutineScope) = CloudSaves(api, credentials, scope, "Android check")

        // An app that signs in, starts the refresh and closes before it ends.
        suspend fun closedDuringRefresh(checking: Checking, store: TownStore): CloudSaves {
            val scope = CoroutineScope(checking.coroutineContext + Job())
            val cloud = cloud(scope)
            val session = checking.session(store, cloud)
            cloud.start(session)
            cloud.signIn(session) { "example" }
            reached.await()
            scope.cancel()
            return cloud
        }
    }

    // A download that ends while the app is away opens the town paused,
    // as iOS does: coming back must not start the traffic.
    @Test
    fun `a restore away from the screen leaves the town paused`() = checking {
        val store = TownStore(root)
        store.add(river)
        val server = CloudServer()
        val cloud = cloud(forgetful) { server }
        val session = session(store, cloud)
        suspend fun settle() = session.settle(cloud)
        session.load(Source.Resume)
        settle()
        cloud.signIn(session) { "example" }
        settle()
        session.setBackup(session.slots[0].id, enabled = true)
        settle()
        val backup = cloud.history.single()
        val count = session.slots.size
        cloud.restore(backup, session) {}
        session.sceneActive = false
        settle()
        assertTrue(!session.playing && session.slots.size == count + 1)
        session.sceneActive = true
        cloud.restore(backup, session) {}
        settle()
        assertTrue(session.playing && session.slots.size == count + 2)
        session.playing = false
    }

    // Cancelling a call that waits for the server's answer stops it at
    // once, not when the 45 s read timeout ends.
    @Test
    fun `a cancelled call stops waiting for the server`() = runBlocking {
        ServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { listener ->
            val accepted = CompletableDeferred<Socket>()
            thread { accepted.complete(listener.accept()) }
            val url = "http://127.0.0.1:${listener.localPort}/"
            val call = launch(Dispatchers.Default) { Supabase.http(CloudRequest(url, "GET", emptyMap(), null)) }
            val socket = withTimeout(5_000) { accepted.await() }
            // Let the call reach the read of the answer.
            delay(300)
            try {
                withTimeout(5_000) { call.cancelAndJoin() }
            } finally {
                socket.close()
            }
        }
    }
}
