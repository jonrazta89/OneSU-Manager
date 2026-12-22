package me.weishu.kernelsu.ui.theme

import android.app.Activity
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowInsetsControllerCompat
import me.weishu.kernelsu.ui.webui.MonetColorsProvider
import top.yukonga.miuix.kmp.theme.ColorSchemeMode
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.theme.ThemeController as MiuixThemeController

@Composable
fun MaterialKernelSUTheme(
    appSettings: AppSettings,
    content: @Composable () -> Unit
) {
    val context = LocalContext.current
    val systemDarkTheme = isSystemInDarkTheme()
    val darkTheme = appSettings.colorMode.isDark || (appSettings.colorMode.isSystem && systemDarkTheme)
    val amoledMode = appSettings.colorMode.isAmoled

    // OneSU/1Root-style theme (BootDroid preset schemes)
    val colorScheme = oneUiColorScheme(
        style = appSettings.appThemeStyle,
        dark = darkTheme,
        amoled = amoledMode,
        monochrome = appSettings.monochrome,
    )

    LaunchedEffect(darkTheme) {
        val window = (context as? Activity)?.window ?: return@LaunchedEffect
        WindowInsetsControllerCompat(window, window.decorView).apply {
            isAppearanceLightStatusBars = !darkTheme
            isAppearanceLightNavigationBars = !darkTheme
        }
    }

    val animatedColorScheme = colorScheme.animateAsState()

    val miuixController = remember(appSettings, darkTheme) {
        MiuixThemeController(
            colorSchemeMode = when {
                darkTheme -> ColorSchemeMode.Dark
                else -> ColorSchemeMode.Light
            },
            keyColor = if (appSettings.monochrome) null else appSettings.appThemeStyle.accentColor(),
            isDark = darkTheme,
        )
    }

    MaterialExpressiveTheme(
        colorScheme = animatedColorScheme,
        motionScheme = MotionScheme.expressive(),
        typography = Typography,
        content = {
            MonetColorsProvider.UpdateCss(colorScheme)
            MiuixTheme(controller = miuixController) {
                val miuixColors = top.yukonga.miuix.kmp.theme.MiuixTheme.colorScheme
                val amoledBlack = appSettings.colorMode.isAmoled && darkTheme
                if (amoledBlack) {
                    MiuixTheme(colors = miuixColors.copy(background = androidx.compose.ui.graphics.Color.Black, surface = androidx.compose.ui.graphics.Color.Black)) {
                        content()
                    }
                } else {
                    content()
                }
            }
        }
    )
}
