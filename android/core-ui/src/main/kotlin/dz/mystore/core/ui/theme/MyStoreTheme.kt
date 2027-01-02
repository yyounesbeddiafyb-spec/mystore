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

    // Admin Glassmorphism Deep Obsidian/Indigo Palette (backwards-compatible)
    val AdminBgTop = Color(0xFF0B1120)
    val AdminBgBottom = Color(0xFF131C31)
    val GlassSurface = Color(0x28FFFFFF)
    val GlassSurfaceFallback = Color(0xCC1E293B)
    val GlassBorder = Color(0x3DFFFFFF)
    val GoldAccent = Color(0xFFF59E0B)
    val CyanAccent = Color(0xFF38BDF8)
    val EmeraldGlow = Color(0xFF10B981)
    val RoseGlow = Color(0xFFF43F5E)

    // Elfakher Executive Suite Tokens (Obsidian & Champagne Gold)
    val AdminCanvas = Color(0xFF090D16)
    val AdminSurface = Color(0xFF111827)
    val AdminSurfaceElevated = Color(0xFF172033)
    val AdminSurfaceSubtle = Color(0xFF0D1422)
    val AdminHairline = Color(0xFF232F46)
    val AdminHairlineGold = Color(0x52D9B25F)
    val AdminGold = Color(0xFFD9B25F)
    val AdminGoldSoft = Color(0x22D9B25F)
    val AdminEmerald = Color(0xFF10B981)
    val AdminEmeraldSoft = Color(0x1F10B981)
    val AdminRose = Color(0xFFF43F5E)
    val AdminRoseSoft = Color(0x1FF43F5E)
    val AdminSky = Color(0xFF60A5FA)
    val AdminSkySoft = Color(0x1F60A5FA)
    val AdminViolet = Color(0xFFA78BFA)
    val AdminVioletSoft = Color(0x1FA78BFA)
    val AdminTextPrimary = Color(0xFFF8FAFC)
    val AdminTextSecondary = Color(0xFF94A3B8)
    val AdminTextMuted = Color(0xFF64748B)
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
    primary = MyStoreColors.AdminGold,
    onPrimary = Color(0xFF171104),
    primaryContainer = Color(0xFF2A2315),
    onPrimaryContainer = MyStoreColors.AdminGold,
    secondary = MyStoreColors.AdminEmerald,
    onSecondary = Color(0xFF041D15),
    secondaryContainer = Color(0xFF102821),
    onSecondaryContainer = MyStoreColors.AdminEmerald,
    tertiary = MyStoreColors.AdminSky,
    onTertiary = Color(0xFF071A30),
    tertiaryContainer = Color(0xFF11233A),
    onTertiaryContainer = MyStoreColors.AdminSky,
    background = MyStoreColors.AdminCanvas,
    onBackground = MyStoreColors.AdminTextPrimary,
    surface = MyStoreColors.AdminSurface,
    onSurface = MyStoreColors.AdminTextPrimary,
    surfaceVariant = MyStoreColors.AdminSurfaceSubtle,
    onSurfaceVariant = MyStoreColors.AdminTextSecondary,
    surfaceContainerLowest = MyStoreColors.AdminCanvas,
    surfaceContainerLow = Color(0xFF0D1320),
    surfaceContainer = MyStoreColors.AdminSurface,
    surfaceContainerHigh = MyStoreColors.AdminSurfaceElevated,
    surfaceContainerHighest = Color(0xFF1E293E),
    outline = MyStoreColors.AdminHairline,
    outlineVariant = Color(0xFF1B2538),
    error = MyStoreColors.AdminRose,
    onError = Color.White,
    errorContainer = Color(0xFF31121B),
    onErrorContainer = Color(0xFFFDA4AF)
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
