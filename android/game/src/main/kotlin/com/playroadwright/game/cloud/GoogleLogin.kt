package com.playroadwright.game.cloud

import java.net.URLDecoder
import java.net.URLEncoder
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64

// One attempt to sign in with Google through Supabase, with PKCE. The
// browser opens `url`. Google returns to Supabase, which sends the
// browser to the app with a one-use code. Only this attempt's
// verifier can trade that code for a login.
class GoogleLogin(val verifier: String = newVerifier(), scheme: String = SCHEME) {
    private val callback = "$scheme://auth/callback"

    val url: String
        get() {
            val hash = MessageDigest.getInstance("SHA-256").digest(verifier.encodeToByteArray())
            val query = listOf(
                "provider" to "google",
                "redirect_to" to callback,
                "code_challenge" to base64Url(hash),
                "code_challenge_method" to "s256",
            ).joinToString("&") { (name, value) -> name + "=" + URLEncoder.encode(value, "UTF-8") }
            return Supabase.ROOT + "auth/v1/authorize?" + query
        }

    // The code in the address the browser came back to, or null when it
    // is not the callback, holds an error, or holds no single code.
    fun code(url: String): String? {
        if ('#' in url) return null
        val parts = url.split('?', limit = 2)
        if (parts[0] != callback) return null
        val items = parts.getOrNull(1)?.split('&')?.filter { it.isNotEmpty() }?.map { item ->
            val pair = item.split('=', limit = 2)
            decode(pair[0]) to pair.getOrNull(1)?.let(::decode)
        }.orEmpty()
        if (items.any { it.first == "error" }) return null
        val code = items.filter { it.first == "code" }.singleOrNull()?.second
        return code?.takeIf { it.isNotEmpty() }
    }

    companion object {
        const val SCHEME = "com.playroadwright.dev"
        const val CALLBACK = "$SCHEME://auth/callback"

        private val random = SecureRandom()

        private fun newVerifier() = base64Url(ByteArray(32).also(random::nextBytes))

        private fun base64Url(data: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(data)

        private fun decode(text: String): String = URLDecoder.decode(text, "UTF-8")
    }
}

// Where the login is kept between launches. The app keeps it in a file
// sealed with a key that never leaves the phone. `read` answers null when
// nobody is signed in, and throws `ReadError` when the phone cannot keep
// a login at all. `write` with null forgets it.
class LoginStore(val read: () -> Login?, val write: (Login?) -> Unit) {
    class ReadError : Exception("This device can’t keep a login safe")
}
