package me.weishu.kernelsu.ui.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color

fun AppThemeStyle.accentColor(): Color = when (this) {
    AppThemeStyle.ONEUI -> Color(0xFF387AFF)
    AppThemeStyle.DFROOT -> Color(0xFF4EA6FF)
    AppThemeStyle.OCEAN -> Color(0xFF00A9C7)
    AppThemeStyle.SUNSET -> Color(0xFFFF7A45)
    AppThemeStyle.FOREST -> Color(0xFF34B26B)
    AppThemeStyle.VIOLET -> Color(0xFF9A7BFF)
    AppThemeStyle.ROSE -> Color(0xFFFF5D8A)
    AppThemeStyle.MIDNIGHT -> Color(0xFF7AA2FF)
    AppThemeStyle.GOLD -> Color(0xFFE0B04A)
    AppThemeStyle.CRIMSON -> Color(0xFFD1001F)
    AppThemeStyle.NEON -> Color(0xFF00E5A8)
}

fun accentColorArgb(style: AppThemeStyle): Int = when (style) {
    AppThemeStyle.ONEUI -> 0xFF387AFF.toInt()
    AppThemeStyle.DFROOT -> 0xFF4EA6FF.toInt()
    AppThemeStyle.OCEAN -> 0xFF00A9C7.toInt()
    AppThemeStyle.SUNSET -> 0xFFFF7A45.toInt()
    AppThemeStyle.FOREST -> 0xFF34B26B.toInt()
    AppThemeStyle.VIOLET -> 0xFF9A7BFF.toInt()
    AppThemeStyle.ROSE -> 0xFFFF5D8A.toInt()
    AppThemeStyle.MIDNIGHT -> 0xFF7AA2FF.toInt()
    AppThemeStyle.GOLD -> 0xFFE0B04A.toInt()
    AppThemeStyle.CRIMSON -> 0xFFD1001F.toInt()
    AppThemeStyle.NEON -> 0xFF00E5A8.toInt()
}

private data class BootDroidSpec(
    val accent: Color,
    val bgDark: Color,
    val surfaceDark: Color,
    val surfaceHighDark: Color,
    val bgLight: Color,
    val surfaceLight: Color,
    val surfaceHighLight: Color,
)

private fun spec(style: AppThemeStyle): BootDroidSpec = when (style) {
    AppThemeStyle.ONEUI -> BootDroidSpec(Color(0xFF387AFF), Color(0xFF1A1A1C), Color(0xFF141416), Color(0xFF2A2A2D), Color(0xFFF3F3F5), Color(0xFFFCFCFF), Color(0xFFE9E9EC))
    AppThemeStyle.DFROOT -> BootDroidSpec(Color(0xFF4EA6FF), Color(0xFF10141A), Color(0xFF171D26), Color(0xFF232C38), Color(0xFFF8FAFC), Color(0xFFFFFFFF), Color(0xFFE8EEF6))
    AppThemeStyle.OCEAN -> BootDroidSpec(Color(0xFF00A9C7), Color(0xFF09161C), Color(0xFF0F2028), Color(0xFF18313B), Color(0xFFF1FAFC), Color(0xFFFFFFFF), Color(0xFFDDF1F6))
    AppThemeStyle.SUNSET -> BootDroidSpec(Color(0xFFFF7A45), Color(0xFF1A1210), Color(0xFF241816), Color(0xFF33211D), Color(0xFFFFF7F4), Color(0xFFFFFFFF), Color(0xFFFBE7DF))
    AppThemeStyle.FOREST -> BootDroidSpec(Color(0xFF34B26B), Color(0xFF0E1712), Color(0xFF15211A), Color(0xFF1E3026), Color(0xFFF3FAF6), Color(0xFFFFFFFF), Color(0xFFE2F1E8))
    AppThemeStyle.VIOLET -> BootDroidSpec(Color(0xFF9A7BFF), Color(0xFF14121B), Color(0xFF1C1927), Color(0xFF282337), Color(0xFFF8F6FF), Color(0xFFFFFFFF), Color(0xFFEAE6F8))
    AppThemeStyle.ROSE -> BootDroidSpec(Color(0xFFFF5D8A), Color(0xFF1A1216), Color(0xFF24181E), Color(0xFF34222B), Color(0xFFFFF6F8), Color(0xFFFFFFFF), Color(0xFFF8E5EB))
    AppThemeStyle.MIDNIGHT -> BootDroidSpec(Color(0xFF7AA2FF), Color(0xFF0B1020), Color(0xFF121A2E), Color(0xFF1B2742), Color(0xFFF5F7FF), Color(0xFFFFFFFF), Color(0xFFE4E9F8))
    AppThemeStyle.GOLD -> BootDroidSpec(Color(0xFFE0B04A), Color(0xFF18140D), Color(0xFF221D13), Color(0xFF312A1A), Color(0xFFFFFBF0), Color(0xFFFFFFFF), Color(0xFFF5ECD2))
    AppThemeStyle.CRIMSON -> BootDroidSpec(Color(0xFFD1001F), Color(0xFF1A1012), Color(0xFF241416), Color(0xFF341C20), Color(0xFFFFF6F7), Color(0xFFFFFFFF), Color(0xFFF8E6E9))
    AppThemeStyle.NEON -> BootDroidSpec(Color(0xFF00E5A8), Color(0xFF081412), Color(0xFF0F1F1B), Color(0xFF18302A), Color(0xFFF2FFFB), Color(0xFFFFFFFF), Color(0xFFDDF7EE))
}

fun oneUiColorScheme(
    style: AppThemeStyle,
    dark: Boolean,
    amoled: Boolean,
    monochrome: Boolean,
): ColorScheme {
    val s = spec(style)
    val accent = if (monochrome) {
        if (dark) Color(0xFFDADADA) else Color(0xFF444444)
    } else {
        s.accent
    }
    val bg = when {
        amoled && dark -> Color(0xFF000000)
        dark -> s.bgDark
        else -> s.bgLight
    }
    val surface = when {
        amoled && dark -> Color(0xFF000000)
        dark -> s.surfaceDark
        else -> s.surfaceLight
    }
    val surfaceHigh = when {
        amoled && dark -> Color(0xFF111111)
        dark -> s.surfaceHighDark
        else -> s.surfaceHighLight
    }
    val onBg = if (dark) Color(0xFFF3F3F5) else Color(0xFF010102)
    val onSurfaceVariant = if (dark) Color(0xFFA3A3A7) else Color(0xFF636368)
    val outline = if (dark) Color(0xFF7A7A7E) else Color(0xFFB7B7BB)
    val outlineVariant = if (dark) Color(0xFF4A4A4D) else Color(0xFFCCCCCE)

    return if (dark) {
        darkColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryContainer = surfaceHigh,
            onPrimaryContainer = accent,
            secondary = accent,
            onSecondary = Color.White,
            secondaryContainer = surfaceHigh,
            onSecondaryContainer = onBg,
            tertiary = accent,
            onTertiary = Color.White,
            tertiaryContainer = surfaceHigh,
            onTertiaryContainer = onBg,
            error = Color(0xFFD93E36),
            onError = Color.White,
            errorContainer = Color(0xFF691815),
            onErrorContainer = Color(0xFFFFDAD6),
            background = bg,
            onBackground = onBg,
            surface = bg,
            onSurface = onBg,
            surfaceVariant = surfaceHigh,
            onSurfaceVariant = onSurfaceVariant,
            outline = outline,
            outlineVariant = outlineVariant,
            surfaceContainerLowest = Color.Black.takeIf { amoled && dark } ?: surface,
            surfaceContainerLow = Color.Black.takeIf { amoled && dark } ?: surface,
            surfaceContainer = surfaceHigh,
            surfaceContainerHigh = surfaceHigh,
            surfaceContainerHighest = if (amoled && dark) Color(0xFF1A1A1A) else Color(0xFF404043),
            surfaceDim = Color.Black.takeIf { amoled && dark } ?: surface,
            surfaceBright = surfaceHigh,
        )
    } else {
        lightColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryContainer = surfaceHigh,
            onPrimaryContainer = accent,
            secondary = accent,
            onSecondary = Color.White,
            secondaryContainer = surfaceHigh,
            onSecondaryContainer = Color(0xFF1A1A1A),
            tertiary = accent,
            onTertiary = Color.White,
            tertiaryContainer = surfaceHigh,
            onTertiaryContainer = Color(0xFF1A1A1A),
            error = Color(0xFFD93E36),
            onError = Color.White,
            errorContainer = Color(0xFFFFDAD6),
            onErrorContainer = Color(0xFF410002),
            background = bg,
            onBackground = onBg,
            surface = bg,
            onSurface = onBg,
            surfaceVariant = surfaceHigh,
            onSurfaceVariant = onSurfaceVariant,
            outline = outline,
            outlineVariant = outlineVariant,
            surfaceContainerLowest = surface,
            surfaceContainerLow = bg,
            surfaceContainer = surfaceHigh,
            surfaceContainerHigh = surfaceHigh,
            surfaceContainerHighest = Color(0xFFCCCCCE),
        )
    }
}
