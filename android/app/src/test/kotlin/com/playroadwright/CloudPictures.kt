package com.playroadwright

import android.content.Intent
import com.playroadwright.cloud.TownPage
import com.playroadwright.game.cloud.CloudRequest
import com.playroadwright.game.cloud.CloudResponse
import com.playroadwright.settings.showSettings
import com.playroadwright.towns.showTowns
import java.io.IOException
import java.net.URI
import java.util.Base64
import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

// Google sign-in and cloud saves. The app's own cloud talks to a server
// made up here, so no picture needs an account or a network. The login
// is sealed with the keystore of CloudKeystore.kt, as on a phone.
class CloudPictures : Pictures() {
    @Test fun cloudSignIn() = picture("cloud-sign-in") { towns() }

    @Test fun cloudSettings() = picture("cloud-settings") { cloudSettingsSheet() }

    @Test fun cloudTowns() = picture("cloud-towns") {
        signIn()
        towns()
    }

    @Test
    @Config(qualifiers = "+land")
    fun cloudTownsLandscape() = picture("cloud-towns-landscape") {
        signIn()
        towns()
    }

    // Upload links the town to the account. Offline, it waits on the device.
    @Test fun cloudUploadPending() = picture("cloud-upload-pending") {
        val server = signIn()
        towns()
        server.offline = true
        click("Upload River crossing")
        waitForCloud()
        assertTrue(session.slots[0].pending(model.cloud.user!!.id))
        assertNotNull(model.cloud.notice)
    }

    @Test fun cloudSaves() = picture("cloud-saves") {
        signIn(CloudPictureServer.backups)
        towns()
        click("Cloud saves")
        click("Earlier versions (2)")
    }

    @Test
    @Config(qualifiers = "+land")
    fun cloudSavesLandscape() = picture("cloud-saves-landscape") {
        signIn(CloudPictureServer.backups)
        towns()
        click("Cloud saves")
    }

    @Test fun cloudSavesEmpty() = picture("cloud-saves-empty") {
        signIn()
        showTowns(model, TownPage.CLOUD)
    }

    // Settings opens Towns on the cloud page.
    @Test fun cloudSettingsSignedIn() = picture("cloud-settings-signed-in") {
        signIn(CloudPictureServer.backups)
        cloudSettingsSheet()
    }

    // The largest font makes the settings taller than the screen. The
    // account and its buttons show once the sheet scrolls down.
    @Test
    @Config(fontScale = 2f)
    fun cloudSettingsLargestFont() = picture("cloud-settings-largest-font") {
        signIn()
        cloudSettingsSheet()
        assertOnScreen("Sign out")
    }

    // A turned phone at the largest font: the sheet scrolls down to the
    // account and its buttons.
    @Test
    @Config(qualifiers = "+land", fontScale = 2f)
    fun cloudSettingsLandscapeLargestFont() = picture("cloud-settings-landscape-largest-font") {
        signIn(CloudPictureServer.backups)
        showSettings(model)
        scrollTo("player@example.com")
        // The buttons end above the next section.
        scrollTo("This town")
        assertOnScreen("Sign out")
    }

    // Google Play requires a way to delete the account from the app.
    @Test fun cloudDeleteAccount() = app {
        signIn()
        cloudSettingsSheet()
        click("Delete account")
        assertOpened("https://playroadwright.com/delete-account/")
        assertNotNull(model.cloud.user)
    }

    // Google Play requires the policy in the app, signed in or not.
    @Test fun privacyPolicy() = app {
        cloudSettingsSheet()
        click("Privacy policy")
        assertOpened("https://playroadwright.com/privacy/")
    }

    @Test fun cloudSignOut() = picture("cloud-sign-out") {
        signIn()
        showSettings(model)
        scrollTo("Sign out")
        click("Sign out")
    }

    // Download & Play opens the backup as a new town, which plays, and
    // leaves every other town as it was.
    @Test fun cloudRestore() = app {
        signIn(CloudPictureServer.backups)
        val before = session.slots
        showTowns(model, TownPage.CLOUD)
        click("Download and play Harbour")
        waitForCloud()
        settle()
        assertNull(model.sheets.shown)
        // The new town takes the name in the file, as on iOS.
        assertTrue(session.slots[0].id !in before.map { it.id })
        assertEquals(before, session.slots.drop(1))
        assertTrue(session.playing)
        session.playing = false
        take("cloud-restored")
    }

    // Signing out keeps every town and shows the Google button again.
    @Test fun cloudSignedOut() = app {
        signIn()
        val before = session.slots
        showSettings(model)
        scrollTo("Sign out")
        click("Sign out")
        click("Sign out")
        assertNull(model.cloud.user)
        assertEquals(before, session.slots)
        find("Sign in with Google")
    }

    // Sign in to a made-up server with `backups` already on it.
    private fun Picture.signIn(backups: List<CloudPictureServer.Backup> = emptyList()): CloudPictureServer {
        val town = activity.assets.open("River.json").use { it.readBytes() }
        val server = CloudPictureServer(backups, town)
        (activity.application as CloudTestApp).server = server::respond
        model.cloud.signIn(session) { "example" }
        waitForCloud()
        settle()
        assertNotNull(model.cloud.user)
        return server
    }

    private fun Picture.waitForCloud() = Picture.run("the cloud") { !model.cloud.busy }

    private fun Picture.towns() {
        click("Menu")
        settle()
        // A turned phone shows three rows of the menu, so Saved games shows
        // only once the menu scrolls up.
        if (find("Saved games").second.boundsInRoot.isEmpty) drag(450f, 320f, 450f, 250f, steps = 30)
        click("Saved games")
    }

    // The settings sheet of the menu, scrolled to the end, where its cloud
    // section comes after the sound. Each drag goes up most of the screen.
    private fun Picture.cloudSettingsSheet() {
        showSettings(model)
        settle()
        val screen = activity.resources.configuration
        val x = screen.screenWidthDp / 2f
        repeat(4) { drag(x, screen.screenHeightDp * 0.8f, x, screen.screenHeightDp * 0.2f) }
        settle()
    }

    private fun Picture.assertOpened(url: String) {
        val page = shadowOf(activity).nextStartedActivity
        assertEquals(Intent.ACTION_VIEW, page.action)
        assertEquals(url, page.dataString)
    }

    // What shows `label` is on screen, not scrolled out of sight.
    private fun Picture.assertOnScreen(label: String) =
        assertFalse("\"$label\" is scrolled out of sight", find(label).second.boundsInRoot.isEmpty)
}

// A server with an account and a few backups, all of them `town`. It
// takes uploads until it goes offline.
class CloudPictureServer(backups: List<Backup>, private val town: ByteArray) {
    class Backup(val title: String, val people: Int, val savedAt: String, val id: String)

    val owner = UUID.randomUUID().toString()
    var offline = false
    private val rows = backups.map(::row).toMutableList()

    private fun row(backup: Backup) =
        """{"path":"$owner/${UUID.randomUUID()}.json","saved_at":"${backup.savedAt}","details":{"id":"${backup.id}",""" +
            """"revision":"${UUID.randomUUID()}","title":"${backup.title}","people":${backup.people},"format":1,"build":"Web"}}"""

    fun respond(request: CloudRequest): CloudResponse {
        if (offline) throw IOException("Offline")
        val path = URI(request.url).path
        val body = when {
            path == "/auth/v1/token" ->
                """{"user":{"id":"$owner","email":"player@example.com"},"access_token":"valid","refresh_token":"next",""" +
                    """"expires_at":${System.currentTimeMillis() / 1000 + 3600}}"""
            path == "/rest/v1/rpc/town_backups" -> rows.joinToString(",", "[", "]")
            request.method == "GET" -> return CloudResponse(200, town)
            path.startsWith("/storage/v1/object/towns/") && request.method == "POST" -> {
                val details = String(Base64.getDecoder().decode(request.headers.getValue("x-metadata")))
                rows.add(0, """{"path":"${path.removePrefix("/storage/v1/object/towns/")}","saved_at":"2026-12-20T10:00:00Z","details":$details}""")
                "{}"
            }
            else -> "{}"
        }
        return CloudResponse(200, body.encodeToByteArray())
    }

    companion object {
        // Two towns: Harbour with three revisions, newest first, and Mill.
        val backups = listOf(
            Backup("Harbour", 412, "2026-12-19T18:42:05.123+00:00", "a"),
            Backup("Harbour", 388, "2026-12-18T09:10:00+00:00", "a"),
            Backup("Old harbour", 301, "2026-12-15T21:03:44.5+00:00", "a"),
            Backup("Mill", 96, "2026-11-30T07:15:00+00:00", "b"),
        )
    }
}
