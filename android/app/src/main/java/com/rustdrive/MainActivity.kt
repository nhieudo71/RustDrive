package com.rustdrive

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import com.rustdrive.core.data.BiometricLockManager
import com.rustdrive.core.data.DriveRepository
import com.rustdrive.core.data.SecureTokenStore
import com.rustdrive.core.data.ServerProfile
import com.rustdrive.core.data.ServerProfileStore
import com.rustdrive.core.data.ThemePreference
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.core.network.QuickTunnelUrlValidator
import com.rustdrive.ui.theme.RustDriveTheme
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch
import javax.inject.Inject

@AndroidEntryPoint
class MainActivity : FragmentActivity() {

    @Inject lateinit var tokenStore: SecureTokenStore
    @Inject lateinit var profileStore: ServerProfileStore
    @Inject lateinit var repository: DriveRepository
    @Inject lateinit var connectionManager: ConnectionManager
    @Inject lateinit var biometricLockManager: BiometricLockManager

    private var pendingShareUris by mutableStateOf<List<Uri>>(emptyList())
    private var deeplinkBanner by mutableStateOf<String?>(null)
    private var pendingQuickTunnelUpdate by mutableStateOf<String?>(null)
    private var biometricUnlocked by mutableStateOf(false)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handleIncomingIntent(intent)

        lifecycleScope.launch {
            if (tokenStore.hasToken()) {
                repository.initializeConnectionFromProfile()
            }
        }

        setContent {
            val isPaired by tokenStore.hasTokenFlow.collectAsStateWithLifecycle(initialValue = false)
            val profile by profileStore.profileFlow.collectAsStateWithLifecycle(initialValue = ServerProfile())

            val darkTheme = when (profile.themePreference) {
                ThemePreference.SYSTEM -> isSystemInDarkTheme()
                ThemePreference.LIGHT -> false
                ThemePreference.DARK -> true
            }

            RustDriveTheme(darkTheme = darkTheme) {
                val requiresUnlock = isPaired && profile.biometricLockEnabled && !biometricUnlocked
                if (requiresUnlock) {
                    LaunchedEffect(Unit) {
                        promptBiometric()
                    }
                    Surface(modifier = Modifier.fillMaxSize()) {
                        Column(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(24.dp),
                            verticalArrangement = Arrangement.Center,
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Icon(
                                imageVector = Icons.Default.Lock,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                            )
                            Spacer(Modifier.height(12.dp))
                            Text("RustDrive đã khóa", style = MaterialTheme.typography.headlineSmall)
                            Spacer(Modifier.height(8.dp))
                            Text(
                                text = "Xác thực sinh trắc học để tiếp tục",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Spacer(Modifier.height(20.dp))
                            Button(onClick = ::promptBiometric) {
                                Text("Mở khóa")
                            }
                        }
                    }
                } else {
                    RustDriveNavHost(
                        isPaired = isPaired,
                        pendingShareUris = pendingShareUris,
                        onConsumeShareUris = { pendingShareUris = emptyList() },
                        deeplinkBanner = deeplinkBanner,
                        onConsumeDeeplinkBanner = { deeplinkBanner = null },
                        repository = repository,
                        connectionManager = connectionManager,
                    )

                    pendingQuickTunnelUpdate?.let { candidateUrl ->
                        AlertDialog(
                            onDismissRequest = { pendingQuickTunnelUpdate = null },
                            title = { Text("Xác nhận cập nhật Quick Tunnel") },
                            text = {
                                Text(
                                    "Ứng dụng nhận được yêu cầu cập nhật địa chỉ Cloudflare Quick Tunnel thành:\n\n$candidateUrl\n\nChỉ chấp nhận nếu đây là URL do chính máy chủ RustDrive của bạn gửi qua ntfy.",
                                )
                            },
                            confirmButton = {
                                Button(
                                    onClick = {
                                        val confirmedUrl = candidateUrl
                                        pendingQuickTunnelUpdate = null
                                        lifecycleScope.launch {
                                            profileStore.updateQuickTunnelUrl(confirmedUrl)
                                            val state = connectionManager.updateQuickTunnelUrl(confirmedUrl)
                                            deeplinkBanner = "Đã cập nhật Quick Tunnel (${state.activeRoute.displayLabel})"
                                        }
                                    },
                                ) {
                                    Text("Cập nhật địa chỉ")
                                }
                            },
                            dismissButton = {
                                TextButton(onClick = { pendingQuickTunnelUpdate = null }) {
                                    Text("Huỷ")
                                }
                            },
                        )
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
    }

    private fun promptBiometric() {
        biometricLockManager.authenticate(
            activity = this,
            onSuccess = { biometricUnlocked = true },
            onError = { /* User cancelled or biometric error; stays locked with Retry button */ },
        )
    }

    @Suppress("DEPRECATION")
    private fun handleIncomingIntent(intent: Intent?) {
        if (intent == null) return
        when (intent.action) {
            Intent.ACTION_SEND -> {
                val uri: Uri? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM)
                }
                if (uri != null) {
                    pendingShareUris = listOf(uri)
                }
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val uris: ArrayList<Uri>? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM)
                }
                if (!uris.isNullOrEmpty()) {
                    pendingShareUris = uris
                }
            }
            Intent.ACTION_VIEW -> {
                val data = intent.data ?: return
                val candidateRaw = when {
                    data.scheme == "rustdrive" && data.host == "tunnel" -> data.getQueryParameter("url")
                    data.scheme == "https" -> data.toString()
                    else -> null
                }
                val validatedUrl = QuickTunnelUrlValidator.isValid(candidateRaw) ?: return
                pendingQuickTunnelUpdate = validatedUrl
            }
        }
    }
}
