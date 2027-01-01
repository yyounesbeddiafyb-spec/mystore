package dz.mystore.core.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp

object MyStoreColors {
    // Elfakher Boutique Signature Tokens
    val Obsidian = Color(0xFF0F172A)
    val ObsidianElevated = Color(0xFF1E293B)
    val WarmAlabaster = Color(0xFFF5F2EC)
    val IvoryCard = Color(0xFFFFFFFF)
    val WarmBorder = Color(0xFFE5DFD3)
    val InputFill = Color(0xFFFAF8F4)
    val ChampagneGold = Color(0xFFC59B43)
    val ChampagneSoft = Color(0xFFFBF4E4)
    val AtelierEmerald = Color(0xFF0F6354)
    val EmeraldSoft = Color(0xFFE6F4F0)
    val Sapphire = Color(0xFF1D4ED8)
    val SapphireSoft = Color(0xFFEAF0FC)
    val Plum = Color(0xFF7C3AED)
    val PlumSoft = Color(0xFFF3ECFF)
    val AmberSoft = Color(0xFFFEF3C7)
    val RoseSoft = Color(0xFFFFE4E6)
    val SlateInk = Color(0xFF0F172A)
    val MutedInk = Color(0xFF64748B)

    // Backwards-compatible aliases used across existing modules
    val WorkerPrimary = AtelierEmerald
    val WorkerSecondary = Sapphire
    val WorkerBackground = WarmAlabaster
    val WorkerSurface = IvoryCard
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
    primary = MyStoreColors.AtelierEmerald,
    onPrimary = Color.White,
    primaryContainer = MyStoreColors.EmeraldSoft,
    onPrimaryContainer = MyStoreColors.Obsidian,
    secondary = MyStoreColors.ChampagneGold,
    onSecondary = MyStoreColors.Obsidian,
    secondaryContainer = MyStoreColors.ChampagneSoft,
    onSecondaryContainer = MyStoreColors.Obsidian,
    tertiary = MyStoreColors.Sapphire,
    onTertiary = Color.White,
    tertiaryContainer = MyStoreColors.SapphireSoft,
    background = MyStoreColors.WarmAlabaster,
    onBackground = MyStoreColors.SlateInk,
    surface = MyStoreColors.IvoryCard,
    onSurface = MyStoreColors.SlateInk,
    surfaceVariant = MyStoreColors.InputFill,
    onSurfaceVariant = MyStoreColors.MutedInk,
    outline = MyStoreColors.WarmBorder,
    error = MyStoreColors.DangerRed,
    errorContainer = MyStoreColors.RoseSoft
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

private val ElfakherShapes = Shapes(
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(22.dp),
    extraLarge = RoundedCornerShape(28.dp)
)

@Composable
fun MyStoreTheme(
    isAdminGlassMode: Boolean = false,
    content: @Composable () -> Unit
) {
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
        MaterialTheme(
            colorScheme = if (isAdminGlassMode) AdminDarkScheme else WorkerLightScheme,
            shapes = ElfakherShapes,
            content = content
        )
    }
}
