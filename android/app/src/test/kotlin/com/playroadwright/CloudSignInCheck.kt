package com.playroadwright

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import com.playroadwright.cloud.CloudLifecycle
import com.playroadwright.cloud.GoogleBrowser
import com.playroadwright.game.cloud.GoogleLogin
import java.security.MessageDigest
import java.time.Duration
import java.util.Base64
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Shadows.shadowOf

// The rules of Google sign-in on the phone: only a redirect that an
// attempt waits for signs in, each verifier is used once, an attempt
// outlives the app in its saved state, and coming back from the browser
// with no redirect ends the attempt quietly. A made-up server answers for
// Supabase, so no test needs an account or a network.
class CloudSignInCheck : Pictures() {
    @Test fun redirectWithNoAttempt() = app {
        val verifiers = serve()
        model.browser.redirected(REDIRECT, model.cloud, session)
        GoogleBrowser().redirected(REDIRECT, model.cloud, session)
        Picture.frames(Duration.ofMillis(100))
        assertTrue(verifiers.isEmpty() && model.cloud.user == null && !model.cloud.busy)
        assertNull(model.cloud.notice)
    }

    @Test fun redirectSignsInOnce() = app {
        val verifiers = serve()
        val challenge = openBrowser()
        model.browser.redirected(REDIRECT, model.cloud, session)
        Picture.run("the sign-in") { model.cloud.user != null && !model.cloud.busy }
        assertEquals(listOf(challenge), verifiers.map(::challenge))
        // The same address again finds no attempt, even signed out.
        model.cloud.signOut()
        model.browser.redirected(REDIRECT, model.cloud, session)
        Picture.frames(Duration.ofMillis(100))
        assertEquals(1, verifiers.size)
    }

    // Coming back without a redirect drops the attempt. Android may also
    // have closed the app while the browser was open: the redirect then
    // finds the attempt in the saved state, and uses it once.
    @Test fun attemptOutlivesTheApp() = app {
        val verifiers = serve()
        val challenge = openBrowser()
        val state = model.browser.saved()
        model.browser.returned()
        Picture.run("the cancelled sign-in") { !model.cloud.busy }
        assertTrue(model.cloud.user == null && model.cloud.notice == null)
        model.browser.redirected(REDIRECT, model.cloud, session)
        Picture.frames(Duration.ofMillis(100))
        assertTrue(verifiers.isEmpty())
        val restored = GoogleBrowser().apply { restore(state) }
        restored.redirected(REDIRECT, model.cloud, session)
        Picture.run("the sign-in") { model.cloud.user != null && !model.cloud.busy }
        model.cloud.signOut()
        restored.redirected(REDIRECT, model.cloud, session)
        Picture.frames(Duration.ofMillis(100))
        assertEquals(listOf(challenge), verifiers.map(::challenge))
    }

    // A turn of the phone brings back the intent that started the app. A
    // restored activity must not take it for a new redirect.
    @Test fun restoredActivityIgnoresItsStartIntent() = app {
        val verifiers = serve()
        openBrowser()
        activity.intent = Intent(Intent.ACTION_VIEW, Uri.parse(REDIRECT))
        activity.savedStateRegistry.unregisterSavedStateProvider("google-sign-in")
        val lifecycle = CloudLifecycle(activity, model, Bundle())
        Picture.frames(Duration.ofMillis(100))
        assertTrue(verifiers.isEmpty() && model.cloud.busy)
        lifecycle.onDestroy(activity)
        model.browser.returned()
        Picture.run("the cancelled sign-in") { !model.cloud.busy }
    }

    // Answer for Supabase with an empty account, and list the verifier of
    // each code exchange.
    private fun Picture.serve(): List<String> {
        val town = activity.assets.open("River.json").use { it.readBytes() }
        val server = CloudPictureServer(emptyList(), town)
        val verifiers = mutableListOf<String>()
        (activity.application as CloudTestApp).server = { request ->
            if (request.url.endsWith("grant_type=pkce")) {
                verifiers += checkNotNull(Regex("\"code_verifier\":\"([^\"]+)\"").find(request.body!!.decodeToString())).groupValues[1]
            }
            server.respond(request)
        }
        return verifiers
    }

    // Tap the Google button's action and wait for the browser. The
    // challenge the page was given.
    private fun Picture.openBrowser(): String {
        model.cloud.signIn(session, model.browser.newLogin()) { model.browser.authorize(activity, it) }
        val app = shadowOf(activity)
        Picture.run("the browser") { app.peekNextStartedActivity() != null }
        val tab = app.nextStartedActivity
        assertEquals(Intent.ACTION_VIEW, tab.action)
        assertTrue(tab.extras?.containsKey("android.support.customtabs.extra.SESSION") == true)
        assertEquals(GoogleLogin.CALLBACK, tab.data?.getQueryParameter("redirect_to"))
        return checkNotNull(tab.data?.getQueryParameter("code_challenge"))
    }

    private fun challenge(verifier: String): String =
        Base64.getUrlEncoder().withoutPadding().encodeToString(MessageDigest.getInstance("SHA-256").digest(verifier.encodeToByteArray()))

    private companion object {
        const val REDIRECT = GoogleLogin.CALLBACK + "?code=example"
    }
}
