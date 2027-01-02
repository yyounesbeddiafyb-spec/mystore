package dz.mystore.feature.admin

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dz.mystore.core.model.AdminThemeStyle
import dz.mystore.core.model.UserRole
import dz.mystore.core.ui.theme.LocalAdminPalette
import dz.mystore.core.ui.theme.adminPaletteFor

/** Crisp elevated executive card adapting cleanly to all 3 Admin themes. */
@Composable
fun AdminLuxuryCard(
    modifier: Modifier = Modifier,
    accentColor: Color? = null,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit
) {
    val p = LocalAdminPalette.current
    val shape = RoundedCornerShape(22.dp)
    val borderBrush = if (accentColor != null) {
        Brush.linearGradient(
            listOf(
                accentColor.copy(alpha = if (p.isDark) 0.34f else 0.38f),
                p.hairline
            )
        )
    } else {
        Brush.linearGradient(
            listOf(p.hairline, p.hairline.copy(alpha = if (p.isDark) 0.65f else 0.90f))
        )
    }
    val innerContent: @Composable () -> Unit = {
        val bgMod = if (p.isDark) {
            Modifier.background(Brush.verticalGradient(listOf(p.surfaceTop, p.surface)))
        } else {
            Modifier
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .then(bgMod)
                .padding(contentPadding),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            content = content
        )
    }

    if (onClick != null) {
        Surface(
            onClick = onClick,
            shape = shape,
            color = p.surface,
            border = BorderStroke(1.dp, borderBrush),
            shadowElevation = p.cardElevation,
            modifier = modifier,
            content = innerContent
        )
    } else {
        Surface(
            shape = shape,
            color = p.surface,
            border = BorderStroke(1.dp, borderBrush),
            shadowElevation = p.cardElevation,
            modifier = modifier,
            content = innerContent
        )
    }
}

/** Statement executive hero card with subtle radial glow tuned for light & dark themes. */
@Composable
fun AdminHeroCard(
    modifier: Modifier = Modifier,
    accentColor: Color? = null,
    content: @Composable ColumnScope.() -> Unit
) {
    val p = LocalAdminPalette.current
    val effAccent = accentColor ?: p.gold
    val shape = RoundedCornerShape(26.dp)
    Surface(
        shape = shape,
        color = p.heroTop,
        border = BorderStroke(
            1.dp,
            Brush.linearGradient(
                listOf(
                    effAccent.copy(alpha = if (p.isDark) 0.48f else 0.44f),
                    p.hairline
                )
            )
        ),
        shadowElevation = if (p.isDark) 0.dp else 2.dp,
        modifier = modifier
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(Brush.linearGradient(listOf(p.heroTop, p.heroMid, p.heroBottom)))
        ) {
            Canvas(modifier = Modifier.matchParentSize()) {
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            effAccent.copy(alpha = if (p.isDark) 0.22f else 0.11f),
                            Color.Transparent
                        ),
                        center = Offset(size.width * 0.14f, size.height * 0.12f),
                        radius = size.maxDimension * 0.72f
                    ),
                    center = Offset(size.width * 0.14f, size.height * 0.12f),
                    radius = size.maxDimension * 0.72f
                )
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                content = content
            )
        }
    }
}

/** Squircle vector icon badge with soft tinted background and hairline ring. */
@Composable
fun AdminIconBadge(
    icon: ImageVector,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 40.dp,
    iconSize: Dp = 20.dp
) {
    val p = LocalAdminPalette.current
    Surface(
        shape = RoundedCornerShape(13.dp),
        color = tint.copy(alpha = if (p.isDark) 0.15f else 0.11f),
        border = BorderStroke(1.dp, tint.copy(alpha = if (p.isDark) 0.30f else 0.25f)),
        modifier = modifier.size(size)
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = tint,
                modifier = Modifier.size(iconSize)
            )
        }
    }
}

/** Circular monogram avatar badge for tailors, workers, and admins. */
@Composable
fun AdminAvatarBadge(
    name: String,
    accent: Color? = null,
    size: Dp = 42.dp
) {
    val p = LocalAdminPalette.current
    val effAccent = accent ?: p.gold
    val initial = name.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "؟"
    Surface(
        shape = CircleShape,
        color = effAccent.copy(alpha = if (p.isDark) 0.16f else 0.12f),
        border = BorderStroke(1.dp, effAccent.copy(alpha = 0.38f)),
        modifier = Modifier.size(size)
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(
                text = initial,
                color = effAccent,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Black
            )
        }
    }
}

/** Sleek rounded status/category pill with optional leading vector icon. */
@Composable
fun AdminStatusPill(
    label: String,
    color: Color,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null
) {
    val p = LocalAdminPalette.current
    Surface(
        shape = RoundedCornerShape(50),
        color = color.copy(alpha = if (p.isDark) 0.15f else 0.11f),
        border = BorderStroke(1.dp, color.copy(alpha = if (p.isDark) 0.32f else 0.28f)),
        modifier = modifier
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            if (icon != null) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = color,
                    modifier = Modifier.size(13.dp)
                )
            }
            Text(
                text = label,
                color = color,
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

/** Clean executive section heading with optional icon badge and trailing action/pill. */
@Composable
fun AdminSectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    icon: ImageVector? = null,
    accent: Color? = null,
    trailing: @Composable (() -> Unit)? = null
) {
    val p = LocalAdminPalette.current
    val effAccent = accent ?: p.gold
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.weight(1f)
        ) {
            if (icon != null) {
                AdminIconBadge(icon = icon, tint = effAccent, size = 34.dp, iconSize = 18.dp)
            }
            Column {
                Text(
                    text = title,
                    color = p.textPrimary,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.ExtraBold
                )
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        text = subtitle,
                        color = p.textSecondary,
                        style = MaterialTheme.typography.labelSmall
                    )
                }
            }
        }
        trailing?.invoke()
    }
}

/** Modern fintech-style KPI card with squircle icon badge and clear numeric hierarchy. */
@Composable
fun AdminKpiCard(
    title: String,
    value: String,
    icon: ImageVector,
    accent: Color,
    modifier: Modifier = Modifier,
    subtitle: String? = null
) {
    val p = LocalAdminPalette.current
    AdminLuxuryCard(
        modifier = modifier,
        accentColor = accent,
        contentPadding = PaddingValues(14.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            AdminIconBadge(icon = icon, tint = accent, size = 32.dp, iconSize = 17.dp)
            Text(
                text = title,
                color = p.textSecondary,
                style = MaterialTheme.typography.labelMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
        }
        Text(
            text = value,
            color = p.textPrimary,
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Black,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis
        )
        if (!subtitle.isNullOrBlank()) {
            Text(
                text = subtitle,
                color = accent,
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

/** Tactile 2×2 quick action tile with squircle icon badge. */
@Composable
fun AdminQuickActionTile(
    title: String,
    subtitle: String,
    icon: ImageVector,
    accent: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val p = LocalAdminPalette.current
    AdminLuxuryCard(
        modifier = modifier,
        accentColor = accent,
        onClick = onClick,
        contentPadding = PaddingValues(14.dp)
    ) {
        AdminIconBadge(icon = icon, tint = accent, size = 40.dp, iconSize = 21.dp)
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = title,
                color = p.textPrimary,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.ExtraBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = subtitle,
                color = p.textSecondary,
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

data class AdminSegmentedItem(
    val label: String,
    val icon: ImageVector,
    val badgeCount: Int? = null
)

/** Sleek recessed segmented bar adapting smoothly to Pearl White, Royal Obsidian & Atelier Emerald. */
@Composable
fun AdminSegmentedBar(
    items: List<AdminSegmentedItem>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    scrollable: Boolean = false
) {
    val p = LocalAdminPalette.current
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = p.surfaceSubtle,
        border = BorderStroke(1.dp, p.hairline),
        modifier = modifier.fillMaxWidth()
    ) {
        val rowModifier = if (scrollable) {
            Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(4.dp)
        } else {
            Modifier
                .fillMaxWidth()
                .padding(4.dp)
        }
        Row(
            modifier = rowModifier,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            items.forEachIndexed { idx, item ->
                val selected = idx == selectedIndex
                val pillModifier = if (scrollable) Modifier else Modifier.weight(1f)
                Surface(
                    onClick = { onSelect(idx) },
                    shape = RoundedCornerShape(12.dp),
                    color = if (selected) (if (p.isDark) p.goldSoft else p.surface) else Color.Transparent,
                    border = if (selected) BorderStroke(1.dp, p.hairlineGold) else null,
                    shadowElevation = if (selected && !p.isDark) 1.dp else 0.dp,
                    modifier = pillModifier
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = item.icon,
                            contentDescription = null,
                            tint = if (selected) p.gold else p.textSecondary,
                            modifier = Modifier.size(16.dp)
                        )
                        Text(
                            text = item.label,
                            color = if (selected) p.gold else p.textSecondary,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = if (selected) FontWeight.ExtraBold else FontWeight.SemiBold,
                            maxLines = 1,
                            softWrap = false
                        )
                        val count = item.badgeCount
                        if (count != null && count > 0) {
                            Surface(
                                shape = RoundedCornerShape(50),
                                color = if (selected) p.gold else p.hairline
                            ) {
                                Text(
                                    text = "$count",
                                    color = if (selected) p.onGold else p.textPrimary,
                                    style = MaterialTheme.typography.labelSmall,
                                    fontWeight = FontWeight.Black,
                                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp)
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Modern compact pill filter button. */
@Composable
fun AdminPillButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    accent: Color? = null
) {
    val p = LocalAdminPalette.current
    val effAccent = accent ?: p.gold
    Surface(
        shape = RoundedCornerShape(50),
        color = if (selected) effAccent.copy(alpha = if (p.isDark) 0.18f else 0.13f) else p.surfaceSubtle,
        border = BorderStroke(
            1.dp,
            if (selected) effAccent.copy(alpha = 0.65f) else p.hairline
        ),
        modifier = modifier
            .clip(RoundedCornerShape(50))
            .clickable(onClick = onClick)
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            if (icon != null) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = if (selected) effAccent else p.textSecondary,
                    modifier = Modifier.size(15.dp)
                )
            }
            Text(
                text = label,
                color = if (selected) effAccent else p.textSecondary,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = if (selected) FontWeight.ExtraBold else FontWeight.SemiBold,
                maxLines = 1,
                softWrap = false
            )
        }
    }
}

/** Theme-aware executive search bar. */
@Composable
fun AdminSearchBar(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier
) {
    val p = LocalAdminPalette.current
    OutlinedTextField(
        value = query,
        onValueChange = onQueryChange,
        placeholder = {
            Text(placeholder, color = p.textMuted, style = MaterialTheme.typography.bodyMedium)
        },
        leadingIcon = {
            Icon(Icons.Rounded.Search, contentDescription = null, tint = p.gold)
        },
        trailingIcon = {
            if (query.isNotEmpty()) {
                IconButton(onClick = { onQueryChange("") }) {
                    Icon(Icons.Rounded.Close, contentDescription = "مسح", tint = p.textSecondary)
                }
            }
        },
        singleLine = true,
        shape = RoundedCornerShape(16.dp),
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = p.surface,
            unfocusedContainerColor = p.surfaceSubtle,
            focusedBorderColor = p.gold,
            unfocusedBorderColor = p.hairline,
            focusedTextColor = p.textPrimary,
            unfocusedTextColor = p.textPrimary
        ),
        modifier = modifier.fillMaxWidth()
    )
}

/** Centered empty state card with icon badge and optional action. */
@Composable
fun AdminEmptyState(
    icon: ImageVector,
    title: String,
    subtitle: String,
    modifier: Modifier = Modifier,
    accent: Color? = null,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null
) {
    val p = LocalAdminPalette.current
    val effAccent = accent ?: p.gold
    AdminLuxuryCard(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 18.dp, horizontal = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            AdminIconBadge(icon = icon, tint = effAccent, size = 56.dp, iconSize = 28.dp)
            Text(
                text = title,
                color = p.textPrimary,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.ExtraBold
            )
            Text(
                text = subtitle,
                color = p.textSecondary,
                style = MaterialTheme.typography.bodySmall
            )
            if (actionLabel != null && onAction != null) {
                Spacer(Modifier.height(4.dp))
                AdminPrimaryButton(
                    text = actionLabel,
                    icon = Icons.Rounded.Add,
                    onClick = onAction,
                    modifier = Modifier.fillMaxWidth(0.7f)
                )
            }
        }
    }
}

/** Executive gold/accent primary CTA button. */
@Composable
fun AdminPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    containerColor: Color? = null,
    contentColor: Color? = null
) {
    val p = LocalAdminPalette.current
    val effBg = containerColor ?: p.gold
    val effFg = contentColor ?: p.onGold
    Button(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(14.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = effBg,
            contentColor = effFg,
            disabledContainerColor = effBg.copy(alpha = 0.28f),
            disabledContentColor = effFg.copy(alpha = 0.55f)
        ),
        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 12.dp),
        modifier = modifier.heightIn(min = 48.dp)
    ) {
        if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.ExtraBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

/** Refined theme-aware outlined secondary CTA button. */
@Composable
fun AdminSecondaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    accent: Color? = null
) {
    val p = LocalAdminPalette.current
    val effAccent = accent ?: p.textPrimary
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, effAccent.copy(alpha = if (enabled) 0.42f else 0.16f)),
        colors = ButtonDefaults.outlinedButtonColors(
            contentColor = effAccent,
            containerColor = effAccent.copy(alpha = if (p.isDark) 0.08f else 0.06f),
            disabledContentColor = effAccent.copy(alpha = 0.35f)
        ),
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp),
        modifier = modifier.heightIn(min = 44.dp)
    ) {
        if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(17.dp))
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

/**
 * Unified executive modal dialog adapting to Pearl White, Royal Obsidian & Atelier Emerald.
 */
@Composable
fun AdminModalDialog(
    title: String,
    icon: ImageVector,
    onDismiss: () -> Unit,
    confirmText: String,
    onConfirm: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    iconTint: Color? = null,
    confirmEnabled: Boolean = true,
    dismissText: String = "إلغاء",
    confirmColor: Color? = null,
    confirmTextColor: Color? = null,
    showConfirmButton: Boolean = true,
    content: @Composable ColumnScope.() -> Unit
) {
    val p = LocalAdminPalette.current
    val effIconTint = iconTint ?: p.gold
    val effConfirmBg = confirmColor ?: p.gold
    val effConfirmFg = confirmTextColor ?: p.onGold
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            shape = RoundedCornerShape(26.dp),
            color = p.surfaceElevated,
            border = BorderStroke(1.dp, p.hairline),
            shadowElevation = if (p.isDark) 18.dp else 12.dp,
            modifier = modifier
                .fillMaxWidth(0.94f)
                .widthIn(max = 520.dp)
                .heightIn(max = 720.dp)
        ) {
            Column(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    AdminIconBadge(icon = icon, tint = effIconTint, size = 44.dp, iconSize = 22.dp)
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = title,
                            color = p.textPrimary,
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.ExtraBold
                        )
                        if (!subtitle.isNullOrBlank()) {
                            Text(
                                text = subtitle,
                                color = p.textSecondary,
                                style = MaterialTheme.typography.bodySmall
                            )
                        }
                    }
                    Surface(
                        shape = CircleShape,
                        color = p.surfaceSubtle,
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .clickable(onClick = onDismiss)
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                Icons.Rounded.Close,
                                contentDescription = "إغلاق",
                                tint = p.textSecondary,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                    }
                }
                HorizontalDivider(color = p.hairline)

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 20.dp, vertical = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    content = content
                )

                HorizontalDivider(color = p.hairline)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    AdminSecondaryButton(
                        text = dismissText,
                        onClick = onDismiss,
                        modifier = if (showConfirmButton) Modifier.weight(1f) else Modifier.fillMaxWidth()
                    )
                    if (showConfirmButton) {
                        AdminPrimaryButton(
                            text = confirmText,
                            onClick = onConfirm,
                            enabled = confirmEnabled,
                            containerColor = effConfirmBg,
                            contentColor = effConfirmFg,
                            modifier = Modifier.weight(1.4f)
                        )
                    }
                }
            }
        }
    }
}

/** 3-card interactive theme preview switcher (Pearl White / Royal Obsidian / Atelier Emerald). */
@Composable
fun AdminThemeSelectorRow(
    currentTheme: AdminThemeStyle,
    onSelectTheme: (AdminThemeStyle) -> Unit,
    modifier: Modifier = Modifier
) {
    val active = LocalAdminPalette.current
    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        AdminThemeStyle.entries.forEach { style ->
            val preview = adminPaletteFor(style)
            val selected = style == currentTheme
            Surface(
                shape = RoundedCornerShape(18.dp),
                color = if (selected) active.goldSoft else active.surfaceSubtle,
                border = BorderStroke(
                    width = if (selected) 2.dp else 1.dp,
                    color = if (selected) active.gold else active.hairline
                ),
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(18.dp))
                    .clickable { onSelectTheme(style) }
            ) {
                Column(
                    modifier = Modifier.padding(10.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    // Mini visual preview frame
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(54.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(preview.canvas)
                            .border(1.dp, preview.hairline, RoundedCornerShape(12.dp))
                            .padding(6.dp)
                    ) {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(18.dp)
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(preview.surface)
                                    .border(0.5.dp, preview.hairline, RoundedCornerShape(6.dp))
                                    .padding(horizontal = 5.dp),
                                contentAlignment = Alignment.CenterStart
                            ) {
                                Box(
                                    modifier = Modifier
                                        .width(22.dp)
                                        .height(5.dp)
                                        .clip(RoundedCornerShape(3.dp))
                                        .background(preview.gold)
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(16.dp)
                                        .clip(RoundedCornerShape(5.dp))
                                        .background(preview.emerald.copy(alpha = 0.25f))
                                )
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(16.dp)
                                        .clip(RoundedCornerShape(5.dp))
                                        .background(preview.gold.copy(alpha = 0.30f))
                                )
                            }
                        }
                        if (selected) {
                            Surface(
                                shape = CircleShape,
                                color = active.gold,
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .size(18.dp)
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Icon(
                                        Icons.Rounded.Check,
                                        contentDescription = null,
                                        tint = active.onGold,
                                        modifier = Modifier.size(12.dp)
                                    )
                                }
                            }
                        }
                    }
                    Text(
                        text = style.labelAr,
                        color = if (selected) active.gold else active.textPrimary,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
    }
}

/** Quick popup theme picker opened from the header Palette button. */
@Composable
fun AdminThemePickerDialog(
    currentTheme: AdminThemeStyle,
    onSelectTheme: (AdminThemeStyle) -> Unit,
    onDismiss: () -> Unit
) {
    val p = LocalAdminPalette.current
    AdminModalDialog(
        title = "مظهر لوحة المدير",
        subtitle = "اختر الثيم المريح لك — يُحفظ تلقائياً",
        icon = Icons.Rounded.Palette,
        iconTint = p.gold,
        confirmText = "تم",
        onConfirm = onDismiss,
        onDismiss = onDismiss,
        dismissText = "إغلاق",
        showConfirmButton = false
    ) {
        AdminThemeSelectorRow(
            currentTheme = currentTheme,
            onSelectTheme = onSelectTheme
        )
        Text(
            text = currentTheme.subtitleAr,
            color = p.textSecondary,
            style = MaterialTheme.typography.bodySmall
        )
    }
}

/** Crisp Arabic role label helper. */
fun formatUserRoleAr(role: UserRole): String = when (role) {
    UserRole.ADMIN -> "مدير"
    UserRole.WORKER -> "عامل"
}

data class AuditMeta(
    val labelAr: String,
    val icon: ImageVector,
    val color: Color
)

/** Theme-aware translator for backend audit action names into crisp Arabic labels + icons. */
@Composable
fun formatAuditActionAr(action: String): AuditMeta {
    val p = LocalAdminPalette.current
    return when (action.uppercase()) {
        "ORDER_CREATED" -> AuditMeta("إنشاء طلب", Icons.Rounded.AddShoppingCart, p.sky)
        "ORDER_DELIVERED" -> AuditMeta("تسليم طلب", Icons.Rounded.CheckCircle, p.emerald)
        "ORDER_CANCELLED" -> AuditMeta("إلغاء طلب", Icons.Rounded.Cancel, p.rose)
        "ORDER_DEPOSIT_ADDED" -> AuditMeta("قبض عربون", Icons.Rounded.Payments, p.emerald)
        "ORDER_STATUS_UPDATED" -> AuditMeta("تحديث حالة طلب", Icons.Rounded.Sync, p.sky)
        "ORDER_ITEM_READY" -> AuditMeta("تجهيز قطعة", Icons.Rounded.TaskAlt, p.emerald)
        "ORDER_ITEM_ALTERATION" -> AuditMeta("إرجاع للتعديل", Icons.Rounded.Build, p.gold)
        "ORDER_ITEM_REDELIVERED" -> AuditMeta("إعادة تسليم بعد التعديل", Icons.Rounded.DoneAll, p.emerald)
        "FABRIC_CREATED" -> AuditMeta("إضافة قماش", Icons.Rounded.Layers, p.sky)
        "FABRIC_GAMME_CREATED" -> AuditMeta("إضافة غاما ألوان", Icons.Rounded.Palette, p.violet)
        "FABRIC_GAMME_RESTOCKED" -> AuditMeta("تموين غاما ألوان", Icons.Rounded.LibraryAdd, p.emerald)
        "FABRIC_STOCK_ADJUSTED" -> AuditMeta("تسوية ميتراج قماش", Icons.Rounded.Straighten, p.gold)
        "FABRIC_STOCK_VERIFIED" -> AuditMeta("اعتماد الميتراج الفعلي", Icons.Rounded.Verified, p.emerald)
        "FABRIC_RESTOCKED" -> AuditMeta("تموين قماش", Icons.Rounded.AddBox, p.emerald)
        "FABRIC_UPDATED" -> AuditMeta("تعديل سعر قماش", Icons.Rounded.Sell, p.gold)
        "FABRIC_REVALUED" -> AuditMeta("إعادة تقييم قماش", Icons.Rounded.PriceChange, p.gold)
        "FABRIC_SALE" -> AuditMeta("بيع قماش", Icons.Rounded.PointOfSale, p.emerald)
        "READY_MADE_PRODUCED" -> AuditMeta("إنتاج عباية جاهزة", Icons.Rounded.Checkroom, p.emerald)
        "READY_MADE_SOLD" -> AuditMeta("بيع عباية جاهزة", Icons.Rounded.ShoppingBag, p.emerald)
        "READY_MADE_RETURNED" -> AuditMeta("إرجاع عباية جاهزة", Icons.AutoMirrored.Rounded.KeyboardReturn, p.gold)
        "READY_MADE_WRITTEN_OFF" -> AuditMeta("شطب عباية تالفة", Icons.Rounded.DeleteSweep, p.rose)
        "READY_MADE_OPENING_STOCK" -> AuditMeta("جرد افتتاحي للجاهز", Icons.Rounded.Inventory2, p.violet)
        "READY_MADE_BATCH_OPENED" -> AuditMeta("فتح دفعة قماش بالورشة", Icons.Rounded.PrecisionManufacturing, p.gold)
        "READY_MADE_BATCH_FABRIC_ADDED" -> AuditMeta("إضافة قماش لدفعة", Icons.AutoMirrored.Rounded.PlaylistAdd, p.sky)
        "READY_MADE_BATCH_RECEIVED" -> AuditMeta("استلام قطع من دفعة", Icons.Rounded.MoveToInbox, p.emerald)
        "READY_MADE_BATCH_CLOSED" -> AuditMeta("إغلاق دفعة وتسوية التكلفة", Icons.Rounded.Inventory, p.emerald)
        "TAILOR_CREATED" -> AuditMeta("إضافة خياط", Icons.Rounded.PersonAdd, p.sky)
        "TAILOR_UPDATED" -> AuditMeta("تحديث ملف خياط", Icons.Rounded.ManageAccounts, p.sky)
        "TAILOR_WORK_ALLOCATED" -> AuditMeta("توزيع عمل خياطة", Icons.Rounded.ContentCut, p.gold)
        "TAILOR_WORK_BULK_ALLOCATED" -> AuditMeta("توزيع جماعي للورشة", Icons.Rounded.DynamicFeed, p.gold)
        "TAILOR_ADVANCE_GIVEN" -> AuditMeta("صرف سلفة خياط", Icons.Rounded.MoneyOff, p.gold)
        "TAILOR_PAYOUT" -> AuditMeta("صرف مستحقات خياطة", Icons.Rounded.AccountBalanceWallet, p.emerald)
        "TAILOR_MONTHLY_SALARY_ACCRUED" -> AuditMeta("اعتماد راتب شهري", Icons.AutoMirrored.Rounded.EventNote, p.violet)
        "DEBT_REPAID" -> AuditMeta("تسديد دين", Icons.Rounded.PriceCheck, p.emerald)
        "DEBT_WRITTEN_OFF" -> AuditMeta("شطب دين", Icons.Rounded.RemoveCircleOutline, p.rose)
        "EXPENSE_CREATED" -> AuditMeta("تسجيل مصروف", Icons.AutoMirrored.Rounded.ReceiptLong, p.rose)
        "OWNER_DRAW" -> AuditMeta("سحب شخصي للمدير", Icons.Rounded.NorthEast, p.gold)
        "OWNER_INJECTION" -> AuditMeta("ضخ رأس مال", Icons.Rounded.SouthWest, p.emerald)
        "OPENING_CASHBOX" -> AuditMeta("رصيد صندوق افتتاحي", Icons.Rounded.Savings, p.violet)
        "CASHBOX_RECONCILED" -> AuditMeta("جرد الصندوق اليومي", Icons.AutoMirrored.Rounded.FactCheck, p.sky)
        "LEDGER_REVERSED" -> AuditMeta("قيد عكسي محاسبي", Icons.AutoMirrored.Rounded.Undo, p.rose)
        "USER_CREATED" -> AuditMeta("إنشاء حساب مستخدم", Icons.Rounded.PersonAddAlt, p.sky)
        "USER_STATUS_CHANGED" -> AuditMeta("تغيير حالة حساب", Icons.Rounded.AdminPanelSettings, p.gold)
        "PASSWORD_RESET" -> AuditMeta("إعادة تعيين كلمة سر", Icons.Rounded.Key, p.gold)
        "SETTINGS_UPDATED" -> AuditMeta("تحديث الإعدادات", Icons.Rounded.Tune, p.violet)
        "ADMIN_BOOTSTRAPPED" -> AuditMeta("تهيئة المدير الأول", Icons.Rounded.VerifiedUser, p.gold)
        else -> AuditMeta("عملية مسجلة", Icons.Rounded.History, p.textSecondary)
    }
}
