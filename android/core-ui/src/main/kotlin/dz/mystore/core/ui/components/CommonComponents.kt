package dz.mystore.core.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.CloudOff
import androidx.compose.material.icons.filled.Straighten
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dz.mystore.core.model.AlgerianMoneyFormatter
import dz.mystore.core.model.Centimeters
import dz.mystore.core.model.DzdMath
import dz.mystore.core.ui.theme.LocalAdminPalette
import dz.mystore.core.ui.theme.MyStoreColors

/** Instant high-contrast offline warning banner (Online-First resilience layer 1). */
@Composable
fun OfflineBanner(isOnline: Boolean, modifier: Modifier = Modifier) {
    if (!isOnline) {
        Surface(
            color = MyStoreColors.DangerRed,
            modifier = modifier.fillMaxWidth()
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Icon(Icons.Default.CloudOff, contentDescription = null, tint = Color.White)
                Text(
                    text = "لا يوجد اتصال بالإنترنت — تحقق من الشبكة قبل حفظ العمليات",
                    color = Color.White,
                    style = MaterialTheme.typography.bodySmall,
                    fontWeight = FontWeight.Bold
                )
            }
        }
    }
}

/**
 * Luxury dark Obsidian header bar with champagne-gold hairline accent for Worker screens.
 */
@Composable
fun ElfakherHeaderBar(
    title: String,
    subtitle: String? = null,
    onBack: (() -> Unit)? = null,
    actions: @Composable RowScope.() -> Unit = {}
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(
                Brush.horizontalGradient(
                    listOf(MyStoreColors.Obsidian, MyStoreColors.ObsidianElevated)
                )
            )
            .statusBarsPadding()
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            if (onBack != null) {
                Surface(
                    onClick = onBack,
                    shape = CircleShape,
                    color = Color.White.copy(alpha = 0.12f),
                    modifier = Modifier.size(40.dp)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = "رجوع",
                            tint = Color.White,
                            modifier = Modifier.size(20.dp)
                        )
                    }
                }
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    color = Color.White,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        text = subtitle,
                        color = MyStoreColors.ChampagneGold.copy(alpha = 0.92f),
                        style = MaterialTheme.typography.bodySmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
            actions()
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(2.dp)
                .background(
                    Brush.horizontalGradient(
                        listOf(
                            Color.Transparent,
                            MyStoreColors.ChampagneGold.copy(alpha = 0.85f),
                            Color.Transparent
                        )
                    )
                )
        )
    }
}

/**
 * Refined Ivory boutique section card with subtle warm border and optional icon badge header.
 */
@Composable
fun ElfakherSectionCard(
    modifier: Modifier = Modifier,
    title: String? = null,
    subtitle: String? = null,
    icon: ImageVector? = null,
    accentColor: Color = MyStoreColors.AtelierEmerald,
    containerColor: Color = MyStoreColors.IvoryCard,
    borderColor: Color = MyStoreColors.WarmBorder,
    content: @Composable ColumnScope.() -> Unit
) {
    Surface(
        shape = RoundedCornerShape(20.dp),
        color = containerColor,
        border = BorderStroke(1.dp, borderColor),
        shadowElevation = 2.dp,
        modifier = modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            if (!title.isNullOrBlank()) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    if (icon != null) {
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = accentColor.copy(alpha = 0.12f),
                            modifier = Modifier.size(36.dp)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(
                                    icon,
                                    contentDescription = null,
                                    tint = accentColor,
                                    modifier = Modifier.size(20.dp)
                                )
                            }
                        }
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = title,
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.ExtraBold,
                            color = MyStoreColors.SlateInk
                        )
                        if (!subtitle.isNullOrBlank()) {
                            Text(
                                text = subtitle,
                                style = MaterialTheme.typography.bodySmall,
                                color = MyStoreColors.MutedInk
                            )
                        }
                    }
                }
            }
            content()
        }
    }
}

/** Pill status or category badge. */
@Composable
fun ElfakherStatusBadge(
    label: String,
    containerColor: Color,
    contentColor: Color,
    modifier: Modifier = Modifier
) {
    Surface(
        color = containerColor,
        shape = RoundedCornerShape(50),
        modifier = modifier
    ) {
        Text(
            text = label,
            color = contentColor,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
        )
    }
}

/** Full-width 56dp rounded primary boutique CTA button with optional icon & inline spinner. */
@Composable
fun ElfakherPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    isLoading: Boolean = false,
    icon: ImageVector? = null,
    containerColor: Color = MyStoreColors.AtelierEmerald,
    contentColor: Color = Color.White
) {
    Button(
        onClick = onClick,
        enabled = enabled && !isLoading,
        shape = RoundedCornerShape(16.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = containerColor,
            contentColor = contentColor,
            disabledContainerColor = containerColor.copy(alpha = 0.35f),
            disabledContentColor = contentColor.copy(alpha = 0.7f)
        ),
        elevation = ButtonDefaults.buttonElevation(defaultElevation = 3.dp, pressedElevation = 1.dp),
        modifier = modifier
            .fillMaxWidth()
            .height(54.dp)
    ) {
        if (isLoading) {
            CircularProgressIndicator(
                strokeWidth = 2.5.dp,
                color = contentColor,
                modifier = Modifier.size(20.dp)
            )
            Spacer(Modifier.width(10.dp))
        } else if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.ExtraBold
        )
    }
}

/**
 * Styled integer-only DZD input field with live Algerian Centime hint pill
 * (`4 500 دج = 450 ألف سنتيم`) and extra-zero typo guard.
 */
@Composable
fun DzdAmountField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true
) {
    val parsed = value.toLongOrNull()
    val shape = RoundedCornerShape(14.dp)
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        OutlinedTextField(
            value = value,
            onValueChange = { raw ->
                val digitsOnly = raw.filter { it.isDigit() }.take(9)
                onValueChange(digitsOnly)
            },
            label = { Text(label) },
            suffix = {
                Text(
                    "دج",
                    fontWeight = FontWeight.ExtraBold,
                    color = MaterialTheme.colorScheme.primary
                )
            },
            singleLine = true,
            enabled = enabled,
            shape = shape,
            colors = OutlinedTextFieldDefaults.colors(
                focusedContainerColor = MaterialTheme.colorScheme.surfaceVariant,
                unfocusedContainerColor = MaterialTheme.colorScheme.surfaceVariant,
                focusedBorderColor = MaterialTheme.colorScheme.primary,
                unfocusedBorderColor = MaterialTheme.colorScheme.outline
            ),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth()
        )
        if (parsed != null && parsed > 0L) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Surface(
                    color = MaterialTheme.colorScheme.primary.copy(alpha = 0.10f),
                    shape = RoundedCornerShape(8.dp)
                ) {
                    Text(
                        text = "≈ ${AlgerianMoneyFormatter.formatCentimeHint(parsed)}",
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                    )
                }
            }
            if (AlgerianMoneyFormatter.isLikelyCentimeTypo(parsed)) {
                Surface(
                    color = MyStoreColors.WarningAmber.copy(alpha = 0.14f),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp)
                    ) {
                        Icon(
                            Icons.Default.Warning,
                            contentDescription = null,
                            tint = MyStoreColors.WarningAmber,
                            modifier = Modifier.size(16.dp)
                        )
                        Text(
                            text = "تنبيه: المبلغ كبير جداً! تأكد أنك أدخلته بالدينار وليس بالسنتيم",
                            style = MaterialTheme.typography.labelSmall,
                            color = MyStoreColors.WarningAmber,
                            fontWeight = FontWeight.Bold
                        )
                    }
                }
            }
        }
    }
}

/**
 * Exact meters input field (e.g., "3.25") converted straight to integer [Centimeters] with zero floats.
 * Includes optional quick-tap preset chips for common abaya fabric cuts.
 */
@Composable
fun MetersInputField(
    value: String,
    onValueChange: (String, Centimeters?) -> Unit,
    label: String = "الأمتار (مثلاً 3.25)",
    modifier: Modifier = Modifier,
    showQuickPresets: Boolean = false
) {
    val cm = DzdMath.parseMetersToCm(value)
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedTextField(
            value = value,
            onValueChange = { raw ->
                val cleaned = raw.filter { it.isDigit() || it == '.' || it == ',' }.take(7)
                onValueChange(cleaned, DzdMath.parseMetersToCm(cleaned))
            },
            label = { Text(label) },
            leadingIcon = {
                Icon(
                    Icons.Default.Straighten,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary
                )
            },
            suffix = {
                Text("متر", fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            },
            singleLine = true,
            shape = RoundedCornerShape(14.dp),
            colors = OutlinedTextFieldDefaults.colors(
                focusedContainerColor = MaterialTheme.colorScheme.surfaceVariant,
                unfocusedContainerColor = MaterialTheme.colorScheme.surfaceVariant,
                focusedBorderColor = MaterialTheme.colorScheme.primary,
                unfocusedBorderColor = MaterialTheme.colorScheme.outline
            ),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            modifier = Modifier.fillMaxWidth()
        )
        if (showQuickPresets) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                listOf("2.5", "3.0", "3.25", "3.5").forEach { preset ->
                    val presetCm = DzdMath.parseMetersToCm(preset)
                    val selected = cm != null && presetCm != null && cm.value == presetCm.value
                    FilterChip(
                        selected = selected,
                        onClick = { onValueChange(preset, presetCm) },
                        label = {
                            Text(
                                "$preset م",
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = FontWeight.Bold
                            )
                        },
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier.weight(1f)
                    )
                }
            }
        }
        if (cm != null) {
            Text(
                text = "القياس الدقيق: ${cm.value} سم (${cm.toDisplayMeters()})",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(start = 4.dp)
            )
        }
    }
}

/**
 * Theme-aware elevated executive card supporting Pearl White, Royal Obsidian, and Atelier Emerald.
 */
@Composable
fun AdminGlassCard(
    modifier: Modifier = Modifier,
    accentColor: Color? = null,
    content: @Composable ColumnScope.() -> Unit
) {
    val p = LocalAdminPalette.current
    val effAccent = accentColor ?: p.gold
    val shape = RoundedCornerShape(22.dp)
    val bgBrush = Brush.verticalGradient(colors = listOf(p.surfaceTop, p.surface))
    val sheenBrush = Brush.horizontalGradient(
        colors = listOf(
            effAccent.copy(alpha = if (p.isDark) 0.08f else 0.04f),
            Color.Transparent
        )
    )
    val borderBrush = Brush.linearGradient(
        colors = listOf(
            effAccent.copy(alpha = if (p.isDark) 0.30f else 0.34f),
            p.hairline
        )
    )

    Surface(
        shape = shape,
        color = p.surface,
        border = BorderStroke(1.dp, borderBrush),
        shadowElevation = p.cardElevation,
        modifier = modifier
    ) {
        val innerBgMod = if (p.isDark) {
            Modifier.background(bgBrush).background(sheenBrush)
        } else {
            Modifier.background(sheenBrush)
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .then(innerBgMod)
                .padding(16.dp)
        ) {
            Column(content = content)
        }
    }
}
