package com.playroadwright

import com.playroadwright.cloud.keystoreLogins
import com.playroadwright.game.cloud.Login
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

// The login file: what goes in comes back, nothing in it reads as text,
// and signing out deletes it. The keystore is the one of CloudKeystore.kt.
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class CloudKeystoreLogins {
    @Test fun sealedLogin() {
        val file = RuntimeEnvironment.getApplication().noBackupFilesDir.resolve("google-login")
        val logins = keystoreLogins(file)
        assertNull(logins.read())
        val login = Login.decode(
            """{"user":{"id":"8f2a1c3e-0b4d-4e5f-9a6b-7c8d9e0f1a2b","email":"player@example.com"},""" +
                """"access_token":"access-secret","refresh_token":"refresh-secret","expires_at":1234.5}""",
        )
        logins.write(login)
        assertEquals(login.encode(), logins.read()?.encode())
        val sealed = file.readBytes().toString(Charsets.ISO_8859_1)
        for (text in listOf("access-secret", "refresh-secret", "player@example.com", "8f2a1c3e")) {
            assertFalse(text, sealed.contains(text))
        }
        assertFalse(File(file.path + ".tmp").exists())
        logins.write(null)
        assertFalse(file.exists())
        assertNull(logins.read())
    }
}
