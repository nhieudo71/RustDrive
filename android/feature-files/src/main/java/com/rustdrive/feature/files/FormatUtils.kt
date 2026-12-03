package com.rustdrive.feature.files

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.rustdrive.core.network.EndpointRoute
import java.util.Locale

fun formatFileSize(bytes: Long): String {
    if (bytes < 1024L) return "$bytes B"
    val kb = bytes / 1024.0
    if (kb < 1024.0) return String.format(Locale.US, "%.1f KB", kb)
    val mb = kb / 1024.0
    if (mb < 1024.0) return String.format(Locale.US, "%.1f MB", mb)
    val gb = mb / 1024.0
    return String.format(Locale.US, "%.2f GB", gb)
}

@Composable
fun ConnectionPill(
    route: EndpointRoute,
    modifier: Modifier = Modifier,
) {
    val (dotColor, bgColor, textColor) = when (route) {
        EndpointRoute.LAN -> Triple(
            Color(0xFF137333),
            Color(0xFFE6F4EA),
            Color(0xFF137333),
        )
        EndpointRoute.TAILSCALE -> Triple(
            Color(0xFF1A73E8),
            Color(0xFFD3E3FD),
            Color(0xFF041E49),
        )
        EndpointRoute.QUICK_TUNNEL -> Triple(
            Color(0xFFA3421E),
            Color(0xFFFFDBD0),
            Color(0xFF3B1204),
        )
        EndpointRoute.OFFLINE -> Triple(
            Color(0xFFB3261E),
            Color(0xFFFCE8E6),
            Color(0xFF410E0B),
        )
    }
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(50),
        color = bgColor,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(dotColor),
            )
            Text(
                text = route.displayLabel,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.SemiBold,
                color = textColor,
            )
        }
    }
}

/**
 * Lightweight Material vector icons avoiding `material-icons-extended` bloat
 * so release APK stays well within the <= 15 MB budget.
 */
object RustDriveIcons {
    val Folder: ImageVector by lazy {
        materialIcon("Folder") {
            moveTo(10f, 4f)
            lineTo(4f, 4f)
            curveTo(2.9f, 4f, 2f, 4.9f, 2f, 6f)
            lineTo(2f, 18f)
            curveTo(2f, 19.1f, 2.9f, 20f, 4f, 20f)
            lineTo(20f, 20f)
            curveTo(21.1f, 20f, 22f, 19.1f, 22f, 18f)
            lineTo(22f, 8f)
            curveTo(22f, 6.9f, 21.1f, 6f, 20f, 6f)
            lineTo(12f, 6f)
            close()
        }
    }

    val File: ImageVector by lazy {
        materialIcon("File") {
            moveTo(14f, 2f)
            lineTo(6f, 2f)
            curveTo(4.9f, 2f, 4f, 2.9f, 4f, 4f)
            lineTo(4f, 20f)
            curveTo(4f, 21.1f, 4.9f, 22f, 6f, 22f)
            lineTo(18f, 22f)
            curveTo(19.1f, 22f, 20f, 21.1f, 20f, 20f)
            lineTo(20f, 8f)
            close()
            moveTo(13f, 9f)
            lineTo(13f, 3.5f)
            lineTo(18.5f, 9f)
            close()
        }
    }

    val Download: ImageVector by lazy {
        materialIcon("Download") {
            moveTo(5f, 20f)
            lineTo(19f, 20f)
            lineTo(19f, 18f)
            lineTo(5f, 18f)
            close()
            moveTo(19f, 9f)
            lineTo(15f, 9f)
            lineTo(15f, 3f)
            lineTo(9f, 3f)
            lineTo(9f, 9f)
            lineTo(5f, 9f)
            lineTo(12f, 16f)
            close()
        }
    }

    val Upload: ImageVector by lazy {
        materialIcon("Upload") {
            moveTo(5f, 20f)
            lineTo(19f, 20f)
            lineTo(19f, 18f)
            lineTo(5f, 18f)
            close()
            moveTo(9f, 16f)
            lineTo(15f, 16f)
            lineTo(15f, 10f)
            lineTo(19f, 10f)
            lineTo(12f, 3f)
            lineTo(5f, 10f)
            lineTo(9f, 10f)
            close()
        }
    }

    val QrCode: ImageVector by lazy {
        materialIcon("QrCode") {
            moveTo(3f, 3f)
            lineTo(11f, 3f)
            lineTo(11f, 11f)
            lineTo(3f, 11f)
            close()
            moveTo(5f, 5f)
            lineTo(5f, 9f)
            lineTo(9f, 9f)
            lineTo(9f, 5f)
            close()
            moveTo(13f, 3f)
            lineTo(21f, 3f)
            lineTo(21f, 11f)
            lineTo(13f, 11f)
            close()
            moveTo(15f, 5f)
            lineTo(15f, 9f)
            lineTo(19f, 9f)
            lineTo(19f, 5f)
            close()
            moveTo(3f, 13f)
            lineTo(11f, 13f)
            lineTo(11f, 21f)
            lineTo(3f, 21f)
            close()
            moveTo(5f, 15f)
            lineTo(5f, 19f)
            lineTo(9f, 19f)
            lineTo(9f, 15f)
            close()
            moveTo(13f, 13f)
            lineTo(16f, 13f)
            lineTo(16f, 16f)
            lineTo(13f, 16f)
            close()
            moveTo(18f, 13f)
            lineTo(21f, 13f)
            lineTo(21f, 21f)
            lineTo(13f, 21f)
            lineTo(13f, 18f)
            lineTo(18f, 18f)
            close()
        }
    }

    val GridView: ImageVector by lazy {
        materialIcon("GridView") {
            moveTo(3f, 3f)
            lineTo(11f, 3f)
            lineTo(11f, 11f)
            lineTo(3f, 11f)
            close()
            moveTo(13f, 3f)
            lineTo(21f, 3f)
            lineTo(21f, 11f)
            lineTo(13f, 11f)
            close()
            moveTo(3f, 13f)
            lineTo(11f, 13f)
            lineTo(11f, 21f)
            lineTo(3f, 21f)
            close()
            moveTo(13f, 13f)
            lineTo(21f, 13f)
            lineTo(21f, 21f)
            lineTo(13f, 21f)
            close()
        }
    }

    val Copy: ImageVector by lazy {
        materialIcon("Copy") {
            moveTo(16f, 1f)
            lineTo(4f, 1f)
            curveTo(2.9f, 1f, 2f, 1.9f, 2f, 3f)
            lineTo(2f, 17f)
            lineTo(4f, 17f)
            lineTo(4f, 3f)
            lineTo(16f, 3f)
            close()
            moveTo(19f, 5f)
            lineTo(8f, 5f)
            curveTo(6.9f, 5f, 6f, 5.9f, 6f, 7f)
            lineTo(6f, 21f)
            curveTo(6f, 22.1f, 6.9f, 23f, 8f, 23f)
            lineTo(19f, 23f)
            curveTo(20.1f, 23f, 21f, 22.1f, 21f, 21f)
            lineTo(21f, 7f)
            curveTo(21f, 5.9f, 20.1f, 5f, 19f, 5f)
            close()
            moveTo(19f, 21f)
            lineTo(8f, 21f)
            lineTo(8f, 7f)
            lineTo(19f, 7f)
            close()
        }
    }

    val Camera: ImageVector by lazy {
        materialIcon("Camera") {
            moveTo(9f, 2f)
            lineTo(7.17f, 4f)
            lineTo(4f, 4f)
            curveTo(2.9f, 4f, 2f, 4.9f, 2f, 6f)
            lineTo(2f, 18f)
            curveTo(2f, 19.1f, 2.9f, 20f, 4f, 20f)
            lineTo(20f, 20f)
            curveTo(21.1f, 20f, 22f, 19.1f, 22f, 18f)
            lineTo(22f, 6f)
            curveTo(22f, 4.9f, 21.1f, 4f, 20f, 4f)
            lineTo(16.83f, 4f)
            lineTo(15f, 2f)
            close()
            moveTo(12f, 17f)
            curveTo(9.24f, 17f, 7f, 14.76f, 7f, 12f)
            curveTo(7f, 9.24f, 9.24f, 7f, 12f, 7f)
            curveTo(14.76f, 7f, 17f, 9.24f, 17f, 12f)
            curveTo(17f, 14.76f, 14.76f, 17f, 12f, 17f)
            close()
        }
    }

    private fun materialIcon(
        name: String,
        block: androidx.compose.ui.graphics.vector.PathBuilder.() -> Unit,
    ): ImageVector = ImageVector.Builder(
        name = name,
        defaultWidth = 24.dp,
        defaultHeight = 24.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
    ).apply {
        path(fill = SolidColor(Color.Black), pathBuilder = block)
    }.build()
}
