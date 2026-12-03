package com.rustdrive.feature.monitor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.rustdrive.core.network.EndpointRoute
import com.rustdrive.core.network.dto.MetricsHistoryPoint
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ServerScreen(
    onOpenSsh: (lanHost: String?, tailscaleHost: String?) -> Unit = { _, _ -> },
    modifier: Modifier = Modifier,
    viewModel: ServerViewModel = hiltViewModel(),
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val connState by viewModel.connectionState.collectAsStateWithLifecycle()
    val tnumStyle = TextStyle(fontFeatureSettings = "tnum")

    Scaffold(
        modifier = modifier.fillMaxSize(),
        topBar = {
            TopAppBar(
                title = { Text("Server NAS") },
                actions = {
                    OutlinedButton(
                        onClick = {
                            onOpenSsh(
                                state.connectivity?.ssh?.lanHost,
                                state.connectivity?.ssh?.tailscaleHost,
                            )
                        },
                        modifier = Modifier.padding(end = 4.dp),
                    ) {
                        Text("⌨ SSH")
                    }
                    IconButton(onClick = viewModel::refresh) {
                        Icon(Icons.Default.Refresh, contentDescription = "Làm mới")
                    }
                },
            )
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Connection Route Card
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Tuyến kết nối", style = MaterialTheme.typography.titleSmall)
                        RoutePill(connState.activeRoute)
                    }
                    connState.activeBaseUrl?.let { url ->
                        Text(
                            text = url,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    if (connState.vpnConflictWarning) {
                        Surface(
                            color = MaterialTheme.colorScheme.secondaryContainer,
                            shape = MaterialTheme.shapes.small,
                        ) {
                            Row(
                                modifier = Modifier.padding(10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Icon(Icons.Default.Warning, contentDescription = null, modifier = Modifier.size(18.dp))
                                Text(
                                    text = "VPN khác đang bật — không thể nối Tailscale, đã tự chuyển sang ${connState.activeRoute.displayLabel}.",
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                        }
                    }
                }
            }

            if (state.isAdminDenied) {
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.surfaceContainer,
                    ),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Default.Lock, contentDescription = null)
                        Text(
                            text = "Chỉ tài khoản Quản trị viên mới xem được chỉ số phần cứng server.",
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                }
                return@Scaffold
            }

            val stats = state.stats
            if (stats == null) {
                Text(
                    text = state.errorMessage ?: "Đang tải telemetry server...",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                return@Scaffold
            }

            // AC Power Loss Warning Banner
            if (stats.power.onAc == false && stats.power.batteryPresent) {
                Surface(
                    color = MaterialTheme.colorScheme.errorContainer,
                    shape = MaterialTheme.shapes.medium,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        text = "⚡ Mất nguồn AC — Laptop đang chạy bằng pin (${stats.power.batteryPct?.toInt() ?: 0}%)",
                        color = MaterialTheme.colorScheme.onErrorContainer,
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(12.dp),
                    )
                }
            }

            // 2x2 Summary Grid
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                val cpuTempText = stats.cpu.tempPackageC?.let {
                    String.format(Locale.US, "%.1f°C", it)
                } ?: stats.cpu.tempSummary.ifBlank { "N/A" }

                MetricCard(
                    title = "CPU Temp",
                    value = cpuTempText,
                    subtitle = "${stats.cpu.brand.take(18)} · ${String.format(Locale.US, "%.0f%%", stats.cpu.usagePct)}",
                    tnumStyle = tnumStyle,
                    modifier = Modifier.weight(1f),
                )
                val usedMb = stats.memory.usedBytes / (1024 * 1024)
                val totalMb = stats.memory.totalBytes / (1024 * 1024)
                val swapPct = if (stats.memory.swapTotalBytes > 0) {
                    (stats.memory.swapUsedBytes * 100 / stats.memory.swapTotalBytes)
                } else 0L
                MetricCard(
                    title = "RAM",
                    value = "$usedMb / $totalMb MB",
                    subtitle = "Swap $swapPct% · ${String.format(Locale.US, "%.0f%%", stats.memory.usedPct)}",
                    tnumStyle = tnumStyle,
                    modifier = Modifier.weight(1f),
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                val powerTitle = when {
                    stats.power.onAc == true -> "AC · ${stats.power.batteryPct?.toInt()?.let { "$it%" } ?: "Đầy"}"
                    stats.power.onAc == false -> "Pin · ${stats.power.batteryPct?.toInt() ?: 0}%"
                    else -> stats.power.summary.ifBlank { "N/A" }
                }
                MetricCard(
                    title = "Nguồn & Pin",
                    value = powerTitle,
                    subtitle = stats.power.status ?: "N/A",
                    tnumStyle = tnumStyle,
                    modifier = Modifier.weight(1f),
                )
                MetricCard(
                    title = "Uptime",
                    value = formatUptime(stats.uptimeSeconds),
                    subtitle = stats.hostname,
                    tnumStyle = tnumStyle,
                    modifier = Modifier.weight(1f),
                )
            }

            // Disks & SMART
            Text(
                text = "Ổ đĩa & SMART",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
            stats.disks.forEach { disk ->
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                    ),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        val totalGb = disk.totalBytes / (1024.0 * 1024.0 * 1024.0)
                        val smartTemp = disk.smart?.temperatureC?.let { "${it.toInt()}°C" } ?: "N/A"
                        val smartHealth = disk.smart?.healthStatus ?: "UNKNOWN"
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = "${disk.role.uppercase(Locale.US)} ${totalGb.toInt()} GB (${disk.mountPoint})",
                                style = MaterialTheme.typography.titleSmall,
                            )
                            Text(
                                text = "${String.format(Locale.US, "%.0f%%", disk.usedPct)} · $smartTemp [$smartHealth]",
                                style = MaterialTheme.typography.bodySmall.merge(tnumStyle),
                                fontWeight = FontWeight.Medium,
                            )
                        }
                        LinearProgressIndicator(
                            progress = { (disk.usedPct / 100.0).toFloat().coerceIn(0f, 1f) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }

            // 24h / 7d / 30d Chart
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Biểu đồ lịch sử",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("24h", "7d", "30d").forEach { range ->
                        FilterChip(
                            selected = state.selectedRange == range,
                            onClick = { viewModel.selectRange(range) },
                            label = { Text(range) },
                        )
                    }
                }
            }
            TelemetryHistoryChart(points = state.history)

            // Services
            if (stats.services.isNotEmpty()) {
                Text(
                    text = "Dịch vụ hệ thống",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    stats.services.forEach { svc ->
                        Surface(
                            shape = RoundedCornerShape(8.dp),
                            color = if (svc.active) Color(0xFFE6F4EA) else Color(0xFFFCE8E6),
                        ) {
                            Text(
                                text = "${svc.name}: ${svc.state}",
                                color = if (svc.active) Color(0xFF137333) else Color(0xFFB3261E),
                                style = MaterialTheme.typography.labelSmall,
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun MetricCard(
    title: String,
    value: String,
    subtitle: String,
    tnumStyle: TextStyle,
    modifier: Modifier = Modifier,
) {
    Card(
        modifier = modifier,
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        ),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(title, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(
                text = value,
                style = MaterialTheme.typography.titleMedium.merge(tnumStyle),
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall.merge(tnumStyle),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun TelemetryHistoryChart(points: List<MetricsHistoryPoint>) {
    val lineColor = MaterialTheme.colorScheme.primary
    val tempColor = MaterialTheme.colorScheme.secondary
    val warnColor = MaterialTheme.colorScheme.error

    Card(
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        ),
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            if (points.size < 2) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(120.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Chưa đủ điểm dữ liệu lịch sử",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            } else {
                Canvas(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(140.dp),
                ) {
                    val w = size.width
                    val h = size.height
                    val warnY = h * (1f - (85f / 100f))
                    drawLine(
                        color = warnColor.copy(alpha = 0.6f),
                        start = Offset(0f, warnY),
                        end = Offset(w, warnY),
                        strokeWidth = 2f,
                        pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 10f)),
                    )

                    val cpuPath = Path()
                    val tempPath = Path()
                    var hasTemp = false

                    points.forEachIndexed { i, p ->
                        val x = (i.toFloat() / (points.size - 1).coerceAtLeast(1)) * w
                        val cpuY = h * (1f - (p.cpuPctAvg.toFloat().coerceIn(0f, 100f) / 100f))
                        if (i == 0) cpuPath.moveTo(x, cpuY) else cpuPath.lineTo(x, cpuY)

                        val temp = p.cpuTempMax
                        if (temp != null) {
                            val tempY = h * (1f - (temp.toFloat().coerceIn(0f, 100f) / 100f))
                            if (!hasTemp) {
                                tempPath.moveTo(x, tempY)
                                hasTemp = true
                            } else {
                                tempPath.lineTo(x, tempY)
                            }
                        }
                    }

                    drawPath(cpuPath, color = lineColor, style = Stroke(width = 4f, cap = StrokeCap.Round))
                    if (hasTemp) {
                        drawPath(tempPath, color = tempColor, style = Stroke(width = 4f, cap = StrokeCap.Round))
                    }
                }
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text("CPU % (xanh) · CPU Temp °C (đồng) · Ngưỡng 85°C (đứt)", style = MaterialTheme.typography.labelSmall)
                }
            }
        }
    }
}

@Composable
private fun RoutePill(route: EndpointRoute) {
    val (bg, fg) = when (route) {
        EndpointRoute.LAN -> Color(0xFFE6F4EA) to Color(0xFF137333)
        EndpointRoute.TAILSCALE -> Color(0xFFD3E3FD) to Color(0xFF041E49)
        EndpointRoute.QUICK_TUNNEL -> Color(0xFFFFDBD0) to Color(0xFF3B1204)
        EndpointRoute.OFFLINE -> Color(0xFFFCE8E6) to Color(0xFF410E0B)
    }
    Surface(shape = RoundedCornerShape(50), color = bg) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(fg),
            )
            Text(route.displayLabel, color = fg, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold)
        }
    }
}

private fun formatUptime(seconds: Long): String {
    val days = seconds / 86400
    val hours = (seconds % 86400) / 3600
    val mins = (seconds % 3600) / 60
    return when {
        days > 0 -> "$days ngày $hours giờ"
        hours > 0 -> "$hours giờ $mins phút"
        else -> "$mins phút"
    }
}

/**
 * Compatibility wrapper preserved from Phase 1.
 */
@Composable
fun MonitorScreen(
    modifier: Modifier = Modifier,
    onOpenSsh: (String?, String?) -> Unit = { _, _ -> },
) {
    ServerScreen(onOpenSsh = onOpenSsh, modifier = modifier)
}
