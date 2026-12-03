package com.rustdrive.feature.monitor

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.hilt.work.HiltWorker
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.rustdrive.core.data.ServerProfileStore
import com.rustdrive.core.network.RustDriveApi
import dagger.assisted.Assisted
import dagger.assisted.AssistedInject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.util.concurrent.TimeUnit

object NtfyHelper {
    private val quickTunnelRegex = Regex("""https://[a-zA-Z0-9-]+\.trycloudflare\.com""")

    fun openNtfyTopic(context: Context, topic: String) {
        val clean = topic.trim()
        if (clean.isEmpty()) return
        val deepLink = Intent(Intent.ACTION_VIEW, Uri.parse("ntfy://ntfy.sh/$clean")).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val webFallback = Intent(Intent.ACTION_VIEW, Uri.parse("https://ntfy.sh/$clean")).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        runCatching { context.startActivity(deepLink) }
            .onFailure { runCatching { context.startActivity(webFallback) } }
    }

    fun extractQuickTunnelUrl(rawText: String?): String? =
        rawText?.let { quickTunnelRegex.find(it)?.value }
}

/**
 * Fallback 15-minute WorkManager alert poller (`REQ-AND-011`) polling `/api/v1/system/stats`
 * and raising local Android notifications when thermal, disk, SMART, or AC power thresholds trip.
 */
@HiltWorker
class NtfyAlertWorker @AssistedInject constructor(
    @Assisted appContext: Context,
    @Assisted workerParams: WorkerParameters,
    private val api: RustDriveApi,
    private val profileStore: ServerProfileStore,
) : CoroutineWorker(appContext, workerParams) {

    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val profile = profileStore.current()
        if (!profile.ntfyFallbackPollEnabled) {
            return@withContext Result.success()
        }

        val resp = runCatching { api.getSystemStats() }.getOrNull() ?: return@withContext Result.retry()
        if (resp.code() == 401 || resp.code() == 403) {
            return@withContext Result.success()
        }
        val stats = resp.body() ?: return@withContext Result.retry()

        val alerts = mutableListOf<String>()
        val cpuTemp = stats.cpu.tempPackageC
        if (cpuTemp != null && cpuTemp >= 85.0) {
            alerts += "Nhiệt độ CPU cao: ${"%.1f".format(cpuTemp)}°C"
        }
        if (stats.power.onAc == false && stats.power.batteryPresent) {
            val pct = stats.power.batteryPct?.toInt() ?: 0
            alerts += "Mất nguồn AC — Laptop đang chạy pin ($pct%)"
        }
        stats.disks.forEach { disk ->
            if (disk.usedPct >= 90.0) {
                alerts += "Ổ ${disk.mountPoint} sắp đầy (${"%.0f".format(disk.usedPct)}%)"
            }
            if (disk.smart != null && disk.smart?.healthStatus == "FAILED") {
                alerts += "Cảnh báo SMART FAILED trên ${disk.deviceName}"
            }
        }

        if (alerts.isNotEmpty()) {
            postLocalAlertNotification(alerts.joinToString("\n"))
        }
        Result.success()
    }

    private fun postLocalAlertNotification(message: String) {
        val nm = applicationContext.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && nm.getNotificationChannel(CHANNEL_ID) == null) {
            nm.createNotificationChannel(
                NotificationChannel(
                    CHANNEL_ID,
                    "Cảnh báo phần cứng NAS",
                    NotificationManager.IMPORTANCE_HIGH,
                ),
            )
        }
        val notif = NotificationCompat.Builder(applicationContext, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_warning)
            .setContentTitle("Cảnh báo RustDrive NAS")
            .setContentText(message.lines().firstOrNull() ?: message)
            .setStyle(NotificationCompat.BigTextStyle().bigText(message))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .build()
        nm.notify(ALERT_NOTIF_ID, notif)
    }

    companion object {
        const val CHANNEL_ID = "rustdrive_alerts"
        private const val ALERT_NOTIF_ID = 9001
        private const val UNIQUE_WORK_NAME = "rustdrive_ntfy_fallback_poll"

        fun schedule(workManager: WorkManager, enabled: Boolean) {
            if (!enabled) {
                workManager.cancelUniqueWork(UNIQUE_WORK_NAME)
                return
            }
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(NetworkType.CONNECTED)
                .build()
            val req = PeriodicWorkRequestBuilder<NtfyAlertWorker>(15, TimeUnit.MINUTES)
                .setConstraints(constraints)
                .build()
            workManager.enqueueUniquePeriodicWork(
                UNIQUE_WORK_NAME,
                ExistingPeriodicWorkPolicy.KEEP,
                req,
            )
        }
    }
}
