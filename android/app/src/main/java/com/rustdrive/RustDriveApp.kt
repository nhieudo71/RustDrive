package com.rustdrive

import android.app.Application
import androidx.hilt.work.HiltWorkerFactory
import androidx.work.Configuration
import androidx.work.WorkManager
import coil.ImageLoader
import coil.ImageLoaderFactory
import coil.disk.DiskCache
import com.rustdrive.core.data.ServerProfileStore
import com.rustdrive.core.network.di.AuthenticatedOkHttp
import com.rustdrive.feature.monitor.NtfyAlertWorker
import dagger.hilt.android.HiltAndroidApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import java.io.File
import javax.inject.Inject

@HiltAndroidApp
class RustDriveApp : Application(), Configuration.Provider, ImageLoaderFactory {

    @Inject
    lateinit var workerFactory: HiltWorkerFactory

    @Inject
    @AuthenticatedOkHttp
    lateinit var authenticatedOkHttpClient: OkHttpClient

    @Inject
    lateinit var profileStore: ServerProfileStore

    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override val workManagerConfiguration: Configuration
        get() = Configuration.Builder()
            .setWorkerFactory(workerFactory)
            .build()

    override fun onCreate() {
        super.onCreate()
        appScope.launch {
            val profile = profileStore.current()
            NtfyAlertWorker.schedule(
                workManager = WorkManager.getInstance(this@RustDriveApp),
                enabled = profile.ntfyFallbackPollEnabled,
            )
        }
    }

    override fun newImageLoader(): ImageLoader {
        return ImageLoader.Builder(this)
            .okHttpClient(authenticatedOkHttpClient)
            .diskCache {
                DiskCache.Builder()
                    .directory(File(cacheDir, "image_cache"))
                    .maxSizeBytes(128L * 1024L * 1024L)
                    .build()
            }
            .crossfade(true)
            .build()
    }
}
