package com.rustdrive.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Bảng màu ngữ nghĩa cho màn hình giám sát Server (nhiệt độ, SMART, pin/AC, tunnel).
 * Khớp 1:1 với các biến `--status-ok`, `--status-warn`, `--status-danger` trong tokens.css.
 */
@Immutable
data class RustDriveStatusColors(
    val ok: Color,
    val onOk: Color,
    val okContainer: Color,
    val okBorder: Color,
    val warn: Color,
    val onWarn: Color,
    val warnContainer: Color,
    val warnBorder: Color,
    val danger: Color,
    val onDanger: Color,
    val dangerContainer: Color,
    val dangerBorder: Color,
)

private val LightStatusColors = RustDriveStatusColors(
    ok = StatusOkLight,
    onOk = StatusOnOkLight,
    okContainer = StatusOkBgLight,
    okBorder = StatusOkBorderLight,
    warn = StatusWarnLight,
    onWarn = StatusOnWarnLight,
    warnContainer = StatusWarnBgLight,
    warnBorder = StatusWarnBorderLight,
    danger = StatusDangerLight,
    onDanger = StatusOnDangerLight,
    dangerContainer = StatusDangerBgLight,
    dangerBorder = StatusDangerBorderLight,
)

private val DarkStatusColors = RustDriveStatusColors(
    ok = StatusOkDark,
    onOk = StatusOnOkDark,
    okContainer = StatusOkBgDark,
    okBorder = StatusOkBorderDark,
    warn = StatusWarnDark,
    onWarn = StatusOnWarnDark,
    warnContainer = StatusWarnBgDark,
    warnBorder = StatusWarnBorderDark,
    danger = StatusDangerDark,
    onDanger = StatusOnDangerDark,
    dangerContainer = StatusDangerBgDark,
    dangerBorder = StatusDangerBorderDark,
)

val LocalRustDriveStatusColors = staticCompositionLocalOf { LightStatusColors }

private val LightColorScheme = lightColorScheme(
    primary = LightPrimary,
    onPrimary = LightOnPrimary,
    primaryContainer = LightPrimaryContainer,
    onPrimaryContainer = LightOnPrimaryContainer,
    secondary = LightSecondary,
    onSecondary = LightOnSecondary,
    secondaryContainer = LightSecondaryContainer,
    onSecondaryContainer = LightOnSecondaryContainer,
    tertiary = LightTertiary,
    onTertiary = LightOnTertiary,
    tertiaryContainer = LightTertiaryContainer,
    onTertiaryContainer = LightOnTertiaryContainer,
    background = LightBackground,
    onBackground = LightOnBackground,
    surface = LightSurface,
    onSurface = LightOnSurface,
    surfaceVariant = LightSurfaceVariant,
    onSurfaceVariant = LightOnSurfaceVariant,
    surfaceContainerLowest = LightSurfaceContainerLowest,
    surfaceContainerLow = LightSurfaceContainerLow,
    surfaceContainer = LightSurfaceContainer,
    surfaceContainerHigh = LightSurfaceContainerHigh,
    surfaceContainerHighest = LightSurfaceContainerHighest,
    outline = LightOutline,
    outlineVariant = LightOutlineVariant,
    scrim = LightScrim,
    error = LightError,
    onError = LightOnError,
    errorContainer = LightErrorContainer,
    onErrorContainer = LightOnErrorContainer,
)

private val DarkColorScheme = darkColorScheme(
    primary = DarkPrimary,
    onPrimary = DarkOnPrimary,
    primaryContainer = DarkPrimaryContainer,
    onPrimaryContainer = DarkOnPrimaryContainer,
    secondary = DarkSecondary,
    onSecondary = DarkOnSecondary,
    secondaryContainer = DarkSecondaryContainer,
    onSecondaryContainer = DarkOnSecondaryContainer,
    tertiary = DarkTertiary,
    onTertiary = DarkOnTertiary,
    tertiaryContainer = DarkTertiaryContainer,
    onTertiaryContainer = DarkOnTertiaryContainer,
    background = DarkBackground,
    onBackground = DarkOnBackground,
    surface = DarkSurface,
    onSurface = DarkOnSurface,
    surfaceVariant = DarkSurfaceVariant,
    onSurfaceVariant = DarkOnSurfaceVariant,
    surfaceContainerLowest = DarkSurfaceContainerLowest,
    surfaceContainerLow = DarkSurfaceContainerLow,
    surfaceContainer = DarkSurfaceContainer,
    surfaceContainerHigh = DarkSurfaceContainerHigh,
    surfaceContainerHighest = DarkSurfaceContainerHighest,
    outline = DarkOutline,
    outlineVariant = DarkOutlineVariant,
    scrim = DarkScrim,
    error = DarkError,
    onError = DarkOnError,
    errorContainer = DarkErrorContainer,
    onErrorContainer = DarkOnErrorContainer,
)

/**
 * Thang bo góc 8dp - 16dp - 24dp đồng bộ với tokens.css.
 */
val RustDriveShapes = Shapes(
    extraSmall = RoundedCornerShape(4.dp),
    small = RoundedCornerShape(8.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(24.dp),
)

val RustDriveTypography = Typography(
    headlineSmall = TextStyle(
        fontSize = 22.sp,
        lineHeight = 28.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    titleMedium = TextStyle(
        fontSize = 16.sp,
        lineHeight = 24.sp,
        fontWeight = FontWeight.Medium,
    ),
    bodyMedium = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Normal,
    ),
    labelMedium = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Medium,
    ),
)

object RustDriveTheme {
    val statusColors: RustDriveStatusColors
        @Composable
        @ReadOnlyComposable
        get() = LocalRustDriveStatusColors.current
}

/**
 * Theme chính của RustDrive Android (Material 3 + tuỳ chọn Material You trên Android 12+).
 *
 * @param darkTheme Kích hoạt Dark Mode (mặc định theo cấu hình hệ thống).
 * @param dynamicColor Cho phép dùng Material You dynamic color trên Android 12+ (API 31+).
 */
@Composable
fun RustDriveTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    dynamicColor: Boolean = true,
    content: @Composable () -> Unit,
) {
    val colorScheme = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val context = LocalContext.current
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        darkTheme -> DarkColorScheme
        else -> LightColorScheme
    }

    val statusColors = if (darkTheme) DarkStatusColors else LightStatusColors

    CompositionLocalProvider(LocalRustDriveStatusColors provides statusColors) {
        MaterialTheme(
            colorScheme = colorScheme,
            shapes = RustDriveShapes,
            typography = RustDriveTypography,
            content = content,
        )
    }
}
