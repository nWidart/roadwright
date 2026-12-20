package com.playroadwright

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import com.playroadwright.game.Login
import com.playroadwright.game.LoginStore
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

// The Google login, kept in `file` and sealed with an AES key that lives
// in the Android Keystore and never leaves this phone. The file sits in
// the app's folder that Android never backs up, and the backup rules name
// only towns. A copy of the file on another phone could not be opened.
fun keystoreLogins(file: File): LoginStore {
    fun keys() = try {
        KeyStore.getInstance(KEYSTORE).apply { load(null) }
    } catch (_: Exception) {
        throw LoginStore.ReadError()
    }
    return LoginStore(
        read = {
            val keys = keys()
            if (!file.exists()) {
                null
            } else {
                val key = keys.getKey(KEY, null) as? SecretKey ?: error("The login key is gone")
                val sealed = file.readBytes()
                val cipher = Cipher.getInstance(CIPHER)
                cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, sealed, 0, IV))
                Login.decode(cipher.doFinal(sealed, IV, sealed.size - IV).decodeToString())
            }
        },
        write = { login ->
            if (login == null) {
                if (file.exists() && !file.delete()) error("Couldn’t delete the login")
            } else {
                val keys = keys()
                val key = keys.getKey(KEY, null) as? SecretKey ?: newKey()
                val cipher = Cipher.getInstance(CIPHER)
                cipher.init(Cipher.ENCRYPT_MODE, key)
                check(cipher.iv.size == IV)
                val sealed = cipher.iv + cipher.doFinal(login.encode().encodeToByteArray())
                // Write beside the file, then move over it, so a login is
                // never half written.
                file.parentFile?.mkdirs()
                val draft = File(file.path + ".tmp")
                draft.writeBytes(sealed)
                if (!draft.renameTo(file)) {
                    draft.delete()
                    error("Couldn’t save the login")
                }
            }
        },
    )
}

private const val KEYSTORE = "AndroidKeyStore"
private const val KEY = "roadwright-login"
private const val CIPHER = "AES/GCM/NoPadding"
private const val IV = 12

private fun newKey(): SecretKey = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE).run {
    init(
        KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build())
    generateKey()
}
