package com.rustdrive.feature.backup

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.work.WorkInfo
import androidx.work.WorkManager
import com.rustdrive.core.data.ServerProfile
import com.rustdrive.core.data.ServerProfileStore
import com.rustdrive.core.data.db.BackupRecordDao
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import javax.inject.Inject

data class BackupUiState(
    val groups: List<MediaTimelineGroup> = emptyList(),
    val albums: List<MediaAlbumSummary> = emptyList(),
    val statusByMediaId: Map<String, String> = emptyMap(),
    val profile: ServerProfile = ServerProfile(),
    val activeUploadCount: Int = 0,
    val isScanning: Boolean = false,
)

@HiltViewModel
class BackupViewModel @Inject constructor(
    private val scanner: MediaStoreScanner,
    private val profileStore: ServerProfileStore,
    private val backupRecordDao: BackupRecordDao,
    private val workManager: WorkManager,
) : ViewModel() {

    private val mediaItemsFlow = MutableStateFlow<List<LocalMediaItem>>(emptyList())
    private val scanningFlow = MutableStateFlow(false)

    val uiState: StateFlow<BackupUiState> = combine(
        mediaItemsFlow,
        backupRecordDao.observeAll(),
        profileStore.profileFlow,
        workManager.getWorkInfosByTagFlow("rustdrive_upload"),
        scanningFlow,
    ) { items, records, profile, uploadWorks, isScanning ->
        val statusMap = records.associate { it.mediaId to it.status }
        val activeUploads = uploadWorks.count {
            it.state == WorkInfo.State.RUNNING || it.state == WorkInfo.State.ENQUEUED
        }
        BackupUiState(
            groups = scanner.groupByDate(items),
            albums = scanner.computeAlbums(items),
            statusByMediaId = statusMap,
            profile = profile,
            activeUploadCount = activeUploads,
            isScanning = isScanning,
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), BackupUiState())

    fun refreshLocalMedia() {
        viewModelScope.launch {
            scanningFlow.value = true
            val items = scanner.scanMedia()
            mediaItemsFlow.value = items
            scanningFlow.value = false
        }
    }

    fun setBackupEnabled(enabled: Boolean) {
        viewModelScope.launch {
            profileStore.updateBackupSettings(enabled = enabled)
            val p = profileStore.current()
            if (enabled) {
                PhotoBackupWorker.schedulePeriodic(workManager, p.backupWifiOnly, p.backupChargingOnly)
                PhotoBackupWorker.runNow(workManager, p.backupWifiOnly, p.backupChargingOnly)
            } else {
                PhotoBackupWorker.cancelPeriodic(workManager)
            }
        }
    }

    fun toggleAlbum(bucketName: String) {
        viewModelScope.launch {
            val current = profileStore.current().backupSelectedBuckets
            val updated = if (bucketName in current) current - bucketName else current + bucketName
            profileStore.updateBackupSettings(selectedBuckets = updated)
        }
    }

    fun setWifiOnly(wifiOnly: Boolean) {
        viewModelScope.launch {
            profileStore.updateBackupSettings(wifiOnly = wifiOnly)
            val p = profileStore.current()
            if (p.backupEnabled) {
                PhotoBackupWorker.schedulePeriodic(workManager, wifiOnly, p.backupChargingOnly)
            }
        }
    }

    fun setChargingOnly(chargingOnly: Boolean) {
        viewModelScope.launch {
            profileStore.updateBackupSettings(chargingOnly = chargingOnly)
            val p = profileStore.current()
            if (p.backupEnabled) {
                PhotoBackupWorker.schedulePeriodic(workManager, p.backupWifiOnly, chargingOnly)
            }
        }
    }

    fun setDeleteOriginal(deleteOriginal: Boolean) {
        viewModelScope.launch {
            profileStore.updateBackupSettings(deleteOriginal = deleteOriginal)
        }
    }

    fun triggerBackupNow() {
        viewModelScope.launch {
            val p = profileStore.current()
            PhotoBackupWorker.runNow(workManager, wifiOnly = false, chargingOnly = false)
            if (p.backupEnabled) {
                PhotoBackupWorker.schedulePeriodic(workManager, p.backupWifiOnly, p.backupChargingOnly)
            }
        }
    }

    fun pauseUploads() {
        workManager.cancelAllWorkByTag("rustdrive_upload")
    }
}
