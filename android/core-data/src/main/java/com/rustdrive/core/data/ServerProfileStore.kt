package com.rustdrive.core.data

import android.content.Context
import android.os.Build
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.dto.WellKnownEndpoints
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import javax.inject.Inject
import javax.inject.Singleton

private val Context.profileDataStore: DataStore<Preferences> by preferencesDataStore(name = "rustdrive_profile")

enum class ThemePreference(val label: String) {
    SYSTEM("Hệ thống"),
    LIGHT("Sáng"),
    DARK("Tối"),
}

data class ServerProfile(
    val serverName: String = "RustDrive NAS",
    val endpoints: WellKnownEndpoints = WellKnownEndpoints(),
    val priorityOrder: List<EndpointRoute> = ConnectionManager.DEFAULT_PRIORITY,
    val ntfyTopic: String = "",
    val ntfyFallbackPollEnabled: Boolean = true,
    val biometricLockEnabled: Boolean = false,
    val themePreference: ThemePreference = ThemePreference.SYSTEM,
    val username: String = "",
    val userRole: String = "user",
    val deviceId: Long = 0L,
    val deviceName: String = Build.MODEL ?: "Android",
    val backupEnabled: Boolean = false,
    val backupWifiOnly: Boolean = true,
    val backupChargingOnly: Boolean = false,
    val backupDeleteOriginal: Boolean = false,
    val backupSelectedBuckets: Set<String> = setOf("Camera", "Screenshots"),
    val backupTargetFolderId: Long? = null,
)

@Singleton
class ServerProfileStore @Inject constructor(
    @ApplicationContext private val context: Context,
) {
    val profileFlow: Flow<ServerProfile> = context.profileDataStore.data.map { prefs ->
        ServerProfile(
            serverName = prefs[KEY_SERVER_NAME] ?: "RustDrive NAS",
            endpoints = WellKnownEndpoints(
                lan = prefs[KEY_LAN_URL],
                tailscale = prefs[KEY_TAILSCALE_URL],
                quickTunnel = prefs[KEY_QUICK_TUNNEL_URL],
            ),
            priorityOrder = EndpointOrderHelper.decodePriority(prefs[KEY_PRIORITY_ORDER]),
            ntfyTopic = prefs[KEY_NTFY_TOPIC] ?: "",
            ntfyFallbackPollEnabled = prefs[KEY_NTFY_POLL_ENABLED] ?: true,
            biometricLockEnabled = prefs[KEY_BIOMETRIC_ENABLED] ?: false,
            themePreference = runCatching {
                ThemePreference.valueOf(prefs[KEY_THEME_PREF] ?: ThemePreference.SYSTEM.name)
            }.getOrDefault(ThemePreference.SYSTEM),
            username = prefs[KEY_USERNAME] ?: "",
            userRole = prefs[KEY_USER_ROLE] ?: "user",
            deviceId = prefs[KEY_DEVICE_ID] ?: 0L,
            deviceName = prefs[KEY_DEVICE_NAME] ?: (Build.MODEL ?: "Android"),
            backupEnabled = prefs[KEY_BACKUP_ENABLED] ?: false,
            backupWifiOnly = prefs[KEY_BACKUP_WIFI_ONLY] ?: true,
            backupChargingOnly = prefs[KEY_BACKUP_CHARGING_ONLY] ?: false,
            backupDeleteOriginal = prefs[KEY_BACKUP_DELETE_ORIGINAL] ?: false,
            backupSelectedBuckets = prefs[KEY_BACKUP_BUCKETS] ?: setOf("Camera", "Screenshots"),
            backupTargetFolderId = prefs[KEY_BACKUP_TARGET_FOLDER_ID]?.takeIf { it > 0L },
        )
    }

    suspend fun current(): ServerProfile = profileFlow.first()

    suspend fun savePairingProfile(
        serverName: String,
        endpoints: WellKnownEndpoints,
        username: String,
        userRole: String,
        deviceId: Long,
        deviceName: String,
    ) {
        context.profileDataStore.edit { prefs ->
            prefs[KEY_SERVER_NAME] = serverName
            endpoints.lan?.let { prefs[KEY_LAN_URL] = it } ?: prefs.remove(KEY_LAN_URL)
            endpoints.tailscale?.let { prefs[KEY_TAILSCALE_URL] = it } ?: prefs.remove(KEY_TAILSCALE_URL)
            endpoints.quickTunnel?.let { prefs[KEY_QUICK_TUNNEL_URL] = it } ?: prefs.remove(KEY_QUICK_TUNNEL_URL)
            prefs[KEY_USERNAME] = username
            prefs[KEY_USER_ROLE] = userRole
            prefs[KEY_DEVICE_ID] = deviceId
            prefs[KEY_DEVICE_NAME] = deviceName
        }
    }

    suspend fun updateEndpoints(endpoints: WellKnownEndpoints) {
        context.profileDataStore.edit { prefs ->
            endpoints.lan?.let { prefs[KEY_LAN_URL] = it } ?: prefs.remove(KEY_LAN_URL)
            endpoints.tailscale?.let { prefs[KEY_TAILSCALE_URL] = it } ?: prefs.remove(KEY_TAILSCALE_URL)
            endpoints.quickTunnel?.let { prefs[KEY_QUICK_TUNNEL_URL] = it } ?: prefs.remove(KEY_QUICK_TUNNEL_URL)
        }
    }

    suspend fun updateQuickTunnelUrl(url: String) {
        context.profileDataStore.edit { prefs ->
            val clean = EndpointOrderHelper.normalizeUrl(url)
            if (clean != null) {
                prefs[KEY_QUICK_TUNNEL_URL] = clean
            }
        }
    }

    suspend fun updatePriorityOrder(order: List<EndpointRoute>) {
        context.profileDataStore.edit { prefs ->
            prefs[KEY_PRIORITY_ORDER] = EndpointOrderHelper.encodePriority(order)
        }
    }

    suspend fun setNtfyTopic(topic: String) {
        context.profileDataStore.edit { prefs ->
            prefs[KEY_NTFY_TOPIC] = topic.trim()
        }
    }

    suspend fun setNtfyFallbackPoll(enabled: Boolean) {
        context.profileDataStore.edit { prefs ->
            prefs[KEY_NTFY_POLL_ENABLED] = enabled
        }
    }

    suspend fun setBiometricLock(enabled: Boolean) {
        context.profileDataStore.edit { prefs ->
            prefs[KEY_BIOMETRIC_ENABLED] = enabled
        }
    }

    suspend fun setThemePreference(theme: ThemePreference) {
        context.profileDataStore.edit { prefs ->
            prefs[KEY_THEME_PREF] = theme.name
        }
    }

    suspend fun updateBackupSettings(
        enabled: Boolean? = null,
        wifiOnly: Boolean? = null,
        chargingOnly: Boolean? = null,
        deleteOriginal: Boolean? = null,
        selectedBuckets: Set<String>? = null,
        targetFolderId: Long? = null,
    ) {
        context.profileDataStore.edit { prefs ->
            enabled?.let { prefs[KEY_BACKUP_ENABLED] = it }
            wifiOnly?.let { prefs[KEY_BACKUP_WIFI_ONLY] = it }
            chargingOnly?.let { prefs[KEY_BACKUP_CHARGING_ONLY] = it }
            deleteOriginal?.let { prefs[KEY_BACKUP_DELETE_ORIGINAL] = it }
            selectedBuckets?.let { prefs[KEY_BACKUP_BUCKETS] = it }
            targetFolderId?.let { prefs[KEY_BACKUP_TARGET_FOLDER_ID] = it }
        }
    }

    suspend fun clearAll() {
        context.profileDataStore.edit { it.clear() }
    }

    companion object {
        private val KEY_SERVER_NAME = stringPreferencesKey("server_name")
        private val KEY_LAN_URL = stringPreferencesKey("lan_url")
        private val KEY_TAILSCALE_URL = stringPreferencesKey("tailscale_url")
        private val KEY_QUICK_TUNNEL_URL = stringPreferencesKey("quick_tunnel_url")
        private val KEY_PRIORITY_ORDER = stringPreferencesKey("priority_order")
        private val KEY_NTFY_TOPIC = stringPreferencesKey("ntfy_topic")
        private val KEY_NTFY_POLL_ENABLED = booleanPreferencesKey("ntfy_poll_enabled")
        private val KEY_BIOMETRIC_ENABLED = booleanPreferencesKey("biometric_enabled")
        private val KEY_THEME_PREF = stringPreferencesKey("theme_pref")
        private val KEY_USERNAME = stringPreferencesKey("username")
        private val KEY_USER_ROLE = stringPreferencesKey("user_role")
        private val KEY_DEVICE_ID = longPreferencesKey("device_id")
        private val KEY_DEVICE_NAME = stringPreferencesKey("device_name")
        private val KEY_BACKUP_ENABLED = booleanPreferencesKey("backup_enabled")
        private val KEY_BACKUP_WIFI_ONLY = booleanPreferencesKey("backup_wifi_only")
        private val KEY_BACKUP_CHARGING_ONLY = booleanPreferencesKey("backup_charging_only")
        private val KEY_BACKUP_DELETE_ORIGINAL = booleanPreferencesKey("backup_delete_original")
        private val KEY_BACKUP_BUCKETS = stringSetPreferencesKey("backup_buckets")
        private val KEY_BACKUP_TARGET_FOLDER_ID = longPreferencesKey("backup_target_folder_id")
    }
}
