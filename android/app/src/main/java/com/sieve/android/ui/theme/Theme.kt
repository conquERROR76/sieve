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

private val SieveEmeraldScheme = darkColorScheme(
    primary = EmeraldAccent,
    onPrimary = Color(0xFF042F2E),
    primaryContainer = Color(0x3310B981),
    onPrimaryContainer = EmeraldAccent,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    tertiary = Color(0xFF34D399),
    background = EmeraldBg,
    onBackground = SieveTextDark,
    surface = EmeraldSurface,
    onSurface = SieveTextDark,
    surfaceVariant = EmeraldSurfaceAlt,
    onSurfaceVariant = EmeraldMuted,
    outline = EmeraldBorder,
    error = SieveRed,
)

private val SieveCrimsonScheme = darkColorScheme(
    primary = CrimsonAccent,
    onPrimary = Color.White,
    primaryContainer = Color(0x33F43F5E),
    onPrimaryContainer = CrimsonAccent,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    tertiary = Color(0xFFFB7185),
    background = CrimsonBg,
    onBackground = SieveTextDark,
    surface = CrimsonSurface,
    onSurface = SieveTextDark,
    surfaceVariant = CrimsonSurfaceAlt,
    onSurfaceVariant = CrimsonMuted,
    outline = CrimsonBorder,
    error = SieveRed,
)

private val SieveVioletScheme = darkColorScheme(
    primary = VioletAccent,
    onPrimary = Color.White,
    primaryContainer = Color(0x33A855F7),
    onPrimaryContainer = VioletAccent,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    tertiary = Color(0xFFC084FC),
    background = VioletBg,
    onBackground = SieveTextDark,
    surface = VioletSurface,
    onSurface = SieveTextDark,
    surfaceVariant = VioletSurfaceAlt,
    onSurfaceVariant = VioletMuted,
    outline = VioletBorder,
    error = SieveRed,
)

private val SieveOceanScheme = darkColorScheme(
    primary = OceanAccent,
    onPrimary = Color(0xFF04212B),
    primaryContainer = Color(0x3306B6D4),
    onPrimaryContainer = OceanAccent,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    tertiary = Color(0xFF22D3EE),
    background = OceanBg,
    onBackground = SieveTextDark,
    surface = OceanSurface,
    onSurface = SieveTextDark,
    surfaceVariant = OceanSurfaceAlt,
    onSurfaceVariant = OceanMuted,
    outline = OceanBorder,
    error = SieveRed,
)

private val SieveSunsetScheme = darkColorScheme(
    primary = SunsetAccent,
    onPrimary = Color(0xFF230E03),
    primaryContainer = Color(0x33F97316),
    onPrimaryContainer = SunsetAccent,
    secondary = SieveGreen,
    onSecondary = Color(0xFF052E16),
    tertiary = Color(0xFFFB923C),
    background = SunsetBg,
    onBackground = SieveTextDark,
    surface = SunsetSurface,
    onSurface = SieveTextDark,
    surfaceVariant = SunsetSurfaceAlt,
    onSurfaceVariant = SunsetMuted,
    outline = SunsetBorder,
    error = SieveRed,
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
        "emerald" -> SieveEmeraldScheme
        "crimson" -> SieveCrimsonScheme
        "violet" -> SieveVioletScheme
        "ocean" -> SieveOceanScheme
        "sunset" -> SieveSunsetScheme
        else -> SieveBykyoScheme
    }
    MaterialTheme(
        colorScheme = scheme,
        typography = Typography,
        content = content
    )
}
