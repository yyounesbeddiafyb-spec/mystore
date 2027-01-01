package dz.mystore.core.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection

object MyStoreColors {
    // Worker High-Speed Tactile Light Palette
    val WorkerPrimary = Color(0xFF0F766E) // Deep Teal
    val WorkerSecondary = Color(0xFF1D4ED8) // Royal Blue
    val WorkerBackground = Color(0xFFF8FAFC)
    val WorkerSurface = Color(0xFFFFFFFF)
    val DangerRed = Color(0xFFDC2626)
    val WarningAmber = Color(0xFFD97706)
    val SuccessEmerald = Color(0xFF059669)

    // Admin Glassmorphism Deep Obsidian/Indigo Palette
    val AdminBgTop = Color(0xFF0B1120)
    val AdminBgBottom = Color(0xFF131C31)
    val GlassSurface = Color(0x28FFFFFF)
    val GlassSurfaceFallback = Color(0xCC1E293B)
    val GlassBorder = Color(0x3DFFFFFF)
    val GoldAccent = Color(0xFFF59E0B)
    val CyanAccent = Color(0xFF38BDF8)
    val EmeraldGlow = Color(0xFF10B981)
    val RoseGlow = Color(0xFFF43F5E)
}

private val WorkerLightScheme = lightColorScheme(
    primary = MyStoreColors.WorkerPrimary,
    onPrimary = Color.White,
    secondary = MyStoreColors.WorkerSecondary,
    onSecondary = Color.White,
    background = MyStoreColors.WorkerBackground,
    surface = MyStoreColors.WorkerSurface,
    error = MyStoreColors.DangerRed
)

private val AdminDarkScheme = darkColorScheme(
    primary = MyStoreColors.CyanAccent,
    onPrimary = Color(0xFF082F49),
    secondary = MyStoreColors.GoldAccent,
    onSecondary = Color(0xFF451A03),
    background = MyStoreColors.AdminBgTop,
    surface = Color(0xFF1E293B),
    onBackground = Color(0xFFF8FAFC),
    onSurface = Color(0xFFF1F5F9),
    error = MyStoreColors.RoseGlow
)

@Composable
fun MyStoreTheme(
    isAdminGlassMode: Boolean = false,
    content: @Composable () -> Unit
) {
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
        MaterialTheme(
            colorScheme = if (isAdminGlassMode) AdminDarkScheme else WorkerLightScheme,
            content = content
        )
    }
}
