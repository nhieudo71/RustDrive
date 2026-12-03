package com.rustdrive.core.data

import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.dto.WellKnownEndpoints

/**
 * Pure Kotlin helper for persisting, validating, and ordering server endpoints.
 */
object EndpointOrderHelper {

    fun encodePriority(order: List<EndpointRoute>): String =
        ConnectionManager.sanitizePriority(order).joinToString(",") { it.name }

    fun decodePriority(raw: String?): List<EndpointRoute> {
        if (raw.isNullOrBlank()) return ConnectionManager.DEFAULT_PRIORITY
        val parsed = raw.split(",")
            .mapNotNull { token ->
                runCatching { EndpointRoute.valueOf(token.trim()) }.getOrNull()
            }
        return ConnectionManager.sanitizePriority(parsed)
    }

    fun normalizeUrl(raw: String?): String? = ConnectionManager.normalizeUrl(raw)

    fun orderedUrls(
        endpoints: WellKnownEndpoints,
        priorityOrder: List<EndpointRoute>,
    ): List<Pair<EndpointRoute, String>> =
        ConnectionManager.orderedCandidates(endpoints, priorityOrder)
}
