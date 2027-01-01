package dz.mystore.core.ui.components

import android.os.Build
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CloudOff
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import dz.mystore.core.model.AlgerianMoneyFormatter
import dz.mystore.core.model.Centimeters
import dz.mystore.core.model.DzdMath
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
                    text = "لا يوجد اتصال بالإنترنت — يرجى التحقق من الشبكة قبل تسجيل العمليات المالية",
                    color = Color.White,
                    style = MaterialTheme.typography.bodyMedium,
                    fontWeight = FontWeight.Bold
                )
            }
        }
    }
}

/**
 * Integer-only DZD input field with live Algerian Centime hint (`4 500 دج = 450 ألف سنتيم`)
 * and smart extra-zero warning to prevent centime/dinar entry mistakes.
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
    Column(modifier = modifier) {
        OutlinedTextField(
            value = value,
            onValueChange = { raw ->
                val digitsOnly = raw.filter { it.isDigit() }.take(9)
                onValueChange(digitsOnly)
            },
            label = { Text(label) },
            suffix = { Text("دج", fontWeight = FontWeight.Bold) },
            singleLine = true,
            enabled = enabled,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth()
        )
        if (parsed != null && parsed > 0L) {
            Text(
                text = "≈ ${AlgerianMoneyFormatter.formatCentimeHint(parsed)}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(top = 4.dp, start = 4.dp)
            )
            if (AlgerianMoneyFormatter.isLikelyCentimeTypo(parsed)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier.padding(top = 2.dp)
                ) {
                    Icon(
                        Icons.Default.Warning,
                        contentDescription = null,
                        tint = MyStoreColors.WarningAmber
                    )
                    Text(
                        text = "تنبيه: المبلغ كبير جداً! تأكد أنك أدخلته بالدينار وليس بالسنتيم",
                        style = MaterialTheme.typography.bodySmall,
                        color = MyStoreColors.WarningAmber,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }
    }
}

/**
 * Exact meters input field (e.g., "3.25") converted straight to integer [Centimeters] with zero floats.
 */
@Composable
fun MetersInputField(
    value: String,
    onValueChange: (String, Centimeters?) -> Unit,
    label: String = "الأمتار (مثلاً 3.25)",
    modifier: Modifier = Modifier
) {
    val cm = DzdMath.parseMetersToCm(value)
    Column(modifier = modifier) {
        OutlinedTextField(
            value = value,
            onValueChange = { raw ->
                val cleaned = raw.filter { it.isDigit() || it == '.' || it == ',' }.take(7)
                onValueChange(cleaned, DzdMath.parseMetersToCm(cleaned))
            },
            label = { Text(label) },
            suffix = { Text("متر") },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            modifier = Modifier.fillMaxWidth()
        )
        if (cm != null) {
            Text(
                text = "القياس الدقيق: ${cm.value} سم (${cm.toDisplayMeters()})",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(top = 4.dp, start = 4.dp)
            )
        }
    }
}

/**
 * High-contrast frosted Glassmorphism card for Admin Dashboard:
 * - Translucent luminous gradient with crisp 1dp glass edge border
 * - Smooth 60 FPS fallback on Android 8–11 without expensive software blur!
 */
@Composable
fun AdminGlassCard(
    modifier: Modifier = Modifier,
    accentColor: Color = MyStoreColors.CyanAccent,
    content: @Composable ColumnScope.() -> Unit
) {
    val shape = RoundedCornerShape(20.dp)
    val useRichGlass = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val bgBrush = if (useRichGlass) {
        Brush.linearGradient(
            colors = listOf(
                Color(0x2EFFFFFF),
                accentColor.copy(alpha = 0.12f),
                Color(0x14FFFFFF)
            )
        )
    } else {
        Brush.linearGradient(
            colors = listOf(
                MyStoreColors.GlassSurfaceFallback,
                Color(0xDD17253B)
            )
        )
    }

    Surface(
        shape = shape,
        color = Color.Transparent,
        border = BorderStroke(1.dp, MyStoreColors.GlassBorder),
        modifier = modifier
            .clip(shape)
            .background(bgBrush)
    ) {
        Box(modifier = Modifier.padding(16.dp)) {
            Column(content = content)
        }
    }
}
