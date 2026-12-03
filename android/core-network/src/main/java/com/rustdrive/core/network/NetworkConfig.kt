package com.rustdrive.core.network

import kotlinx.serialization.Serializable

/**
 * Legacy/minimal health check DTO kept compatible with Phase 1 tests.
 */
@Serializable
data class HealthDto(
    val status: String,
    val version: String,
    val setup_required: Boolean = false,
)

/**
 * Shared network configuration constants for RustDrive Android clients.
 */
object NetworkConfig {
    const val TUS_MAX_CHUNK_BYTES: Long = 50L * 1024L * 1024L
    const val TUS_VERSION: String = "1.0.0"
    const val DEFAULT_PORT: Int = 8080
    const val PROBE_TIMEOUT_MS: Long = 1400L
    const val DEFAULT_PLACEHOLDER_BASE_URL: String = "https://localhost.invalid/"
}
