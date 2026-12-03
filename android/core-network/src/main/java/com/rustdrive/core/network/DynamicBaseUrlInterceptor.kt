package com.rustdrive.core.network

import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.Interceptor
import okhttp3.Response
import java.io.IOException

/**
 * Rewrites Retrofit/Coil/Media3 placeholder base URLs (`localhost.invalid`) to the active
 * endpoint resolved by [ConnectionManager] (`LAN` -> `Tailscale` -> `Quick Tunnel`).
 */
class DynamicBaseUrlInterceptor(
    private val activeBaseUrlProvider: () -> String?,
) : Interceptor {

    override fun intercept(chain: Interceptor.Chain): Response {
        val original = chain.request()
        // Only rewrite requests targeting our placeholder host or when an explicit base URL is active
        // and the request wasn't an explicit @Url probe to another host.
        if (original.url.host != "localhost.invalid") {
            return chain.proceed(original)
        }

        val base = activeBaseUrlProvider()?.trimEnd('/')?.toHttpUrlOrNull()
            ?: throw IOException("No reachable RustDrive server endpoint (OFFLINE)")

        val baseSegments = base.pathSegments.filter { it.isNotEmpty() }
        val origSegments = original.url.pathSegments.filter { it.isNotEmpty() }

        val newUrlBuilder = original.url.newBuilder()
            .scheme(base.scheme)
            .host(base.host)
            .port(base.port)

        if (baseSegments.isNotEmpty()) {
            // Preserve any base path prefix if configured behind a subpath
            for (i in origSegments.indices.reversed()) {
                newUrlBuilder.removePathSegment(0)
            }
            baseSegments.forEach { newUrlBuilder.addPathSegment(it) }
            origSegments.forEach { newUrlBuilder.addPathSegment(it) }
        }

        return chain.proceed(
            original.newBuilder()
                .url(newUrlBuilder.build())
                .build(),
        )
    }
}
