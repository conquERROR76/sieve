package com.sieve.android.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Exact PC Default Theme ("bykyo" - Black & Gold)
private val SieveBykyoScheme = darkColorScheme(
    primary = BykyoGold,
    onPrimary = BykyoOnGold,
    primaryContainer = Color(0x33FACC15),
    onPrimaryContainer = BykyoGold,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    secondaryContainer = Color(0x29FACC15),
    onSecondaryContainer = BykyoGold,
    tertiary = BykyoGoldDark,
    background = BykyoBg,
    onBackground = BykyoText,
    surface = BykyoSurface,
    onSurface = BykyoText,
    surfaceVariant = BykyoSurfaceAlt,
    onSurfaceVariant = BykyoMuted,
    outline = BykyoBorder,
    error = SieveRed,
)

private val SieveDarkScheme = darkColorScheme(
    primary = SieveBlue,
    onPrimary = Color.White,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    tertiary = SieveAmber,
    background = SieveBgDark,
    onBackground = SieveTextDark,
    surface = SieveSurfaceDark,
    onSurface = SieveTextDark,
    surfaceVariant = SieveSurfaceAltDark,
    onSurfaceVariant = SieveMutedDark,
    outline = SieveBorderDark,
    error = SieveRed,
)

private val SieveAmoledScheme = darkColorScheme(
    primary = SieveBlue,
    onPrimary = Color.White,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    tertiary = SieveAmber,
    background = SieveBgAmoled,
    onBackground = SieveTextDark,
    surface = SieveSurfaceAmoled,
    onSurface = SieveTextDark,
    surfaceVariant = SieveSurfaceAltAmoled,
    onSurfaceVariant = SieveMutedDark,
    outline = SieveBorderAmoled,
    error = SieveRed,
)

private val SieveLightScheme = lightColorScheme(
    primary = SieveBlueDark,
    onPrimary = Color.White,
    secondary = Color(0xFF16A34A),
    onSecondary = Color.White,
    tertiary = Color(0xFFD97706),
    background = SieveBgLight,
    onBackground = SieveTextLight,
    surface = SieveSurfaceLight,
    onSurface = SieveTextLight,
    surfaceVariant = SieveSurfaceAltLight,
    onSurfaceVariant = SieveMutedLight,
    outline = SieveBorderLight,
    error = Color(0xFFDC2626),
)

@Composable
fun SieveTheme(
    themeMode: String = "bykyo",
    content: @Composable () -> Unit
) {
    val scheme = when (themeMode) {
        "dark" -> SieveDarkScheme
        "amoled" -> SieveAmoledScheme
        "light" -> SieveLightScheme
        else -> SieveBykyoScheme
    }
    MaterialTheme(
        colorScheme = scheme,
        typography = Typography,
        content = content
    )
}
