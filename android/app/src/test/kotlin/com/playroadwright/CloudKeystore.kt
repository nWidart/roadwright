package com.playroadwright

import android.app.Application
import android.security.keystore.KeyGenParameterSpec
import com.playroadwright.cloud.CloudNetwork
import com.playroadwright.game.cloud.CloudRequest
import com.playroadwright.game.cloud.CloudResponse
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.security.Key
import java.security.KeyStoreSpi
import java.security.Provider
import java.security.SecureRandom
import java.security.Security
import java.security.cert.Certificate
import java.security.spec.AlgorithmParameterSpec
import java.util.Collections
import java.util.Date
import javax.crypto.KeyGeneratorSpi
import javax.crypto.SecretKey
import javax.crypto.spec.SecretKeySpec

// The app as every Robolectric test runs it. robolectric.properties names
// it. Robolectric has no Android Keystore, so the app's real login file
// could not be sealed and Towns would say that sign-in is unavailable:
// this app adds a keystore that keeps its keys in memory, for as long as
// the tests run. Its cloud calls reach `server`, or fail as offline.
class CloudTestApp : Application(), CloudNetwork {
    var server: (suspend (CloudRequest) -> CloudResponse)? = null

    override fun onCreate() {
        super.onCreate()
        if (Security.getProvider(KEYSTORE) == null) Security.addProvider(MemoryKeystore())
    }

    override suspend fun send(request: CloudRequest): CloudResponse =
        server?.invoke(request) ?: throw IOException("No network in the tests")
}

private const val KEYSTORE = "AndroidKeyStore"

private val keys: MutableMap<String, SecretKey> = Collections.synchronizedMap(mutableMapOf())

private class MemoryKeystore : Provider(KEYSTORE, 1.0, "Keys in memory, for Robolectric") {
    init {
        put("KeyStore.$KEYSTORE", CloudKeyStore::class.java.name)
        put("KeyGenerator.AES", CloudKeyGenerator::class.java.name)
    }
}

// Only the parts the app uses: secret keys by alias.
class CloudKeyStore : KeyStoreSpi() {
    override fun engineGetKey(alias: String, password: CharArray?): Key? = keys[alias]
    override fun engineGetCertificateChain(alias: String): Array<Certificate>? = null
    override fun engineGetCertificate(alias: String): Certificate? = null
    override fun engineGetCreationDate(alias: String): Date? = null
    override fun engineSetKeyEntry(alias: String, key: Key, password: CharArray?, chain: Array<out Certificate>?) {
        keys[alias] = key as SecretKey
    }
    override fun engineSetKeyEntry(alias: String, key: ByteArray, chain: Array<out Certificate>?) = unsupported()
    override fun engineSetCertificateEntry(alias: String, cert: Certificate) = unsupported()
    override fun engineDeleteEntry(alias: String) {
        keys.remove(alias)
    }
    override fun engineAliases() = Collections.enumeration(keys.keys.toList())
    override fun engineContainsAlias(alias: String) = alias in keys
    override fun engineSize() = keys.size
    override fun engineIsKeyEntry(alias: String) = alias in keys
    override fun engineIsCertificateEntry(alias: String) = false
    override fun engineGetCertificateAlias(cert: Certificate): String? = null
    override fun engineStore(stream: OutputStream?, password: CharArray?) = unsupported()
    override fun engineLoad(stream: InputStream?, password: CharArray?) {}

    private fun unsupported(): Nothing = throw UnsupportedOperationException()
}

// Makes an AES key and keeps it under the alias of its spec.
class CloudKeyGenerator : KeyGeneratorSpi() {
    private var alias: String? = null
    private var size = 256

    override fun engineInit(random: SecureRandom?) {}
    override fun engineInit(params: AlgorithmParameterSpec, random: SecureRandom?) {
        val spec = params as KeyGenParameterSpec
        alias = spec.keystoreAlias
        size = spec.keySize
    }
    override fun engineInit(keysize: Int, random: SecureRandom?) {
        size = keysize
    }
    override fun engineGenerateKey(): SecretKey {
        val key = SecretKeySpec(ByteArray(size / 8).also(SecureRandom()::nextBytes), "AES")
        alias?.let { keys[it] = key }
        return key
    }
}
