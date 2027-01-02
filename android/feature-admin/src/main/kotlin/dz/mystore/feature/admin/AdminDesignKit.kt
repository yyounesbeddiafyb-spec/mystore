package dz.mystore.feature.admin

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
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
import dz.mystore.core.model.UserRole
import dz.mystore.core.ui.theme.MyStoreColors

/** Crisp elevated executive card with subtle vertical gradient and hairline border. */
@Composable
fun AdminLuxuryCard(
    modifier: Modifier = Modifier,
    accentColor: Color? = null,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit
) {
    val shape = RoundedCornerShape(22.dp)
    val borderBrush = if (accentColor != null) {
        Brush.linearGradient(
            listOf(accentColor.copy(alpha = 0.34f), MyStoreColors.AdminHairline)
        )
    } else {
        Brush.linearGradient(
            listOf(MyStoreColors.AdminHairline, Color(0xFF1A2436))
        )
    }
    val clickMod = if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier

    Surface(
        shape = shape,
        color = Color.Transparent,
        border = BorderStroke(1.dp, borderBrush),
        modifier = modifier
            .clip(shape)
            .background(
                Brush.verticalGradient(
                    listOf(Color(0xFF141D2F), MyStoreColors.AdminSurface)
                )
            )
            .then(clickMod)
    ) {
        Column(
            modifier = Modifier.padding(contentPadding),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            content = content
        )
    }
}

/** Statement executive hero card with soft radial glow drawn behind content. */
@Composable
fun AdminHeroCard(
    modifier: Modifier = Modifier,
    accentColor: Color = MyStoreColors.AdminGold,
    content: @Composable ColumnScope.() -> Unit
) {
    val shape = RoundedCornerShape(26.dp)
    Box(
        modifier = modifier
            .clip(shape)
            .background(
                Brush.linearGradient(
                    listOf(Color(0xFF172136), Color(0xFF0E1524), Color(0xFF0C1220))
                )
            )
    ) {
        Canvas(modifier = Modifier.matchParentSize()) {
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(accentColor.copy(alpha = 0.22f), Color.Transparent),
                    center = Offset(size.width * 0.14f, size.height * 0.12f),
                    radius = size.maxDimension * 0.72f
                ),
                center = Offset(size.width * 0.14f, size.height * 0.12f),
                radius = size.maxDimension * 0.72f
            )
        }
        Surface(
            shape = shape,
            color = Color.Transparent,
            border = BorderStroke(
                1.dp,
                Brush.linearGradient(
                    listOf(accentColor.copy(alpha = 0.48f), MyStoreColors.AdminHairline)
                )
            ),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(18.dp),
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
    Surface(
        shape = RoundedCornerShape(13.dp),
        color = tint.copy(alpha = 0.14f),
        border = BorderStroke(1.dp, tint.copy(alpha = 0.28f)),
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
    accent: Color = MyStoreColors.AdminGold,
    size: Dp = 42.dp
) {
    val initial = name.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "؟"
    Surface(
        shape = CircleShape,
        color = accent.copy(alpha = 0.15f),
        border = BorderStroke(1.dp, accent.copy(alpha = 0.38f)),
        modifier = Modifier.size(size)
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(
                text = initial,
                color = accent,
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
    Surface(
        shape = RoundedCornerShape(50),
        color = color.copy(alpha = 0.14f),
        border = BorderStroke(1.dp, color.copy(alpha = 0.30f)),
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
    accent: Color = MyStoreColors.AdminGold,
    trailing: @Composable (() -> Unit)? = null
) {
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
                AdminIconBadge(icon = icon, tint = accent, size = 34.dp, iconSize = 18.dp)
            }
            Column {
                Text(
                    text = title,
                    color = MyStoreColors.AdminTextPrimary,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.ExtraBold
                )
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        text = subtitle,
                        color = MyStoreColors.AdminTextSecondary,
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
                color = MyStoreColors.AdminTextSecondary,
                style = MaterialTheme.typography.labelMedium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
        }
        Text(
            text = value,
            color = MyStoreColors.AdminTextPrimary,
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
                color = MyStoreColors.AdminTextPrimary,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.ExtraBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = subtitle,
                color = MyStoreColors.AdminTextSecondary,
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

/** Sleek recessed segmented bar replacing raw default FilterChip tab rows. */
@Composable
fun AdminSegmentedBar(
    items: List<AdminSegmentedItem>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    scrollable: Boolean = false
) {
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = MyStoreColors.AdminSurfaceSubtle,
        border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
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
                    shape = RoundedCornerShape(12.dp),
                    color = if (selected) MyStoreColors.AdminGoldSoft else Color.Transparent,
                    border = if (selected) BorderStroke(1.dp, MyStoreColors.AdminHairlineGold) else null,
                    modifier = pillModifier
                        .clip(RoundedCornerShape(12.dp))
                        .clickable { onSelect(idx) }
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = item.icon,
                            contentDescription = null,
                            tint = if (selected) MyStoreColors.AdminGold else MyStoreColors.AdminTextSecondary,
                            modifier = Modifier.size(16.dp)
                        )
                        Text(
                            text = item.label,
                            color = if (selected) MyStoreColors.AdminGold else MyStoreColors.AdminTextSecondary,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = if (selected) FontWeight.ExtraBold else FontWeight.SemiBold,
                            maxLines = 1,
                            softWrap = false
                        )
                        val count = item.badgeCount
                        if (count != null && count > 0) {
                            Surface(
                                shape = RoundedCornerShape(50),
                                color = if (selected) MyStoreColors.AdminGold else MyStoreColors.AdminHairline
                            ) {
                                Text(
                                    text = "$count",
                                    color = if (selected) Color(0xFF171104) else MyStoreColors.AdminTextPrimary,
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
    accent: Color = MyStoreColors.AdminGold
) {
    Surface(
        shape = RoundedCornerShape(50),
        color = if (selected) accent.copy(alpha = 0.18f) else MyStoreColors.AdminSurfaceSubtle,
        border = BorderStroke(
            1.dp,
            if (selected) accent.copy(alpha = 0.65f) else MyStoreColors.AdminHairline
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
                    tint = if (selected) accent else MyStoreColors.AdminTextSecondary,
                    modifier = Modifier.size(15.dp)
                )
            }
            Text(
                text = label,
                color = if (selected) accent else MyStoreColors.AdminTextSecondary,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = if (selected) FontWeight.ExtraBold else FontWeight.SemiBold,
                maxLines = 1,
                softWrap = false
            )
        }
    }
}

/** Modern dark executive search bar. */
@Composable
fun AdminSearchBar(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier
) {
    OutlinedTextField(
        value = query,
        onValueChange = onQueryChange,
        placeholder = {
            Text(placeholder, color = MyStoreColors.AdminTextMuted, style = MaterialTheme.typography.bodyMedium)
        },
        leadingIcon = {
            Icon(Icons.Rounded.Search, contentDescription = null, tint = MyStoreColors.AdminGold)
        },
        trailingIcon = {
            if (query.isNotEmpty()) {
                IconButton(onClick = { onQueryChange("") }) {
                    Icon(Icons.Rounded.Close, contentDescription = "مسح", tint = MyStoreColors.AdminTextSecondary)
                }
            }
        },
        singleLine = true,
        shape = RoundedCornerShape(16.dp),
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = MyStoreColors.AdminSurface,
            unfocusedContainerColor = MyStoreColors.AdminSurfaceSubtle,
            focusedBorderColor = MyStoreColors.AdminGold,
            unfocusedBorderColor = MyStoreColors.AdminHairline,
            focusedTextColor = MyStoreColors.AdminTextPrimary,
            unfocusedTextColor = MyStoreColors.AdminTextPrimary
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
    accent: Color = MyStoreColors.AdminGold,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null
) {
    AdminLuxuryCard(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 18.dp, horizontal = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            AdminIconBadge(icon = icon, tint = accent, size = 56.dp, iconSize = 28.dp)
            Text(
                text = title,
                color = MyStoreColors.AdminTextPrimary,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.ExtraBold
            )
            Text(
                text = subtitle,
                color = MyStoreColors.AdminTextSecondary,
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
    containerColor: Color = MyStoreColors.AdminGold,
    contentColor: Color = Color(0xFF171104)
) {
    Button(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(14.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = containerColor,
            contentColor = contentColor,
            disabledContainerColor = containerColor.copy(alpha = 0.28f),
            disabledContentColor = contentColor.copy(alpha = 0.55f)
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

/** Refined dark outlined secondary CTA button. */
@Composable
fun AdminSecondaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    accent: Color = MyStoreColors.AdminTextPrimary
) {
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, accent.copy(alpha = if (enabled) 0.40f else 0.16f)),
        colors = ButtonDefaults.outlinedButtonColors(
            contentColor = accent,
            containerColor = accent.copy(alpha = 0.06f),
            disabledContentColor = accent.copy(alpha = 0.35f)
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
 * Unified dark luxury modal dialog with squircle icon header, scrollable body,
 * and clean rounded footer actions — replaces stock Material AlertDialog.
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
    iconTint: Color = MyStoreColors.AdminGold,
    confirmEnabled: Boolean = true,
    dismissText: String = "إلغاء",
    confirmColor: Color = MyStoreColors.AdminGold,
    confirmTextColor: Color = Color(0xFF171104),
    showConfirmButton: Boolean = true,
    content: @Composable ColumnScope.() -> Unit
) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            shape = RoundedCornerShape(26.dp),
            color = MyStoreColors.AdminSurfaceElevated,
            border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
            shadowElevation = 18.dp,
            modifier = modifier
                .fillMaxWidth(0.94f)
                .widthIn(max = 520.dp)
                .heightIn(max = 700.dp)
        ) {
            Column(modifier = Modifier.fillMaxWidth()) {
                // Header
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    AdminIconBadge(icon = icon, tint = iconTint, size = 44.dp, iconSize = 22.dp)
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = title,
                            color = MyStoreColors.AdminTextPrimary,
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.ExtraBold
                        )
                        if (!subtitle.isNullOrBlank()) {
                            Text(
                                text = subtitle,
                                color = MyStoreColors.AdminTextSecondary,
                                style = MaterialTheme.typography.bodySmall
                            )
                        }
                    }
                    Surface(
                        shape = CircleShape,
                        color = MyStoreColors.AdminSurfaceSubtle,
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .clickable(onClick = onDismiss)
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                Icons.Rounded.Close,
                                contentDescription = "إغلاق",
                                tint = MyStoreColors.AdminTextSecondary,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                    }
                }
                HorizontalDivider(color = MyStoreColors.AdminHairline)

                // Scrollable Body
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 20.dp, vertical = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    content = content
                )

                // Footer
                HorizontalDivider(color = MyStoreColors.AdminHairline)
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
                            containerColor = confirmColor,
                            contentColor = confirmTextColor,
                            modifier = Modifier.weight(1.4f)
                        )
                    }
                }
            }
        }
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

/** Translates backend audit action names into crisp Arabic labels with color-coded rounded icons. */
fun formatAuditActionAr(action: String): AuditMeta = when (action.uppercase()) {
    "ORDER_CREATED" -> AuditMeta("إنشاء طلب", Icons.Rounded.AddShoppingCart, MyStoreColors.AdminSky)
    "ORDER_DELIVERED" -> AuditMeta("تسليم طلب", Icons.Rounded.CheckCircle, MyStoreColors.AdminEmerald)
    "ORDER_CANCELLED" -> AuditMeta("إلغاء طلب", Icons.Rounded.Cancel, MyStoreColors.AdminRose)
    "ORDER_DEPOSIT_ADDED" -> AuditMeta("قبض عربون", Icons.Rounded.Payments, MyStoreColors.AdminEmerald)
    "ORDER_STATUS_UPDATED" -> AuditMeta("تحديث حالة طلب", Icons.Rounded.Sync, MyStoreColors.AdminSky)
    "ORDER_ITEM_READY" -> AuditMeta("تجهيز قطعة", Icons.Rounded.TaskAlt, MyStoreColors.AdminEmerald)
    "ORDER_ITEM_ALTERATION" -> AuditMeta("إرجاع للتعديل", Icons.Rounded.Build, MyStoreColors.AdminGold)
    "ORDER_ITEM_REDELIVERED" -> AuditMeta("إعادة تسليم بعد التعديل", Icons.Rounded.DoneAll, MyStoreColors.AdminEmerald)
    "FABRIC_CREATED" -> AuditMeta("إضافة قماش", Icons.Rounded.Layers, MyStoreColors.AdminSky)
    "FABRIC_RESTOCKED" -> AuditMeta("تموين قماش", Icons.Rounded.AddBox, MyStoreColors.AdminEmerald)
    "FABRIC_UPDATED" -> AuditMeta("تعديل سعر قماش", Icons.Rounded.Sell, MyStoreColors.AdminGold)
    "FABRIC_SALE" -> AuditMeta("بيع قماش", Icons.Rounded.PointOfSale, MyStoreColors.AdminEmerald)
    "READY_MADE_PRODUCED" -> AuditMeta("إنتاج عباية جاهزة", Icons.Rounded.Checkroom, MyStoreColors.AdminEmerald)
    "READY_MADE_SOLD" -> AuditMeta("بيع عباية جاهزة", Icons.Rounded.ShoppingBag, MyStoreColors.AdminEmerald)
    "READY_MADE_RETURNED" -> AuditMeta("إرجاع عباية جاهزة", Icons.AutoMirrored.Rounded.KeyboardReturn, MyStoreColors.AdminGold)
    "READY_MADE_WRITTEN_OFF" -> AuditMeta("شطب عباية تالفة", Icons.Rounded.DeleteSweep, MyStoreColors.AdminRose)
    "READY_MADE_OPENING_STOCK" -> AuditMeta("جرد افتتاحي للجاهز", Icons.Rounded.Inventory2, MyStoreColors.AdminViolet)
    "READY_MADE_BATCH_OPENED" -> AuditMeta("فتح دفعة قماش بالورشة", Icons.Rounded.PrecisionManufacturing, MyStoreColors.AdminGold)
    "READY_MADE_BATCH_FABRIC_ADDED" -> AuditMeta("إضافة قماش لدفعة", Icons.AutoMirrored.Rounded.PlaylistAdd, MyStoreColors.AdminSky)
    "READY_MADE_BATCH_RECEIVED" -> AuditMeta("استلام قطع من دفعة", Icons.Rounded.MoveToInbox, MyStoreColors.AdminEmerald)
    "READY_MADE_BATCH_CLOSED" -> AuditMeta("إغلاق دفعة وتسوية التكلفة", Icons.Rounded.Inventory, MyStoreColors.AdminEmerald)
    "TAILOR_CREATED" -> AuditMeta("إضافة خياط", Icons.Rounded.PersonAdd, MyStoreColors.AdminSky)
    "TAILOR_UPDATED" -> AuditMeta("تحديث ملف خياط", Icons.Rounded.ManageAccounts, MyStoreColors.AdminSky)
    "TAILOR_WORK_ALLOCATED" -> AuditMeta("توزيع عمل خياطة", Icons.Rounded.ContentCut, MyStoreColors.AdminGold)
    "TAILOR_WORK_BULK_ALLOCATED" -> AuditMeta("توزيع جماعي للورشة", Icons.Rounded.DynamicFeed, MyStoreColors.AdminGold)
    "TAILOR_ADVANCE_GIVEN" -> AuditMeta("صرف سلفة خياط", Icons.Rounded.MoneyOff, MyStoreColors.AdminGold)
    "TAILOR_PAYOUT" -> AuditMeta("صرف مستحقات خياطة", Icons.Rounded.AccountBalanceWallet, MyStoreColors.AdminEmerald)
    "TAILOR_MONTHLY_SALARY_ACCRUED" -> AuditMeta("اعتماد راتب شهري", Icons.AutoMirrored.Rounded.EventNote, MyStoreColors.AdminViolet)
    "DEBT_REPAID" -> AuditMeta("تسديد دين", Icons.Rounded.PriceCheck, MyStoreColors.AdminEmerald)
    "DEBT_WRITTEN_OFF" -> AuditMeta("شطب دين", Icons.Rounded.RemoveCircleOutline, MyStoreColors.AdminRose)
    "EXPENSE_CREATED" -> AuditMeta("تسجيل مصروف", Icons.AutoMirrored.Rounded.ReceiptLong, MyStoreColors.AdminRose)
    "OWNER_DRAW" -> AuditMeta("سحب شخصي للمدير", Icons.Rounded.NorthEast, MyStoreColors.AdminGold)
    "OWNER_INJECTION" -> AuditMeta("ضخ رأس مال", Icons.Rounded.SouthWest, MyStoreColors.AdminEmerald)
    "OPENING_CASHBOX" -> AuditMeta("رصيد صندوق افتتاحي", Icons.Rounded.Savings, MyStoreColors.AdminViolet)
    "CASHBOX_RECONCILED" -> AuditMeta("جرد الصندوق اليومي", Icons.AutoMirrored.Rounded.FactCheck, MyStoreColors.AdminSky)
    "LEDGER_REVERSED" -> AuditMeta("قيد عكسي محاسبي", Icons.AutoMirrored.Rounded.Undo, MyStoreColors.AdminRose)
    "USER_CREATED" -> AuditMeta("إنشاء حساب مستخدم", Icons.Rounded.PersonAddAlt, MyStoreColors.AdminSky)
    "USER_STATUS_CHANGED" -> AuditMeta("تغيير حالة حساب", Icons.Rounded.AdminPanelSettings, MyStoreColors.AdminGold)
    "PASSWORD_RESET" -> AuditMeta("إعادة تعيين كلمة سر", Icons.Rounded.Key, MyStoreColors.AdminGold)
    "SETTINGS_UPDATED" -> AuditMeta("تحديث الإعدادات", Icons.Rounded.Tune, MyStoreColors.AdminViolet)
    "ADMIN_BOOTSTRAPPED" -> AuditMeta("تهيئة المدير الأول", Icons.Rounded.VerifiedUser, MyStoreColors.AdminGold)
    else -> AuditMeta("عملية مسجلة", Icons.Rounded.History, MyStoreColors.AdminTextSecondary)
}
