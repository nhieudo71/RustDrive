package com.rustdrive.core.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.rustdrive.core.network.TokenProvider
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.runBlocking
import java.nio.charset.StandardCharsets
import java.security.KeyStore
import java.util.concurrent.atomic.AtomicReference
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import javax.inject.Inject
import javax.inject.Singleton

private val Context.tokenDataStore: DataStore<Preferences> by preferencesDataStore(name = "rustdrive_secure_tokens")

/**
 * Encrypts and persists the revocable device bearer token using Android Keystore AES-256-GCM
 * backed by Jetpack DataStore Preferences (never plaintext SharedPreferences).
 */
@Singleton
class SecureTokenStore @Inject constructor(
    @ApplicationContext private val context: Context,
) : TokenProvider {

    private val cachedToken = AtomicReference<String?>(null)

    @Volatile
    private var loadedFromStore = false

    val hasTokenFlow: Flow<Boolean> = context.tokenDataStore.data.map { prefs ->
        !prefs[KEY_ENCRYPTED_TOKEN].isNullOrBlank()
    }

    override fun getTokenBlocking(): String? {
        if (loadedFromStore) {
            return cachedToken.get()
        }
        return runBlocking { getToken() }
    }

    override suspend fun getToken(): String? {
        if (loadedFromStore) {
            return cachedToken.get()
        }
        val prefs = context.tokenDataStore.data.first()
        val encoded = prefs[KEY_ENCRYPTED_TOKEN]
        val decrypted = encoded?.let { decrypt(it) }
        cachedToken.set(decrypted)
        loadedFromStore = true
        return decrypted
    }

    override suspend fun saveToken(token: String) {
        val trimmed = token.trim()
        val encrypted = encrypt(trimmed)
        context.tokenDataStore.edit { prefs ->
            prefs[KEY_ENCRYPTED_TOKEN] = encrypted
        }
        cachedToken.set(trimmed)
        loadedFromStore = true
    }

    override suspend fun clearToken() {
        context.tokenDataStore.edit { prefs ->
            prefs.remove(KEY_ENCRYPTED_TOKEN)
        }
        cachedToken.set(null)
        loadedFromStore = true
    }

    override suspend fun hasToken(): Boolean = !getToken().isNullOrBlank()

    private fun getOrCreateKey(): SecretKey {
        val keyStore = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
        val existing = keyStore.getKey(KEY_ALIAS, null) as? SecretKey
        if (existing != null) return existing

        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }

    private fun encrypt(plaintext: String): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val iv = cipher.iv
        val ciphertext = cipher.doFinal(plaintext.toByteArray(StandardCharsets.UTF_8))
        val combined = ByteArray(1 + iv.size + ciphertext.size)
        combined[0] = iv.size.toByte()
        System.arraycopy(iv, 0, combined, 1, iv.size)
        System.arraycopy(ciphertext, 0, combined, 1 + iv.size, ciphertext.size)
        return Base64.encodeToString(combined, Base64.NO_WRAP)
    }

    private fun decrypt(encoded: String): String? = runCatching {
        val combined = Base64.decode(encoded, Base64.NO_WRAP)
        if (combined.size < 2) return null
        val ivLen = combined[0].toInt() and 0xFF
        if (combined.size <= 1 + ivLen) return null
        val iv = combined.copyOfRange(1, 1 + ivLen)
        val ciphertext = combined.copyOfRange(1 + ivLen, combined.size)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(GCM_TAG_BITS, iv))
        String(cipher.doFinal(ciphertext), StandardCharsets.UTF_8)
    }.getOrNull()

    companion object {
        private const val ANDROID_KEYSTORE = "AndroidKeyStore"
        private const val KEY_ALIAS = "rustdrive_device_bearer_aes256"
        private const val TRANSFORMATION = "AES/GCM/NoPadding"
        private const val GCM_TAG_BITS = 128
        private val KEY_ENCRYPTED_TOKEN = stringPreferencesKey("encrypted_device_token")
    }
}
