package com.rustdrive.core.network

import com.rustdrive.core.network.dto.AlertRule
import com.rustdrive.core.network.dto.ArchiveListResponse
import com.rustdrive.core.network.dto.AuthResponse
import com.rustdrive.core.network.dto.BackupCheckRequest
import com.rustdrive.core.network.dto.BackupCheckResponse
import com.rustdrive.core.network.dto.ConnectivityStatus
import com.rustdrive.core.network.dto.CopyNodeRequest
import com.rustdrive.core.network.dto.CreateFolderRequest
import com.rustdrive.core.network.dto.CreateShareRequest
import com.rustdrive.core.network.dto.CursorPageNodes
import com.rustdrive.core.network.dto.Device
import com.rustdrive.core.network.dto.DiskInfo
import com.rustdrive.core.network.dto.DownloadZipRequest
import com.rustdrive.core.network.dto.ExtractArchiveRequest
import com.rustdrive.core.network.dto.ExtractArchiveResponse
import com.rustdrive.core.network.dto.HealthResponse
import com.rustdrive.core.network.dto.LoginRequest
import com.rustdrive.core.network.dto.MetricsHistoryPoint
import com.rustdrive.core.network.dto.Node
import com.rustdrive.core.network.dto.PairCompleteRequest
import com.rustdrive.core.network.dto.PairCompleteResponse
import com.rustdrive.core.network.dto.PublicShareInfo
import com.rustdrive.core.network.dto.Share
import com.rustdrive.core.network.dto.SheetsPreviewResponse
import com.rustdrive.core.network.dto.StorageQuota
import com.rustdrive.core.network.dto.SystemStats
import com.rustdrive.core.network.dto.TrashPurgeResponse
import com.rustdrive.core.network.dto.UpdateAlertsRequest
import com.rustdrive.core.network.dto.UpdateNodeRequest
import com.rustdrive.core.network.dto.User
import com.rustdrive.core.network.dto.WellKnownInfo
import okhttp3.RequestBody
import okhttp3.ResponseBody
import retrofit2.Response
import retrofit2.http.Body
import retrofit2.http.DELETE
import retrofit2.http.GET
import retrofit2.http.HEAD
import retrofit2.http.Header
import retrofit2.http.PATCH
import retrofit2.http.POST
import retrofit2.http.PUT
import retrofit2.http.Path
import retrofit2.http.Query
import retrofit2.http.Streaming
import retrofit2.http.Url

/**
 * Retrofit API contract matching `docs/openapi.yaml` 1:1.
 */
interface RustDriveApi {

    // ---- System Discovery & Health ----

    @GET("health")
    suspend fun getHealth(): Response<HealthResponse>

    @GET
    suspend fun getHealthAtUrl(@Url url: String): Response<HealthResponse>

    @GET(".well-known/rustdrive")
    suspend fun getWellKnownInfo(): WellKnownInfo

    @GET
    suspend fun getWellKnownInfoAtUrl(@Url url: String): WellKnownInfo

    // ---- Auth & Devices ----

    @POST("api/v1/auth/login")
    suspend fun login(@Body request: LoginRequest): Response<AuthResponse>

    @POST("api/v1/auth/logout")
    suspend fun logout(): Response<Unit>

    @GET("api/v1/auth/me")
    suspend fun getMe(): User

    @GET("api/v1/devices")
    suspend fun listDevices(): List<Device>

    @POST("api/v1/devices/pair")
    suspend fun completeDevicePairing(@Body request: PairCompleteRequest): Response<PairCompleteResponse>

    @POST
    suspend fun completeDevicePairingAtUrl(
        @Url url: String,
        @Body request: PairCompleteRequest,
    ): Response<PairCompleteResponse>

    @DELETE("api/v1/devices/{id}")
    suspend fun revokeDevice(@Path("id") id: Long): Response<Unit>

    @GET("api/v1/me/storage")
    suspend fun getMyStorageQuota(): StorageQuota

    // ---- Nodes (Drive Tree) ----

    @GET("api/v1/nodes/{id}/children")
    suspend fun listNodeChildren(
        @Path("id") folderIdOrRoot: String,
        @Query("cursor") cursor: String? = null,
        @Query("limit") limit: Int = 100,
        @Query("sort") sort: String = "name",
        @Query("order") order: String = "asc",
    ): CursorPageNodes

    @POST("api/v1/nodes/folder")
    suspend fun createFolder(@Body request: CreateFolderRequest): Node

    @GET("api/v1/nodes/{id}")
    suspend fun getNode(@Path("id") id: Long): Node

    @PATCH("api/v1/nodes/{id}")
    suspend fun updateNode(
        @Path("id") id: Long,
        @Body request: UpdateNodeRequest,
    ): Node

    @DELETE("api/v1/nodes/{id}")
    suspend fun deleteNode(
        @Path("id") id: Long,
        @Query("permanent") permanent: Boolean = false,
    ): Response<Unit>

    @POST("api/v1/nodes/{id}/copy")
    suspend fun copyNode(
        @Path("id") id: Long,
        @Body request: CopyNodeRequest,
    ): Node

    @POST("api/v1/nodes/{id}/restore")
    suspend fun restoreNode(@Path("id") id: Long): Node

    // ---- Search & Views ----

    @GET("api/v1/search")
    suspend fun searchNodes(
        @Query("q") query: String,
        @Query("cursor") cursor: String? = null,
        @Query("limit") limit: Int = 100,
        @Query("kind") kind: String? = null,
        @Query("mime_prefix") mimePrefix: String? = null,
    ): CursorPageNodes

    @GET("api/v1/recent")
    suspend fun listRecentNodes(
        @Query("cursor") cursor: String? = null,
        @Query("limit") limit: Int = 100,
    ): CursorPageNodes

    @GET("api/v1/starred")
    suspend fun listStarredNodes(
        @Query("cursor") cursor: String? = null,
        @Query("limit") limit: Int = 100,
    ): CursorPageNodes

    @GET("api/v1/trash")
    suspend fun listTrashedNodes(
        @Query("cursor") cursor: String? = null,
        @Query("limit") limit: Int = 100,
    ): CursorPageNodes

    @DELETE("api/v1/trash")
    suspend fun emptyTrash(): TrashPurgeResponse

    // ---- Transfers (tus 1.0 + Range Download + Thumbnails) ----

    @POST("api/v1/uploads")
    suspend fun createUpload(
        @Header("Tus-Resumable") tusResumable: String = NetworkConfig.TUS_VERSION,
        @Header("Upload-Length") uploadLength: Long,
        @Header("Upload-Metadata") uploadMetadata: String? = null,
    ): Response<Unit>

    @HEAD("api/v1/uploads/{id}")
    suspend fun getUploadOffset(
        @Path("id") uploadId: String,
        @Header("Tus-Resumable") tusResumable: String = NetworkConfig.TUS_VERSION,
    ): Response<Unit>

    @PATCH("api/v1/uploads/{id}")
    suspend fun patchUploadChunk(
        @Path("id") uploadId: String,
        @Header("Tus-Resumable") tusResumable: String = NetworkConfig.TUS_VERSION,
        @Header("Upload-Offset") uploadOffset: Long,
        @Body chunk: RequestBody,
    ): Response<Unit>

    @DELETE("api/v1/uploads/{id}")
    suspend fun deleteUpload(
        @Path("id") uploadId: String,
        @Header("Tus-Resumable") tusResumable: String = NetworkConfig.TUS_VERSION,
    ): Response<Unit>

    @Streaming
    @GET("api/v1/nodes/{id}/content")
    suspend fun downloadNodeContent(
        @Path("id") id: Long,
        @Header("Range") range: String? = null,
        @Header("If-None-Match") ifNoneMatch: String? = null,
        @Query("download") download: Boolean = false,
    ): Response<ResponseBody>

    @Streaming
    @POST("api/v1/download/zip")
    suspend fun downloadZip(@Body request: DownloadZipRequest): Response<ResponseBody>

    @GET("api/v1/nodes/{id}/thumb")
    suspend fun getNodeThumbnail(
        @Path("id") id: Long,
        @Query("size") size: Int = 256,
        @Header("If-None-Match") ifNoneMatch: String? = null,
    ): Response<ResponseBody>

    // ---- Document & Archive Preview ----

    @GET("api/v1/nodes/{id}/preview/sheets")
    suspend fun previewSheets(
        @Path("id") id: Long,
        @Query("sheet") sheet: Int = 0,
        @Query("offset") offset: Int = 0,
        @Query("limit") limit: Int = 200,
    ): SheetsPreviewResponse

    @GET("api/v1/nodes/{id}/archive/list")
    suspend fun listArchiveEntries(
        @Path("id") id: Long,
    ): ArchiveListResponse

    @Streaming
    @GET("api/v1/nodes/{id}/archive/entry")
    suspend fun downloadArchiveEntry(
        @Path("id") id: Long,
        @Query("path") path: String,
        @Query("download") download: Boolean = false,
    ): Response<ResponseBody>

    @POST("api/v1/nodes/{id}/archive/extract")
    suspend fun extractArchive(
        @Path("id") id: Long,
        @Body request: ExtractArchiveRequest,
    ): ExtractArchiveResponse

    // ---- Shares ----

    @GET("api/v1/shares")
    suspend fun listShares(): List<Share>

    @POST("api/v1/shares")
    suspend fun createShare(@Body request: CreateShareRequest): Share

    @DELETE("api/v1/shares/{id}")
    suspend fun deleteShare(@Path("id") id: Long): Response<Unit>

    @GET("api/v1/s/{token}")
    suspend fun inspectPublicShare(
        @Path("token") token: String,
        @Header("X-Share-Password") password: String? = null,
        @Query("download") download: Boolean = false,
    ): PublicShareInfo

    // ---- Android Media Backup ----

    @POST("api/v1/backup/check")
    suspend fun checkBackupItems(@Body request: BackupCheckRequest): BackupCheckResponse

    // ---- System Monitoring (Admin only) ----

    @GET("api/v1/system/stats")
    suspend fun getSystemStats(): Response<SystemStats>

    @GET("api/v1/system/history")
    suspend fun getSystemHistory(@Query("range") range: String = "24h"): Response<List<MetricsHistoryPoint>>

    @GET("api/v1/system/disks")
    suspend fun getSystemDisks(): Response<List<DiskInfo>>

    @GET("api/v1/system/alerts")
    suspend fun getSystemAlerts(): Response<List<AlertRule>>

    @PUT("api/v1/system/alerts")
    suspend fun updateSystemAlerts(@Body request: UpdateAlertsRequest): Response<List<AlertRule>>

    @GET("api/v1/system/connectivity")
    suspend fun getSystemConnectivity(): Response<ConnectivityStatus>

    @POST("api/v1/system/connectivity/notify-tunnel")
    suspend fun notifyTunnelUrl(): Response<Unit>
}
