package dz.mystore.core.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import dz.mystore.core.model.AdminThemeStyle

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

    // Legacy aliases preserved for backwards compatibility
    val AdminBgTop = Color(0xFF0B1120)
    val AdminBgBottom = Color(0xFF131C31)
    val GlassSurface = Color(0x28FFFFFF)
    val GlassSurfaceFallback = Color(0xCC1E293B)
    val GlassBorder = Color(0x3DFFFFFF)
    val GoldAccent = Color(0xFFF59E0B)
    val CyanAccent = Color(0xFF38BDF8)
    val EmeraldGlow = Color(0xFF10B981)
    val RoseGlow = Color(0xFFF43F5E)

    // Default Royal Obsidian static tokens (for fallback references)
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

/** Complete theme palette powering all 3 Admin themes dynamically via [LocalAdminPalette]. */
data class AdminPalette(
    val style: AdminThemeStyle,
    val isDark: Boolean,
    val canvas: Color,
    val surface: Color,
    val surfaceTop: Color,
    val surfaceElevated: Color,
    val surfaceSubtle: Color,
    val hairline: Color,
    val hairlineGold: Color,
    val gold: Color,
    val goldSoft: Color,
    val onGold: Color,
    val emerald: Color,
    val emeraldSoft: Color,
    val onEmerald: Color,
    val rose: Color,
    val roseSoft: Color,
    val sky: Color,
    val skySoft: Color,
    val onSky: Color,
    val violet: Color,
    val violetSoft: Color,
    val onViolet: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val heroTop: Color,
    val heroMid: Color,
    val heroBottom: Color,
    val dockSurface: Color,
    val chartGrid: Color,
    val cardElevation: Dp,
    val bannerErrorBg: Color,
    val bannerSuccessBg: Color
)

/** Theme 1 (Default): Crisp Luxury Pearl White — airy silk background, pure white cards, antique gold. */
val PearlWhitePalette = AdminPalette(
    style = AdminThemeStyle.PEARL_WHITE,
    isDark = false,
    canvas = Color(0xFFF6F5F0),
    surface = Color(0xFFFFFFFF),
    surfaceTop = Color(0xFFFFFFFF),
    surfaceElevated = Color(0xFFFFFFFF),
    surfaceSubtle = Color(0xFFF1EFE8),
    hairline = Color(0xFFE5E1D6),
    hairlineGold = Color(0x66B48222),
    gold = Color(0xFFB48222),
    goldSoft = Color(0x1EB48222),
    onGold = Color.White,
    emerald = Color(0xFF0E7A61),
    emeraldSoft = Color(0x180E7A61),
    onEmerald = Color.White,
    rose = Color(0xFFBE123C),
    roseSoft = Color(0x16BE123C),
    sky = Color(0xFF1D4ED8),
    skySoft = Color(0x161D4ED8),
    onSky = Color.White,
    violet = Color(0xFF6D28D9),
    violetSoft = Color(0x166D28D9),
    onViolet = Color.White,
    textPrimary = Color(0xFF0F172A),
    textSecondary = Color(0xFF475569),
    textMuted = Color(0xFF64748B),
    heroTop = Color(0xFFFFFFFF),
    heroMid = Color(0xFFFCFAF5),
    heroBottom = Color(0xFFF7F2E7),
    dockSurface = Color(0xFFFFFFFF),
    chartGrid = Color(0xFFE6E2D8),
    cardElevation = 2.dp,
    bannerErrorBg = Color(0xFFFFF1F2),
    bannerSuccessBg = Color(0xFFECFDF5)
)

/** Theme 2: Royal Obsidian — deep midnight indigo with champagne gold highlights. */
val RoyalObsidianPalette = AdminPalette(
    style = AdminThemeStyle.ROYAL_OBSIDIAN,
    isDark = true,
    canvas = Color(0xFF090D16),
    surface = Color(0xFF111827),
    surfaceTop = Color(0xFF141D2F),
    surfaceElevated = Color(0xFF172033),
    surfaceSubtle = Color(0xFF0D1422),
    hairline = Color(0xFF232F46),
    hairlineGold = Color(0x52D9B25F),
    gold = Color(0xFFD9B25F),
    goldSoft = Color(0x22D9B25F),
    onGold = Color(0xFF171104),
    emerald = Color(0xFF10B981),
    emeraldSoft = Color(0x1F10B981),
    onEmerald = Color(0xFF041D15),
    rose = Color(0xFFF43F5E),
    roseSoft = Color(0x1FF43F5E),
    sky = Color(0xFF60A5FA),
    skySoft = Color(0x1F60A5FA),
    onSky = Color(0xFF071A30),
    violet = Color(0xFFA78BFA),
    violetSoft = Color(0x1FA78BFA),
    onViolet = Color(0xFF150E2C),
    textPrimary = Color(0xFFF8FAFC),
    textSecondary = Color(0xFF94A3B8),
    textMuted = Color(0xFF64748B),
    heroTop = Color(0xFF172136),
    heroMid = Color(0xFF0E1524),
    heroBottom = Color(0xFF0C1220),
    dockSurface = Color(0xFF111827),
    chartGrid = Color(0xFF1F2B40),
    cardElevation = 0.dp,
    bannerErrorBg = Color(0xFF2B1119),
    bannerSuccessBg = Color(0xFF0D261F)
)

/** Theme 3: Atelier Emerald — Elfakher signature deep emerald velvet with satin gold. */
val AtelierEmeraldPalette = AdminPalette(
    style = AdminThemeStyle.ATELIER_EMERALD,
    isDark = true,
    canvas = Color(0xFF061412),
    surface = Color(0xFF0D221E),
    surfaceTop = Color(0xFF102A25),
    surfaceElevated = Color(0xFF13302B),
    surfaceSubtle = Color(0xFF091B18),
    hairline = Color(0xFF1F423B),
    hairlineGold = Color(0x5CE2BC6B),
    gold = Color(0xFFE2BC6B),
    goldSoft = Color(0x24E2BC6B),
    onGold = Color(0xFF1B1404),
    emerald = Color(0xFF2DD4BF),
    emeraldSoft = Color(0x222DD4BF),
    onEmerald = Color(0xFF04221E),
    rose = Color(0xFFFB7185),
    roseSoft = Color(0x22FB7185),
    sky = Color(0xFF67E8F9),
    skySoft = Color(0x1F67E8F9),
    onSky = Color(0xFF06252B),
    violet = Color(0xFFC4B5FD),
    violetSoft = Color(0x1FC4B5FD),
    onViolet = Color(0xFF1B1233),
    textPrimary = Color(0xFFF3FAF8),
    textSecondary = Color(0xFF9AC0B8),
    textMuted = Color(0xFF6A948B),
    heroTop = Color(0xFF13332C),
    heroMid = Color(0xFF0B211C),
    heroBottom = Color(0xFF071714),
    dockSurface = Color(0xFF0D221E),
    chartGrid = Color(0xFF1A3A33),
    cardElevation = 0.dp,
    bannerErrorBg = Color(0xFF2D1419),
    bannerSuccessBg = Color(0xFF0B2F28)
)

fun adminPaletteFor(style: AdminThemeStyle): AdminPalette = when (style) {
    AdminThemeStyle.PEARL_WHITE -> PearlWhitePalette
    AdminThemeStyle.ROYAL_OBSIDIAN -> RoyalObsidianPalette
    AdminThemeStyle.ATELIER_EMERALD -> AtelierEmeraldPalette
}

val LocalAdminPalette = staticCompositionLocalOf { PearlWhitePalette }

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

private val PearlWhiteColorScheme = lightColorScheme(
    primary = PearlWhitePalette.gold,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFF7EED8),
    onPrimaryContainer = Color(0xFF452E04),
    secondary = PearlWhitePalette.emerald,
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFDFF4EE),
    onSecondaryContainer = Color(0xFF05382C),
    tertiary = PearlWhitePalette.sky,
    onTertiary = Color.White,
    tertiaryContainer = Color(0xFFE6EEFE),
    onTertiaryContainer = Color(0xFF0B2A7A),
    background = PearlWhitePalette.canvas,
    onBackground = PearlWhitePalette.textPrimary,
    surface = PearlWhitePalette.surface,
    onSurface = PearlWhitePalette.textPrimary,
    surfaceVariant = PearlWhitePalette.surfaceSubtle,
    onSurfaceVariant = PearlWhitePalette.textSecondary,
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFFAF9F5),
    surfaceContainer = PearlWhitePalette.surface,
    surfaceContainerHigh = Color(0xFFF5F3EC),
    surfaceContainerHighest = Color(0xFFECE9DF),
    outline = PearlWhitePalette.hairline,
    outlineVariant = Color(0xFFEEECE5),
    error = PearlWhitePalette.rose,
    onError = Color.White,
    errorContainer = Color(0xFFFFE4E6),
    onErrorContainer = Color(0xFF881337)
)

private val AdminDarkScheme = darkColorScheme(
    primary = RoyalObsidianPalette.gold,
    onPrimary = RoyalObsidianPalette.onGold,
    primaryContainer = Color(0xFF2A2315),
    onPrimaryContainer = RoyalObsidianPalette.gold,
    secondary = RoyalObsidianPalette.emerald,
    onSecondary = RoyalObsidianPalette.onEmerald,
    secondaryContainer = Color(0xFF102821),
    onSecondaryContainer = RoyalObsidianPalette.emerald,
    tertiary = RoyalObsidianPalette.sky,
    onTertiary = RoyalObsidianPalette.onSky,
    tertiaryContainer = Color(0xFF11233A),
    onTertiaryContainer = RoyalObsidianPalette.sky,
    background = RoyalObsidianPalette.canvas,
    onBackground = RoyalObsidianPalette.textPrimary,
    surface = RoyalObsidianPalette.surface,
    onSurface = RoyalObsidianPalette.textPrimary,
    surfaceVariant = RoyalObsidianPalette.surfaceSubtle,
    onSurfaceVariant = RoyalObsidianPalette.textSecondary,
    surfaceContainerLowest = RoyalObsidianPalette.canvas,
    surfaceContainerLow = Color(0xFF0D1320),
    surfaceContainer = RoyalObsidianPalette.surface,
    surfaceContainerHigh = RoyalObsidianPalette.surfaceElevated,
    surfaceContainerHighest = Color(0xFF1E293E),
    outline = RoyalObsidianPalette.hairline,
    outlineVariant = Color(0xFF1B2538),
    error = RoyalObsidianPalette.rose,
    onError = Color.White,
    errorContainer = Color(0xFF31121B),
    onErrorContainer = Color(0xFFFDA4AF)
)

private val AtelierEmeraldColorScheme = darkColorScheme(
    primary = AtelierEmeraldPalette.gold,
    onPrimary = AtelierEmeraldPalette.onGold,
    primaryContainer = Color(0xFF2D2714),
    onPrimaryContainer = AtelierEmeraldPalette.gold,
    secondary = AtelierEmeraldPalette.emerald,
    onSecondary = AtelierEmeraldPalette.onEmerald,
    secondaryContainer = Color(0xFF0C362F),
    onSecondaryContainer = AtelierEmeraldPalette.emerald,
    tertiary = AtelierEmeraldPalette.sky,
    onTertiary = AtelierEmeraldPalette.onSky,
    tertiaryContainer = Color(0xFF0C3136),
    onTertiaryContainer = AtelierEmeraldPalette.sky,
    background = AtelierEmeraldPalette.canvas,
    onBackground = AtelierEmeraldPalette.textPrimary,
    surface = AtelierEmeraldPalette.surface,
    onSurface = AtelierEmeraldPalette.textPrimary,
    surfaceVariant = AtelierEmeraldPalette.surfaceSubtle,
    onSurfaceVariant = AtelierEmeraldPalette.textSecondary,
    surfaceContainerLowest = AtelierEmeraldPalette.canvas,
    surfaceContainerLow = Color(0xFF091B18),
    surfaceContainer = AtelierEmeraldPalette.surface,
    surfaceContainerHigh = AtelierEmeraldPalette.surfaceElevated,
    surfaceContainerHighest = Color(0xFF183C35),
    outline = AtelierEmeraldPalette.hairline,
    outlineVariant = Color(0xFF16322C),
    error = AtelierEmeraldPalette.rose,
    onError = Color.White,
    errorContainer = Color(0xFF35161D),
    onErrorContainer = Color(0xFFFECDD3)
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
    adminTheme: AdminThemeStyle = AdminThemeStyle.PEARL_WHITE,
    content: @Composable () -> Unit
) {
    val palette = adminPaletteFor(adminTheme)
    val scheme = if (!isAdminGlassMode) {
        WorkerLightScheme
    } else {
        when (adminTheme) {
            AdminThemeStyle.PEARL_WHITE -> PearlWhiteColorScheme
            AdminThemeStyle.ROYAL_OBSIDIAN -> AdminDarkScheme
            AdminThemeStyle.ATELIER_EMERALD -> AtelierEmeraldColorScheme
        }
    }
    CompositionLocalProvider(
        LocalLayoutDirection provides LayoutDirection.Rtl,
        LocalAdminPalette provides palette
    ) {
        MaterialTheme(
            colorScheme = scheme,
            shapes = ElfakherShapes,
            content = content
        )
    }
}
