package com.rustdrive.core.network

/**
 * Abstraction for retrieving the revocable Device Bearer Token from Android Keystore.
 * Implemented by `SecureTokenStore` in `:core-data`.
 */
interface TokenProvider {
    fun getTokenBlocking(): String?
    suspend fun getToken(): String?
    suspend fun saveToken(token: String)
    suspend fun clearToken()
    suspend fun hasToken(): Boolean
}
