package com.rustdrive.core.network.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement

@Serializable
data class ErrorResponse(
    val code: String,
    val message: String,
    val details: JsonElement? = null,
)

@Serializable
data class HealthResponse(
    val status: String,
    val version: String,
    @SerialName("setup_required") val setupRequired: Boolean = false,
)

@Serializable
data class WellKnownEndpoints(
    val lan: String? = null,
    val tailscale: String? = null,
    @SerialName("quick_tunnel") val quickTunnel: String? = null,
)

@Serializable
data class WellKnownInfo(
    val service: String = "rustdrive",
    val version: String,
    @SerialName("server_name") val serverName: String,
    val endpoints: WellKnownEndpoints,
    @SerialName("tus_max_chunk_bytes") val tusMaxChunkBytes: Long = 52_428_800L,
)

@Serializable
data class SetupRequest(
    val username: String,
    val password: String,
)

@Serializable
data class LoginRequest(
    val username: String,
    val password: String,
)

@Serializable
data class User(
    val id: Long,
    val username: String,
    val role: String,
    @SerialName("quota_bytes") val quotaBytes: Long,
    @SerialName("used_bytes") val usedBytes: Long,
    val disabled: Boolean,
    @SerialName("created_at") val createdAt: String,
    @SerialName("updated_at") val updatedAt: String,
)

@Serializable
data class AuthResponse(
    val user: User,
)

@Serializable
data class StorageQuota(
    @SerialName("user_id") val userId: Long,
    @SerialName("quota_bytes") val quotaBytes: Long,
    @SerialName("used_bytes") val usedBytes: Long,
    @SerialName("available_bytes") val availableBytes: Long? = null,
    @SerialName("usage_pct") val usagePct: Double? = null,
)

@Serializable
data class Device(
    val id: Long,
    @SerialName("user_id") val userId: Long,
    val name: String,
    val platform: String,
    @SerialName("last_seen_at") val lastSeenAt: String? = null,
    @SerialName("revoked_at") val revokedAt: String? = null,
    @SerialName("created_at") val createdAt: String,
)

@Serializable
data class PairInitResponse(
    @SerialName("pairing_token") val pairingToken: String,
    @SerialName("qr_payload") val qrPayload: String,
    @SerialName("expires_at") val expiresAt: String,
    @SerialName("ttl_seconds") val ttlSeconds: Int,
)

@Serializable
data class PairCompleteRequest(
    @SerialName("pairing_token") val pairingToken: String,
    @SerialName("device_name") val deviceName: String,
    val platform: String = "android",
)

@Serializable
data class PairCompleteResponse(
    val device: Device,
    @SerialName("device_token") val deviceToken: String,
    val user: User,
    @SerialName("well_known") val wellKnown: WellKnownInfo,
)

@Serializable
data class Node(
    val id: Long,
    @SerialName("owner_id") val ownerId: Long,
    @SerialName("parent_id") val parentId: Long? = null,
    val name: String,
    val kind: String,
    @SerialName("blob_id") val blobId: Long? = null,
    @SerialName("size_bytes") val sizeBytes: Long,
    val mime: String? = null,
    val starred: Boolean = false,
    @SerialName("trashed_at") val trashedAt: String? = null,
    @SerialName("created_at") val createdAt: String,
    @SerialName("updated_at") val updatedAt: String,
    @SerialName("has_thumbnail") val hasThumbnail: Boolean = false,
) {
    val isFolder: Boolean get() = kind == "folder"
}

@Serializable
data class CursorPageNodes(
    val items: List<Node>,
    @SerialName("next_cursor") val nextCursor: String? = null,
    @SerialName("has_more") val hasMore: Boolean = false,
    @SerialName("total_count") val totalCount: Long? = null,
)

@Serializable
data class CreateFolderRequest(
    @SerialName("parent_id") val parentId: Long? = null,
    val name: String,
)

@Serializable
data class UpdateNodeRequest(
    val name: String? = null,
    @SerialName("parent_id") val parentId: Long? = null,
    @SerialName("move_to_root") val moveToRoot: Boolean? = null,
    val starred: Boolean? = null,
)

@Serializable
data class CopyNodeRequest(
    @SerialName("target_parent_id") val targetParentId: Long? = null,
    val name: String? = null,
)

@Serializable
data class DownloadZipRequest(
    @SerialName("node_ids") val nodeIds: List<Long>,
    val filename: String? = null,
)

@Serializable
data class TrashPurgeResponse(
    @SerialName("deleted_nodes") val deletedNodes: Long,
    @SerialName("reclaimed_bytes") val reclaimedBytes: Long,
)

@Serializable
data class Share(
    val id: Long,
    @SerialName("node_id") val nodeId: Long,
    @SerialName("node_name") val nodeName: String,
    @SerialName("node_kind") val nodeKind: String,
    @SerialName("created_by") val createdBy: Long,
    val token: String,
    @SerialName("has_password") val hasPassword: Boolean,
    @SerialName("allow_download") val allowDownload: Boolean,
    @SerialName("expires_at") val expiresAt: String? = null,
    @SerialName("created_at") val createdAt: String,
    @SerialName("share_url") val shareUrl: String,
)

@Serializable
data class CreateShareRequest(
    @SerialName("node_id") val nodeId: Long,
    val password: String? = null,
    @SerialName("allow_download") val allowDownload: Boolean = true,
    @SerialName("expires_at") val expiresAt: String? = null,
)

@Serializable
data class PublicShareInfo(
    val token: String,
    @SerialName("node_name") val nodeName: String,
    @SerialName("node_kind") val nodeKind: String,
    @SerialName("size_bytes") val sizeBytes: Long,
    val mime: String? = null,
    @SerialName("requires_password") val requiresPassword: Boolean,
    @SerialName("allow_download") val allowDownload: Boolean,
    @SerialName("expires_at") val expiresAt: String? = null,
    @SerialName("download_url") val downloadUrl: String,
)

@Serializable
data class BackupCheckItem(
    @SerialName("media_id") val mediaId: String,
    val sha256: String,
)

@Serializable
data class BackupCheckRequest(
    val items: List<BackupCheckItem>,
)

@Serializable
data class BackupCheckResponse(
    @SerialName("missing_media_ids") val missingMediaIds: List<String>,
    @SerialName("existing_count") val existingCount: Int,
    @SerialName("missing_count") val missingCount: Int,
)

@Serializable
data class CpuInfo(
    val brand: String,
    @SerialName("cores_logical") val coresLogical: Int,
    @SerialName("usage_pct") val usagePct: Double,
    @SerialName("per_core_pct") val perCorePct: List<Double> = emptyList(),
    @SerialName("load_avg_1m") val loadAvg1m: Double,
    @SerialName("load_avg_5m") val loadAvg5m: Double,
    @SerialName("load_avg_15m") val loadAvg15m: Double,
    @SerialName("freq_mhz") val freqMhz: Int? = null,
    @SerialName("temp_package_c") val tempPackageC: Double? = null,
    @SerialName("per_core_temp_c") val perCoreTempC: List<Double> = emptyList(),
    @SerialName("temp_summary") val tempSummary: String = "N/A",
)

@Serializable
data class MemoryInfo(
    @SerialName("total_bytes") val totalBytes: Long,
    @SerialName("used_bytes") val usedBytes: Long,
    @SerialName("available_bytes") val availableBytes: Long,
    @SerialName("cached_bytes") val cachedBytes: Long,
    @SerialName("swap_total_bytes") val swapTotalBytes: Long,
    @SerialName("swap_used_bytes") val swapUsedBytes: Long,
    @SerialName("used_pct") val usedPct: Double,
)

@Serializable
data class SmartInfo(
    val device: String,
    val model: String? = null,
    val serial: String? = null,
    @SerialName("health_status") val healthStatus: String,
    @SerialName("temperature_c") val temperatureC: Double? = null,
    @SerialName("reallocated_sectors") val reallocatedSectors: Long? = null,
    @SerialName("power_on_hours") val powerOnHours: Long? = null,
    @SerialName("wear_percent") val wearPercent: Int? = null,
    @SerialName("collected_at") val collectedAt: String? = null,
    val summary: String,
)

@Serializable
data class DiskInfo(
    @SerialName("mount_point") val mountPoint: String,
    @SerialName("device_name") val deviceName: String,
    @SerialName("fs_type") val fsType: String,
    val role: String,
    @SerialName("total_bytes") val totalBytes: Long,
    @SerialName("used_bytes") val usedBytes: Long,
    @SerialName("available_bytes") val availableBytes: Long,
    @SerialName("used_pct") val usedPct: Double,
    @SerialName("inodes_total") val inodesTotal: Long? = null,
    @SerialName("inodes_used") val inodesUsed: Long? = null,
    @SerialName("read_bytes_per_sec") val readBytesPerSec: Long = 0L,
    @SerialName("write_bytes_per_sec") val writeBytesPerSec: Long = 0L,
    val smart: SmartInfo? = null,
)

@Serializable
data class PowerInfo(
    @SerialName("on_ac") val onAc: Boolean? = null,
    @SerialName("battery_present") val batteryPresent: Boolean = false,
    @SerialName("battery_pct") val batteryPct: Double? = null,
    val status: String? = null,
    @SerialName("energy_now_wh") val energyNowWh: Double? = null,
    @SerialName("energy_full_wh") val energyFullWh: Double? = null,
    val summary: String = "N/A",
)

@Serializable
data class NetworkInfo(
    @SerialName("rx_bytes_per_sec") val rxBytesPerSec: Long,
    @SerialName("tx_bytes_per_sec") val txBytesPerSec: Long,
    @SerialName("total_rx_bytes") val totalRxBytes: Long,
    @SerialName("total_tx_bytes") val totalTxBytes: Long,
)

@Serializable
data class ServiceStatus(
    val name: String,
    val active: Boolean,
    val state: String,
)

@Serializable
data class AppStats(
    @SerialName("rss_bytes") val rssBytes: Long,
    @SerialName("active_uploads") val activeUploads: Int,
    @SerialName("total_users") val totalUsers: Int,
    @SerialName("total_used_bytes") val totalUsedBytes: Long,
)

@Serializable
data class SystemStats(
    @SerialName("collected_at") val collectedAt: String,
    val hostname: String,
    val os: String,
    @SerialName("uptime_seconds") val uptimeSeconds: Long,
    val cpu: CpuInfo,
    val memory: MemoryInfo,
    val disks: List<DiskInfo> = emptyList(),
    val network: NetworkInfo,
    val power: PowerInfo,
    val services: List<ServiceStatus> = emptyList(),
    @SerialName("app_stats") val appStats: AppStats,
)

@Serializable
data class TailscaleStatus(
    val installed: Boolean,
    val running: Boolean,
    val hostname: String? = null,
    val url: String? = null,
)

@Serializable
data class QuickTunnelStatus(
    val running: Boolean,
    val url: String? = null,
    @SerialName("updated_at") val updatedAt: String? = null,
)

@Serializable
data class SshStatus(
    val running: Boolean,
    val port: Int = 22,
    @SerialName("key_only") val keyOnly: Boolean = true,
    @SerialName("lan_host") val lanHost: String? = null,
    @SerialName("tailscale_host") val tailscaleHost: String? = null,
)

@Serializable
data class ConnectivityStatus(
    @SerialName("lan_url") val lanUrl: String? = null,
    val tailscale: TailscaleStatus,
    @SerialName("quick_tunnel") val quickTunnel: QuickTunnelStatus,
    val ssh: SshStatus,
)

@Serializable
data class AlertRule(
    val id: Long,
    val metric: String,
    val threshold: Double,
    @SerialName("duration_sec") val durationSec: Int,
    val enabled: Boolean,
    @SerialName("ntfy_topic") val ntfyTopic: String? = null,
    @SerialName("cooldown_sec") val cooldownSec: Int,
    val active: Boolean,
    @SerialName("last_triggered_at") val lastTriggeredAt: String? = null,
    @SerialName("last_value") val lastValue: Double? = null,
)

@Serializable
data class AlertRuleUpdate(
    val metric: String,
    val threshold: Double? = null,
    @SerialName("duration_sec") val durationSec: Int? = null,
    val enabled: Boolean? = null,
    @SerialName("cooldown_sec") val cooldownSec: Int? = null,
)

@Serializable
data class UpdateAlertsRequest(
    @SerialName("ntfy_topic") val ntfyTopic: String? = null,
    val rules: List<AlertRuleUpdate> = emptyList(),
)

@Serializable
data class MetricsHistoryPoint(
    val ts: String,
    @SerialName("cpu_temp_max") val cpuTempMax: Double? = null,
    @SerialName("cpu_pct_avg") val cpuPctAvg: Double,
    @SerialName("ram_used_pct") val ramUsedPct: Double,
    @SerialName("disk_ssd_used_pct") val diskSsdUsedPct: Double,
    @SerialName("disk_hdd_used_pct") val diskHddUsedPct: Double? = null,
    @SerialName("battery_pct_min") val batteryPctMin: Double? = null,
)

/**
 * Unified QR pairing payload supporting both:
 * 1) Rust backend format: `{"service":"rustdrive","pairing_token":"...","endpoints":{"lan":...,"tailscale":...,"quick_tunnel":...}}`
 * 2) Flat mockup format: `{"lan_url":...,"tailscale_url":...,"tunnel_url":...,"pair_token":...}`
 */
@Serializable
data class RawQrPairingPayload(
    val service: String? = null,
    @SerialName("pairing_token") val pairingToken: String? = null,
    @SerialName("pair_token") val pairToken: String? = null,
    @SerialName("expires_at") val expiresAt: String? = null,
    val endpoints: WellKnownEndpoints? = null,
    @SerialName("lan_url") val lanUrl: String? = null,
    @SerialName("tailscale_url") val tailscaleUrl: String? = null,
    @SerialName("tunnel_url") val tunnelUrl: String? = null,
)

data class ParsedQrPairing(
    val token: String,
    val lanUrl: String?,
    val tailscaleUrl: String?,
    val quickTunnelUrl: String?,
    val expiresAt: String?,
) {
    fun toWellKnownEndpoints(): WellKnownEndpoints = WellKnownEndpoints(
        lan = lanUrl?.takeIf { it.isNotBlank() },
        tailscale = tailscaleUrl?.takeIf { it.isNotBlank() },
        quickTunnel = quickTunnelUrl?.takeIf { it.isNotBlank() },
    )

    companion object {
        private val lenientJson = Json { ignoreUnknownKeys = true }

        fun parse(rawQrText: String): Result<ParsedQrPairing> = runCatching {
            val raw = lenientJson.decodeFromString<RawQrPairingPayload>(rawQrText.trim())
            val token = (raw.pairingToken ?: raw.pairToken)?.trim().orEmpty()
            require(token.isNotEmpty()) { "QR payload missing pairing_token / pair_token" }
            val lan = (raw.endpoints?.lan ?: raw.lanUrl)?.trim()?.takeIf { it.isNotEmpty() }
            val ts = (raw.endpoints?.tailscale ?: raw.tailscaleUrl)?.trim()?.takeIf { it.isNotEmpty() }
            val qt = (raw.endpoints?.quickTunnel ?: raw.tunnelUrl)?.trim()?.takeIf { it.isNotEmpty() }
            require(lan != null || ts != null || qt != null) {
                "QR payload contains no server endpoint URLs"
            }
            ParsedQrPairing(
                token = token,
                lanUrl = lan,
                tailscaleUrl = ts,
                quickTunnelUrl = qt,
                expiresAt = raw.expiresAt,
            )
        }
    }
}

// ---- Document & Archive Preview DTOs ----

@Serializable
data class SheetsPreviewResponse(
    val sheets: List<String> = emptyList(),
    @SerialName("active_sheet") val activeSheet: Int = 0,
    @SerialName("sheet_name") val sheetName: String = "",
    @SerialName("total_rows") val totalRows: Int = 0,
    @SerialName("total_cols") val totalCols: Int = 0,
    val offset: Int = 0,
    val limit: Int = 200,
    val rows: List<List<String>> = emptyList(),
)

@Serializable
data class ArchiveEntryDto(
    val path: String,
    val name: String,
    @SerialName("is_dir") val isDir: Boolean = false,
    @SerialName("size_bytes") val sizeBytes: Long = 0L,
    @SerialName("compressed_bytes") val compressedBytes: Long = 0L,
    @SerialName("modified_at") val modifiedAt: String? = null,
)

@Serializable
data class ArchiveListResponse(
    val entries: List<ArchiveEntryDto> = emptyList(),
)

@Serializable
data class ExtractArchiveRequest(
    @SerialName("target_parent_id") val targetParentId: Long? = null,
    val paths: List<String>? = null,
)

@Serializable
data class ExtractArchiveResponse(
    @SerialName("extracted_files") val extractedFiles: Int = 0,
    @SerialName("created_folders") val createdFolders: Int = 0,
    @SerialName("total_bytes") val totalBytes: Long = 0L,
    @SerialName("target_parent_id") val targetParentId: Long? = null,
)
