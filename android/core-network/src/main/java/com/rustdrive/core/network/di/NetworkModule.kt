package com.rustdrive.core.network.di

import com.rustdrive.core.network.AndroidVpnStateProvider
import com.rustdrive.core.network.BearerDeviceInterceptor
import com.rustdrive.core.network.BuildConfig
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.DynamicBaseUrlInterceptor
import com.rustdrive.core.network.NetworkConfig
import com.rustdrive.core.network.RustDriveApi
import com.rustdrive.core.network.TokenProvider
import com.rustdrive.core.network.VpnStateProvider
import dagger.Binds
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.components.SingletonComponent
import kotlinx.serialization.json.Json
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.logging.HttpLoggingInterceptor
import retrofit2.Retrofit
import retrofit2.converter.kotlinx.serialization.asConverterFactory
import java.util.concurrent.TimeUnit
import javax.inject.Qualifier
import javax.inject.Singleton

@Qualifier
@Retention(AnnotationRetention.BINARY)
annotation class AuthenticatedOkHttp

@Module
@InstallIn(SingletonComponent::class)
abstract class NetworkBindModule {
    @Binds
    @Singleton
    abstract fun bindVpnStateProvider(impl: AndroidVpnStateProvider): VpnStateProvider
}

@Module
@InstallIn(SingletonComponent::class)
object NetworkModule {

    @Provides
    @Singleton
    fun provideJson(): Json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    @Provides
    @Singleton
    @AuthenticatedOkHttp
    fun provideAuthenticatedOkHttpClient(
        tokenProvider: TokenProvider,
        connectionManager: ConnectionManager,
    ): OkHttpClient {
        val builder = OkHttpClient.Builder()
            .addInterceptor(DynamicBaseUrlInterceptor { connectionManager.activeBaseUrlOrNull() })
            .addInterceptor(BearerDeviceInterceptor(tokenProvider))

        if (BuildConfig.DEBUG) {
            val logging = HttpLoggingInterceptor().apply {
                level = HttpLoggingInterceptor.Level.BASIC
                redactHeader("Authorization")
                redactHeader("X-Share-Password")
            }
            builder.addInterceptor(logging)
        }

        return builder
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(60, TimeUnit.SECONDS)
            .writeTimeout(60, TimeUnit.SECONDS)
            .build()
    }

    @Provides
    @Singleton
    fun provideRetrofit(
        @AuthenticatedOkHttp okHttpClient: OkHttpClient,
        json: Json,
    ): Retrofit {
        return Retrofit.Builder()
            .baseUrl(NetworkConfig.DEFAULT_PLACEHOLDER_BASE_URL)
            .client(okHttpClient)
            .addConverterFactory(json.asConverterFactory("application/json".toMediaType()))
            .build()
    }

    @Provides
    @Singleton
    fun provideRustDriveApi(retrofit: Retrofit): RustDriveApi =
        retrofit.create(RustDriveApi::class.java)
}
