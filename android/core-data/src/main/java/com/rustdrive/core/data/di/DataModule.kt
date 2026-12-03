package com.rustdrive.core.data.di

import android.content.Context
import androidx.room.Room
import androidx.work.WorkManager
import com.rustdrive.core.data.SecureTokenStore
import com.rustdrive.core.data.db.BackupRecordDao
import com.rustdrive.core.data.db.NodeDao
import com.rustdrive.core.data.db.OfflineDatabase
import com.rustdrive.core.data.db.OfflineFileDao
import com.rustdrive.core.data.db.PendingUploadDao
import com.rustdrive.core.network.TokenProvider
import dagger.Binds
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.qualifiers.ApplicationContext
import dagger.hilt.components.SingletonComponent
import javax.inject.Singleton

@Module
@InstallIn(SingletonComponent::class)
abstract class DataBindModule {
    @Binds
    @Singleton
    abstract fun bindTokenProvider(impl: SecureTokenStore): TokenProvider
}

@Module
@InstallIn(SingletonComponent::class)
object DataModule {

    @Provides
    @Singleton
    fun provideOfflineDatabase(@ApplicationContext context: Context): OfflineDatabase =
        Room.databaseBuilder(
            context,
            OfflineDatabase::class.java,
            "rustdrive_offline.db",
        ).fallbackToDestructiveMigration().build()

    @Provides
    fun provideNodeDao(db: OfflineDatabase): NodeDao = db.nodeDao()

    @Provides
    fun provideOfflineFileDao(db: OfflineDatabase): OfflineFileDao = db.offlineFileDao()

    @Provides
    fun provideBackupRecordDao(db: OfflineDatabase): BackupRecordDao = db.backupRecordDao()

    @Provides
    fun providePendingUploadDao(db: OfflineDatabase): PendingUploadDao = db.pendingUploadDao()

    @Provides
    @Singleton
    fun provideWorkManager(@ApplicationContext context: Context): WorkManager =
        WorkManager.getInstance(context)
}
