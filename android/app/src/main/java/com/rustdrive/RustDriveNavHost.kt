package com.rustdrive

import android.net.Uri
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.rustdrive.core.data.DriveNode
import com.rustdrive.core.data.DriveRepository
import com.rustdrive.core.network.ConnectionManager
import com.rustdrive.feature.backup.BackupSettingsScreen
import com.rustdrive.feature.backup.PhotosScreen
import com.rustdrive.feature.files.FilesScreen
import com.rustdrive.feature.files.OnboardingScreen
import com.rustdrive.feature.files.PreviewScreen
import com.rustdrive.feature.files.RustDriveIcons
import com.rustdrive.feature.files.ShareIntentBottomSheet
import com.rustdrive.feature.files.SharedScreen
import com.rustdrive.feature.monitor.ServerScreen
import com.rustdrive.feature.monitor.SshScreen
import kotlinx.coroutines.launch

private enum class MainTab(val route: String, val label: String) {
    DRIVE("drive", "Drive"),
    PHOTOS("photos", "Ảnh"),
    SHARED("shared", "Đã chia sẻ"),
    SERVER("server", "Server"),
    ACCOUNT("account", "Tài khoản"),
}

@Composable
fun RustDriveNavHost(
    isPaired: Boolean,
    pendingShareUris: List<Uri>,
    onConsumeShareUris: () -> Unit,
    deeplinkBanner: String?,
    onConsumeDeeplinkBanner: () -> Unit,
    repository: DriveRepository,
    connectionManager: ConnectionManager,
) {
    if (!isPaired) {
        OnboardingScreen(
            onPaired = {
                // Token saved -> `isPaired` becomes true via Flow automatically
            },
        )
        return
    }

    val navController = rememberNavController()
    val backStackEntry by navController.currentBackStackEntryAsState()
    val currentRoute = backStackEntry?.destination?.route
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()

    var previewNode by remember { mutableStateOf<DriveNode?>(null) }
    var sshLanHost by remember { mutableStateOf<String?>(null) }
    var sshTsHost by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(deeplinkBanner) {
        val msg = deeplinkBanner ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(msg)
        onConsumeDeeplinkBanner()
    }

    val showBottomBar = currentRoute in MainTab.entries.map { it.route }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        bottomBar = {
            if (showBottomBar) {
                NavigationBar {
                    MainTab.entries.forEach { tab ->
                        val icon = when (tab) {
                            MainTab.DRIVE -> RustDriveIcons.Folder
                            MainTab.PHOTOS -> Icons.Default.Star
                            MainTab.SHARED -> Icons.Default.Share
                            MainTab.SERVER -> Icons.Default.Info
                            MainTab.ACCOUNT -> Icons.Default.Person
                        }
                        NavigationBarItem(
                            selected = currentRoute == tab.route,
                            onClick = {
                                navController.navigate(tab.route) {
                                    popUpTo(navController.graph.findStartDestination().id) {
                                        saveState = true
                                    }
                                    launchSingleTop = true
                                    restoreState = true
                                }
                            },
                            icon = { Icon(icon, contentDescription = tab.label) },
                            label = { Text(tab.label) },
                        )
                    }
                }
            }
        },
    ) { innerPadding ->
        NavHost(
            navController = navController,
            startDestination = MainTab.DRIVE.route,
            modifier = Modifier.padding(innerPadding),
        ) {
            composable(MainTab.DRIVE.route) {
                FilesScreen(
                    onOpenPreview = { node ->
                        previewNode = node
                        navController.navigate("preview")
                    },
                )
            }
            composable(MainTab.PHOTOS.route) {
                PhotosScreen(
                    onOpenSettings = { navController.navigate("backup_settings") },
                )
            }
            composable(MainTab.SHARED.route) {
                SharedScreen(
                    onOpenOfflinePreview = { node ->
                        previewNode = node
                        navController.navigate("preview")
                    },
                )
            }
            composable(MainTab.SERVER.route) {
                ServerScreen(
                    onOpenSsh = { lan, ts ->
                        sshLanHost = lan
                        sshTsHost = ts
                        navController.navigate("ssh")
                    },
                )
            }
            composable(MainTab.ACCOUNT.route) {
                AccountSettingsScreen(
                    onSignedOut = {
                        // Token cleared -> `isPaired` becomes false automatically
                    },
                )
            }
            composable("preview") {
                val node = previewNode
                if (node != null) {
                    PreviewScreen(
                        node = node,
                        onBack = { navController.popBackStack() },
                    )
                }
            }
            composable("backup_settings") {
                BackupSettingsScreen(
                    onBack = { navController.popBackStack() },
                )
            }
            composable("ssh") {
                SshScreen(
                    lanHost = sshLanHost,
                    tailscaleHost = sshTsHost,
                    onBack = { navController.popBackStack() },
                )
            }
        }
    }

    if (pendingShareUris.isNotEmpty()) {
        ShareIntentBottomSheet(
            uris = pendingShareUris,
            repository = repository,
            connectionManager = connectionManager,
            onDismiss = onConsumeShareUris,
            onUploadStarted = { count ->
                onConsumeShareUris()
                scope.launch {
                    snackbarHostState.showSnackbar("Đang tải lên $count tệp vào RustDrive...")
                }
            },
        )
    }
}
