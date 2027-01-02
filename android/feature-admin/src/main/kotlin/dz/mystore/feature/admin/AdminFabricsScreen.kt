package dz.mystore.feature.admin

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.AlgerianMoneyFormatter
import dz.mystore.core.model.Centimeters
import dz.mystore.core.model.DzdMath
import dz.mystore.core.model.formatCmAsMeters
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.components.MetersInputField
import dz.mystore.core.ui.theme.LocalAdminPalette
import java.math.BigInteger
import kotlin.math.abs

private data class ColorPreset(val name: String, val swatch: Color)

private val ALGERIAN_COLOR_PRESETS = listOf(
    ColorPreset("أسود", Color(0xFF18181B)),
    ColorPreset("أبيض", Color(0xFFF8FAFC)),
    ColorPreset("بيج", Color(0xFFD6C3A5)),
    ColorPreset("عنابي", Color(0xFF7F1D1D)),
    ColorPreset("كحلي", Color(0xFF1E3A8A)),
    ColorPreset("زيتي", Color(0xFF4D5D35)),
    ColorPreset("رمادي", Color(0xFF64748B)),
    ColorPreset("بني", Color(0xFF6B4423)),
    ColorPreset("وردي", Color(0xFFDB7093)),
    ColorPreset("أخضر ملكي", Color(0xFF0F6354))
)

private fun normalizeArabicForMatch(raw: String): String = raw
    .trim()
    .lowercase()
    .replace('أ', 'ا')
    .replace('إ', 'ا')
    .replace('آ', 'ا')
    .replace('ة', 'ه')

private val EXTRA_COLOR_SWATCHES = listOf(
    "احمر" to Color(0xFFDC2626),
    "أحمر" to Color(0xFFDC2626),
    "قرمزي" to Color(0xFFBE123C),
    "ازرق" to Color(0xFF2563EB),
    "أزرق" to Color(0xFF2563EB),
    "سماوي" to Color(0xFF0EA5E9),
    "اصفر" to Color(0xFFEAB308),
    "أصفر" to Color(0xFFEAB308),
    "اخضر" to Color(0xFF0F6354),
    "أخضر" to Color(0xFF0F6354),
    "بنفسجي" to Color(0xFF7C3AED),
    "موف" to Color(0xFF7C3AED),
    "برتقالي" to Color(0xFFEA580C),
    "ذهبي" to Color(0xFFCA8A04),
    "فضي" to Color(0xFF94A3B8)
)

private fun resolveColorSwatch(label: String?, fallback: Color): Color {
    val norm = normalizeArabicForMatch(label.orEmpty())
    if (norm.isEmpty()) return fallback
    ALGERIAN_COLOR_PRESETS.firstOrNull { norm.contains(normalizeArabicForMatch(it.name)) }?.let { return it.swatch }
    EXTRA_COLOR_SWATCHES.firstOrNull { norm.contains(normalizeArabicForMatch(it.first)) }?.let { return it.second }
    return fallback
}

private fun exactCostDzd(cm: Long, pricePerMeterDzd: Long): Long {
    if (cm <= 0L || pricePerMeterDzd <= 0L) return 0L
    val num = BigInteger.valueOf(cm)
        .multiply(BigInteger.valueOf(pricePerMeterDzd))
        .add(BigInteger.valueOf(50L))
    return num.divide(BigInteger.valueOf(100L)).longValueExact()
}

private fun formatSignedCmAsMeters(deltaCm: Long): String {
    val prefix = if (deltaCm > 0L) "+" else if (deltaCm < 0L) "-" else ""
    return "$prefix${formatCmAsMeters(abs(deltaCm))}"
}

/**
 * Phase 13 Upgraded Fabrics Inventory Tab:
 * - «لا غاما» Multi-Color Fabric Families (grouped headers, 1-tap Gamme restock & +color)
 * - Approximate Pre-Cut Opening Stock (`isEstimatedStock`) badge + settlement against 3000 vs 5030/5060
 * - Strict zero-float integer DZD & centimeter math throughout.
 */
@Composable
fun AdminFabricsTab(
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onCreate: (CreateFabricAdminRequest) -> Unit,
    onCreateGamme: (CreateFabricGammeAdminRequest) -> Unit,
    onRestockGamme: (RestockFabricGammeAdminRequest) -> Unit,
    onAdjustStock: (String, AdjustFabricStockAdminRequest) -> Unit,
    onCreateOpeningReadyMade: (CreateOpeningReadyMadeRequest) -> Unit,
    onRestock: (String, RestockFabricAdminRequest) -> Unit,
    onUpdateSalePrice: (String, Long, String) -> Unit
) {
    val pal = LocalAdminPalette.current
    var search by remember { mutableStateOf("") }
    var stockFilter by remember { mutableIntStateOf(0) } // 0=all, 1=estimated, 2=low, 3=in_stock
    var showCreateGamme by remember { mutableStateOf(false) }
    var showCreateSingle by remember { mutableStateOf(false) }
    var prefillGammeName by remember { mutableStateOf("") }
    var prefillBuyPrice by remember { mutableStateOf("") }
    var prefillSellPrice by remember { mutableStateOf("") }
    var showOpeningRm by remember { mutableStateOf(false) }
    var restockTarget by remember { mutableStateOf<AdminFabricDto?>(null) }
    var restockGammeTarget by remember { mutableStateOf<Pair<String, List<AdminFabricDto>>?>(null) }
    var adjustTarget by remember { mutableStateOf<AdminFabricDto?>(null) }
    var priceTarget by remember { mutableStateOf<AdminFabricDto?>(null) }

    val totalValueDzd = remember(fabrics) { fabrics.sumOf { it.inventoryValueDzd } }
    val totalCm = remember(fabrics) { fabrics.sumOf { it.availableCm } }
    val lowStockCount = remember(fabrics) { fabrics.count { it.isLowStock } }
    val estimatedCount = remember(fabrics) { fabrics.count { it.isEstimatedStock } }

    val filtered = remember(fabrics, search, stockFilter) {
        val q = search.trim()
        fabrics.filter { fab ->
            val matchQuery = q.isEmpty() ||
                fab.name.contains(q, ignoreCase = true) ||
                (fab.color?.contains(q, ignoreCase = true) == true) ||
                (fab.fabricGroup?.contains(q, ignoreCase = true) == true)
            val matchFilter = when (stockFilter) {
                1 -> fab.isEstimatedStock
                2 -> fab.isLowStock
                3 -> fab.availableCm > 0L
                else -> true
            }
            matchQuery && matchFilter
        }
    }

    val groupedSections = remember(filtered) {
        val grouped = linkedMapOf<String, MutableList<AdminFabricDto>>()
        val standalone = mutableListOf<AdminFabricDto>()
        filtered.forEach { fab ->
            val g = fab.fabricGroup?.trim().orEmpty()
            if (g.isNotEmpty()) {
                grouped.getOrPut(g) { mutableListOf() }.add(fab)
            } else {
                standalone.add(fab)
            }
        }
        grouped to standalone
    }
    val allFabricsByGroup = remember(fabrics) {
        fabrics.filter { !it.fabricGroup.isNullOrBlank() }.groupBy { it.fabricGroup!!.trim() }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        AdminHeroCard(accentColor = pal.emerald) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp), modifier = Modifier.weight(1f)) {
                    Text("قيمة مخزون الأقمشة", color = pal.textSecondary, style = MaterialTheme.typography.labelMedium)
                    Text(
                        AlgerianMoneyFormatter.formatDzd(totalValueDzd),
                        color = pal.textPrimary,
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Black
                    )
                    Text(
                        "${formatCmAsMeters(totalCm)} • ${fabrics.size} صنف • ${allFabricsByGroup.size} غاما",
                        color = pal.emerald,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                }
                Column(
                    horizontalAlignment = Alignment.End,
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    if (estimatedCount > 0) {
                        AdminStatusPill(
                            label = "$estimatedCount تقريبي",
                            color = pal.gold,
                            icon = Icons.Rounded.Straighten
                        )
                    }
                    if (lowStockCount > 0) {
                        AdminStatusPill(
                            label = "$lowStockCount منخفض",
                            color = pal.rose,
                            icon = Icons.Rounded.WarningAmber
                        )
                    } else if (estimatedCount == 0) {
                        AdminIconBadge(icon = Icons.Rounded.Layers, tint = pal.emerald, size = 44.dp, iconSize = 22.dp)
                    }
                }
            }
        }

        // 3 Fast Action Buttons
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminPrimaryButton(
                text = "غاما ألوان",
                icon = Icons.Rounded.Palette,
                onClick = { showCreateGamme = true },
                modifier = Modifier.weight(1.2f).height(46.dp)
            )
            AdminSecondaryButton(
                text = "قماش فردي",
                icon = Icons.Rounded.Add,
                accent = pal.emerald,
                onClick = {
                    prefillGammeName = ""
                    prefillBuyPrice = ""
                    prefillSellPrice = ""
                    showCreateSingle = true
                },
                modifier = Modifier.weight(1f).height(46.dp)
            )
            AdminSecondaryButton(
                text = "جاهز",
                icon = Icons.Rounded.Checkroom,
                accent = pal.violet,
                onClick = { showOpeningRm = true },
                modifier = Modifier.weight(0.85f).height(46.dp)
            )
        }

        AdminSearchBar(
            query = search,
            onQueryChange = { search = it },
            placeholder = "ابحث باسم القماش أو الغاما أو اللون..."
        )

        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            AdminPillButton("الكل (${fabrics.size})", stockFilter == 0, { stockFilter = 0 })
            AdminPillButton(
                "تقريبي ($estimatedCount)",
                stockFilter == 1,
                { stockFilter = 1 },
                icon = Icons.Rounded.Straighten,
                accent = pal.gold
            )
            AdminPillButton(
                "منخفض ($lowStockCount)",
                stockFilter == 2,
                { stockFilter = 2 },
                icon = Icons.Rounded.WarningAmber,
                accent = pal.rose
            )
            AdminPillButton(
                "متوفر",
                stockFilter == 3,
                { stockFilter = 3 },
                accent = pal.emerald
            )
        }

        if (filtered.isEmpty()) {
            AdminEmptyState(
                icon = Icons.Rounded.Inventory2,
                title = "لا توجد أقمشة مطابقة",
                subtitle = if (fabrics.isEmpty()) {
                    "ابدأ بإضافة غاما ألوان كاملة دفعة واحدة أو قماش فردي مع تحديد إن كان الميتراج تقريبياً."
                } else {
                    "جرّب مسح نص البحث أو تغيير الفلتر."
                },
                actionLabel = if (fabrics.isEmpty()) "إضافة غاما ألوان" else null,
                onAction = if (fabrics.isEmpty()) ({ showCreateGamme = true }) else null
            )
        } else {
            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                contentPadding = PaddingValues(bottom = 18.dp)
            ) {
                groupedSections.first.forEach { (groupName, groupItems) ->
                    val groupTotalCm = groupItems.sumOf { it.availableCm }
                    val groupTotalVal = groupItems.sumOf { it.inventoryValueDzd }
                    val groupEstCount = groupItems.count { it.isEstimatedStock }
                    item(key = "gamme-hdr-$groupName") {
                        AdminLuxuryCard(
                            accentColor = pal.violet,
                            contentPadding = PaddingValues(12.dp)
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                AdminIconBadge(icon = Icons.Rounded.Palette, tint = pal.violet, size = 38.dp, iconSize = 20.dp)
                                Column(modifier = Modifier.weight(1f)) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        Text(
                                            text = "غاما: $groupName",
                                            color = pal.textPrimary,
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.Black,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f, fill = false)
                                        )
                                        if (groupEstCount > 0) {
                                            AdminStatusPill("$groupEstCount تقريبي", pal.gold)
                                        }
                                    }
                                    Text(
                                        text = "${groupItems.size} ألوان • ${formatCmAsMeters(groupTotalCm)} • ${AlgerianMoneyFormatter.formatDzd(groupTotalVal)}",
                                        color = pal.textSecondary,
                                        style = MaterialTheme.typography.labelSmall,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                AdminSecondaryButton(
                                    text = "تموين الغاما",
                                    icon = Icons.Rounded.LibraryAdd,
                                    accent = pal.emerald,
                                    onClick = {
                                        val fullGroup = allFabricsByGroup[groupName] ?: groupItems
                                        restockGammeTarget = groupName to fullGroup
                                    },
                                    modifier = Modifier.weight(1.25f)
                                )
                                AdminSecondaryButton(
                                    text = "+ لون",
                                    icon = Icons.Rounded.Add,
                                    accent = pal.violet,
                                    onClick = {
                                        val sample = groupItems.firstOrNull()
                                        prefillGammeName = groupName
                                        prefillBuyPrice = sample?.purchasePricePerMeterDzd?.toString().orEmpty()
                                        prefillSellPrice = sample?.salePricePerMeterDzd?.toString().orEmpty()
                                        showCreateSingle = true
                                    },
                                    modifier = Modifier.weight(0.75f)
                                )
                            }
                        }
                    }
                    items(groupItems, key = { it.id }) { fab ->
                        AdminFabricItemCard(
                            fab = fab,
                            isGroupedChild = true,
                            onRestock = { restockTarget = fab },
                            onAdjust = { adjustTarget = fab },
                            onEditPrice = { priceTarget = fab }
                        )
                    }
                }

                if (groupedSections.second.isNotEmpty()) {
                    if (groupedSections.first.isNotEmpty()) {
                        item(key = "standalone-hdr") {
                            AdminSectionHeader(
                                title = "أقمشة فردية",
                                subtitle = "${groupedSections.second.size} صنف",
                                icon = Icons.Rounded.Layers,
                                accent = pal.emerald,
                                modifier = Modifier.padding(top = 6.dp)
                            )
                        }
                    }
                    items(groupedSections.second, key = { it.id }) { fab ->
                        AdminFabricItemCard(
                            fab = fab,
                            isGroupedChild = false,
                            onRestock = { restockTarget = fab },
                            onAdjust = { adjustTarget = fab },
                            onEditPrice = { priceTarget = fab }
                        )
                    }
                }
            }
        }
    }

    if (showCreateGamme) {
        CreateFabricGammeDialog(
            isSubmitting = isSubmitting,
            onDismiss = { showCreateGamme = false },
            onConfirm = { req ->
                onCreateGamme(req)
                showCreateGamme = false
            }
        )
    }

    restockGammeTarget?.let { (gName, gFabrics) ->
        RestockFabricGammeDialog(
            gammeName = gName,
            fabrics = gFabrics,
            isSubmitting = isSubmitting,
            onDismiss = { restockGammeTarget = null },
            onConfirm = { req ->
                onRestockGamme(req)
                restockGammeTarget = null
            }
        )
    }

    adjustTarget?.let { fab ->
        AdjustFabricStockDialog(
            fabric = fab,
            isSubmitting = isSubmitting,
            onDismiss = { adjustTarget = null },
            onConfirm = { req ->
                onAdjustStock(fab.id, req)
                adjustTarget = null
            }
        )
    }

    if (showOpeningRm) {
        var title by remember { mutableStateOf("") }
        var costStr by remember { mutableStateOf("") }
        var qtyStr by remember { mutableStateOf("1") }
        var sellStr by remember { mutableStateOf("") }
        var sizeStr by remember { mutableStateOf("") }
        val qty = qtyStr.toIntOrNull() ?: 0
        AdminModalDialog(
            title = "جرد أول يوم: عبايات جاهزة",
            subtitle = "لا يخصم قماشاً ولا يُسجل ديناً على الخياطين",
            icon = Icons.Rounded.Checkroom,
            iconTint = pal.emerald,
            confirmColor = pal.emerald,
            confirmTextColor = pal.onEmerald,
            confirmText = "حفظ الجرد",
            confirmEnabled = !isSubmitting && title.trim().length >= 2 && (costStr.toLongOrNull() ?: 0L) > 0L && qty in 1..200,
            onDismiss = { showOpeningRm = false },
            onConfirm = {
                onCreateOpeningReadyMade(
                    CreateOpeningReadyMadeRequest(
                        title = title.trim(),
                        unitCostDzd = costStr.toLong(),
                        quantity = qty,
                        sizeLabel = sizeStr.trim().ifBlank { null },
                        suggestedSalePriceDzd = sellStr.toLongOrNull()?.takeIf { it > 0L }
                    )
                )
                showOpeningRm = false
            }
        ) {
            OutlinedTextField(value = title, onValueChange = { title = it }, label = { Text("اسم / موديل العباية *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
            DzdAmountField(value = costStr, onValueChange = { costStr = it }, label = "التكلفة الحقيقية للقطعة (دج) *")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(value = qtyStr, onValueChange = { qtyStr = it.filter(Char::isDigit) }, label = { Text("الكمية *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.weight(1f))
                OutlinedTextField(value = sizeStr, onValueChange = { sizeStr = it }, label = { Text("المقاس (اختياري)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.weight(1f))
            }
            DzdAmountField(value = sellStr, onValueChange = { sellStr = it }, label = "سعر البيع المقترح (اختياري)")
        }
    }

    if (showCreateSingle) {
        CreateSingleFabricDialog(
            initialGammeName = prefillGammeName,
            initialBuyPrice = prefillBuyPrice,
            initialSellPrice = prefillSellPrice,
            isSubmitting = isSubmitting,
            onDismiss = { showCreateSingle = false },
            onConfirm = { req ->
                onCreate(req)
                showCreateSingle = false
            }
        )
    }

    restockTarget?.let { fab ->
        var metersStr by remember { mutableStateOf("20") }
        var cm by remember { mutableStateOf<Centimeters?>(Centimeters(2000)) }
        var costStr by remember { mutableStateOf("") }
        AdminModalDialog(
            title = "تموين قماش: ${fab.name}",
            subtitle = "يُحدّث متوسط التكلفة المرجح (MWAC) ويُخصم من الصندوق",
            icon = Icons.Rounded.AddBox,
            iconTint = pal.emerald,
            confirmColor = pal.emerald,
            confirmTextColor = pal.onEmerald,
            confirmText = "تأكيد التموين",
            confirmEnabled = !isSubmitting && cm != null && (costStr.toLongOrNull() ?: 0L) > 0L,
            onDismiss = { restockTarget = null },
            onConfirm = {
                onRestock(fab.id, RestockFabricAdminRequest(cm!!.value, costStr.toLong()))
                restockTarget = null
            }
        ) {
            MetersInputField(value = metersStr, onValueChange = { r, c -> metersStr = r; cm = c }, label = "الكمية المشتراة بالأمتار")
            DzdAmountField(value = costStr, onValueChange = { costStr = it }, label = "التكلفة الإجمالية المدفوعة من الصندوق")
        }
    }

    priceTarget?.let { fab ->
        var newSell by remember { mutableStateOf(fab.salePricePerMeterDzd.toString()) }
        var reason by remember { mutableStateOf("تحديث سعر السوق") }
        AdminModalDialog(
            title = "تعديل سعر البيع: ${fab.name}",
            subtitle = "لا يغيّر أرباح الطلبات السابقة (محمية بلقطة السعر)",
            icon = Icons.Rounded.Sell,
            confirmText = "حفظ السعر الجديد",
            confirmEnabled = !isSubmitting && (newSell.toLongOrNull() ?: 0L) > 0L,
            onDismiss = { priceTarget = null },
            onConfirm = {
                onUpdateSalePrice(fab.id, newSell.toLong(), reason.trim().ifBlank { "تحديث السعر" })
                priceTarget = null
            }
        ) {
            DzdAmountField(value = newSell, onValueChange = { newSell = it }, label = "سعر البيع الجديد للمتر (دج)")
            OutlinedTextField(value = reason, onValueChange = { reason = it }, label = { Text("السبب") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun AdminFabricItemCard(
    fab: AdminFabricDto,
    isGroupedChild: Boolean,
    onRestock: () -> Unit,
    onAdjust: () -> Unit,
    onEditPrice: () -> Unit
) {
    val pal = LocalAdminPalette.current
    val marginPerMeter = fab.salePricePerMeterDzd - fab.purchasePricePerMeterDzd
    val accent = when {
        fab.isEstimatedStock -> pal.gold
        fab.isLowStock -> pal.rose
        else -> pal.emerald
    }
    val swatch = resolveColorSwatch(fab.color ?: fab.name, accent)

    AdminLuxuryCard(
        accentColor = accent,
        modifier = if (isGroupedChild) Modifier.padding(start = 10.dp) else Modifier,
        contentPadding = PaddingValues(14.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(CircleShape)
                    .background(swatch)
                    .border(1.5.dp, pal.hairline, CircleShape)
            )
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    fab.color?.takeIf { isGroupedChild && it.isNotBlank() } ?: fab.name,
                    color = pal.textPrimary,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    buildList {
                        if (!isGroupedChild && !fab.color.isNullOrBlank()) add(fab.color)
                        add("المتوفر: ${formatCmAsMeters(fab.availableCm)}")
                    }.joinToString(" • "),
                    color = pal.textSecondary,
                    style = MaterialTheme.typography.bodySmall
                )
            }
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (fab.isEstimatedStock) {
                    AdminStatusPill("ميتراج تقريبي", pal.gold, icon = Icons.Rounded.Straighten)
                }
                when {
                    fab.isLowStock -> AdminStatusPill("منخفض", pal.rose, icon = Icons.Rounded.WarningAmber)
                    !fab.isActive -> AdminStatusPill("معطّل", pal.textMuted)
                    else -> AdminStatusPill(AlgerianMoneyFormatter.formatDzd(fab.inventoryValueDzd), pal.emerald)
                }
            }
        }

        Surface(
            shape = RoundedCornerShape(14.dp),
            color = pal.surfaceSubtle,
            border = BorderStroke(1.dp, pal.hairline),
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 9.dp),
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                AdminFabricMetric("شراء (MWAC)", "${AlgerianMoneyFormatter.formatDzd(fab.purchasePricePerMeterDzd)}/م", pal.sky, Modifier.weight(1f))
                AdminFabricMetric("سعر البيع", "${AlgerianMoneyFormatter.formatDzd(fab.salePricePerMeterDzd)}/م", pal.gold, Modifier.weight(1f))
                AdminFabricMetric(
                    "الهامش",
                    "${if (marginPerMeter >= 0) "+" else ""}${AlgerianMoneyFormatter.formatDzd(marginPerMeter)}",
                    if (marginPerMeter >= 0) pal.emerald else pal.rose,
                    Modifier.weight(1f)
                )
            }
        }

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            AdminSecondaryButton(
                text = if (fab.isEstimatedStock) "تسوية الميتراج" else "تسوية/جرد",
                icon = Icons.Rounded.Straighten,
                accent = if (fab.isEstimatedStock) pal.gold else pal.sky,
                onClick = onAdjust,
                modifier = Modifier.weight(1.15f)
            )
            AdminSecondaryButton(
                text = "تموين",
                icon = Icons.Rounded.AddBox,
                accent = pal.emerald,
                onClick = onRestock,
                modifier = Modifier.weight(0.9f)
            )
            AdminSecondaryButton(
                text = "السعر",
                icon = Icons.Rounded.Sell,
                accent = pal.gold,
                onClick = onEditPrice,
                modifier = Modifier.weight(0.85f)
            )
        }
    }
}

@Composable
private fun AdminFabricMetric(label: String, value: String, color: Color, modifier: Modifier = Modifier) {
    val pal = LocalAdminPalette.current
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(label, color = pal.textMuted, style = MaterialTheme.typography.labelSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(value, color = color, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.ExtraBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

// ============================================================================
// Dialogs: Gamme Bulk Create, Gamme Cash Restock, Adjust Stock, Single Fabric
// ============================================================================

private class GammeDraftColor(
    val color: String,
    initialMeters: String = "30"
) {
    var metersStr by mutableStateOf(initialMeters)
}

@Composable
private fun CreateFabricGammeDialog(
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (CreateFabricGammeAdminRequest) -> Unit
) {
    val pal = LocalAdminPalette.current
    var gammeName by remember { mutableStateOf("") }
    var buyStr by remember { mutableStateOf("") }
    var sellStr by remember { mutableStateOf("") }
    var supplierNote by remember { mutableStateOf("") }
    var payFromCashbox by remember { mutableStateOf(false) }
    var isEstimated by remember { mutableStateOf(false) }
    var customColor by remember { mutableStateOf("") }
    val draftColors = remember { mutableStateListOf<GammeDraftColor>() }

    val buyPrice = buyStr.toLongOrNull() ?: 0L
    val sellPrice = sellStr.toLongOrNull() ?: 0L

    val parsedRows = draftColors.map { row ->
        row.color to DzdMath.parseNonNegativeMetersToCm(row.metersStr)?.value
    }
    val allMetersValid = draftColors.isNotEmpty() && parsedRows.all { it.second != null }
    val totalCm = parsedRows.sumOf { it.second ?: 0L }
    val totalEstimatedCost = exactCostDzd(totalCm, buyPrice)

    val canSubmit = !isSubmitting &&
        gammeName.trim().length >= 2 &&
        buyStr.toLongOrNull() != null &&
        sellStr.toLongOrNull() != null &&
        allMetersValid &&
        (!payFromCashbox || totalCm > 0L)

    AdminModalDialog(
        title = "إضافة غاما ألوان (لا غاما)",
        subtitle = "سجّل كل ألوان القماش بسعر موحد وقيد محاسبي واحد متوازن",
        icon = Icons.Rounded.Palette,
        iconTint = pal.violet,
        confirmColor = pal.violet,
        confirmTextColor = pal.onViolet,
        confirmText = "حفظ الغاما (${draftColors.size} ألوان)",
        confirmEnabled = canSubmit,
        onDismiss = onDismiss,
        onConfirm = {
            onConfirm(
                CreateFabricGammeAdminRequest(
                    gammeName = gammeName.trim(),
                    supplierNote = supplierNote.trim().ifBlank { null },
                    purchasePricePerMeterDzd = buyPrice,
                    salePricePerMeterDzd = sellPrice,
                    payFromCashbox = payFromCashbox,
                    isEstimatedStock = !payFromCashbox && isEstimated,
                    colors = parsedRows.map { (col, cm) ->
                        GammeColorInputDto(
                            color = col,
                            initialAvailableCm = cm ?: 0L
                        )
                    }
                )
            )
        }
    ) {
        OutlinedTextField(
            value = gammeName,
            onValueChange = { gammeName = it },
            label = { Text("اسم الغاما / القماش * (مثال: كريب سوفت)") },
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            DzdAmountField(value = buyStr, onValueChange = { buyStr = it }, label = "شراء/م (دج) *", modifier = Modifier.weight(1f))
            DzdAmountField(value = sellStr, onValueChange = { sellStr = it }, label = "بيع/م (دج) *", modifier = Modifier.weight(1f))
        }

        // Stock funding source toggle
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminPillButton(
                label = "جرد افتتاحي (رأس مال)",
                selected = !payFromCashbox,
                onClick = { payFromCashbox = false },
                icon = Icons.Rounded.Inventory2,
                accent = pal.violet,
                modifier = Modifier.weight(1f)
            )
            AdminPillButton(
                label = "شراء من الصندوق",
                selected = payFromCashbox,
                onClick = {
                    payFromCashbox = true
                    isEstimated = false
                },
                icon = Icons.Rounded.Payments,
                accent = pal.emerald,
                modifier = Modifier.weight(1f)
            )
        }

        if (!payFromCashbox) {
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = pal.surfaceSubtle,
                border = BorderStroke(1.dp, if (isEstimated) pal.gold.copy(alpha = 0.55f) else pal.hairline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("ميتراج تقريبي (رولو مقطوع سابقاً)", color = pal.textPrimary, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold)
                        Text("أي تعديل لاحق يُسوّى مع رأس المال دون تشويه الربح", color = pal.textSecondary, style = MaterialTheme.typography.labelSmall)
                    }
                    Switch(checked = isEstimated, onCheckedChange = { isEstimated = it })
                }
            }
        }

        Text("اختر الألوان (ضغطة واحدة):", color = pal.textSecondary, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ALGERIAN_COLOR_PRESETS.forEach { preset ->
                val alreadyAdded = draftColors.any { it.color == preset.name }
                Surface(
                    shape = RoundedCornerShape(50),
                    color = if (alreadyAdded) pal.violetSoft else pal.surfaceSubtle,
                    border = BorderStroke(1.dp, if (alreadyAdded) pal.violet else pal.hairline),
                    modifier = Modifier
                        .clip(RoundedCornerShape(50))
                        .clickable {
                            if (alreadyAdded) {
                                draftColors.removeAll { it.color == preset.name }
                            } else {
                                draftColors.add(GammeDraftColor(preset.name, "30"))
                            }
                        }
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(12.dp)
                                .clip(CircleShape)
                                .background(preset.swatch)
                                .border(1.dp, pal.hairline, CircleShape)
                        )
                        Text(
                            preset.name,
                            color = if (alreadyAdded) pal.violet else pal.textPrimary,
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.Bold
                        )
                    }
                }
            }
        }

        // Custom color input
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            OutlinedTextField(
                value = customColor,
                onValueChange = { customColor = it },
                label = { Text("لون مخصص") },
                singleLine = true,
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.weight(1f)
            )
            AdminSecondaryButton(
                text = "إضافة",
                icon = Icons.Rounded.Add,
                accent = pal.violet,
                enabled = customColor.trim().isNotEmpty(),
                onClick = {
                    val col = customColor.trim()
                    if (draftColors.none { it.color.equals(col, ignoreCase = true) }) {
                        draftColors.add(GammeDraftColor(col, "30"))
                    }
                    customColor = ""
                }
            )
        }

        // Per-color meters rows
        if (draftColors.isNotEmpty()) {
            draftColors.forEachIndexed { idx, row ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(16.dp)
                            .clip(CircleShape)
                            .background(resolveColorSwatch(row.color, pal.violet))
                            .border(1.dp, pal.hairline, CircleShape)
                    )
                    Text(
                        row.color,
                        color = pal.textPrimary,
                        style = MaterialTheme.typography.bodySmall,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(0.9f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    OutlinedTextField(
                        value = row.metersStr,
                        onValueChange = { row.metersStr = it },
                        label = { Text("الأمتار") },
                        singleLine = true,
                        isError = DzdMath.parseNonNegativeMetersToCm(row.metersStr) == null,
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.weight(1f)
                    )
                    IconButton(onClick = { draftColors.removeAt(idx) }, modifier = Modifier.size(32.dp)) {
                        Icon(Icons.Rounded.Close, contentDescription = "حذف", tint = pal.rose, modifier = Modifier.size(18.dp))
                    }
                }
            }

            // Live Summary
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = pal.surfaceSubtle,
                border = BorderStroke(1.dp, pal.hairlineGold),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    AdminFabricMetric("الألوان", "${draftColors.size}", pal.violet, Modifier.weight(0.8f))
                    AdminFabricMetric("إجمالي الأمتار", formatCmAsMeters(totalCm), pal.emerald, Modifier.weight(1f))
                    AdminFabricMetric("القيمة المقدرة", AlgerianMoneyFormatter.formatDzd(totalEstimatedCost), pal.gold, Modifier.weight(1.2f))
                }
            }
        }

        OutlinedTextField(
            value = supplierNote,
            onValueChange = { supplierNote = it },
            label = { Text("ملاحظة المورد (اختياري)") },
            singleLine = true,
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )
    }
}

@Composable
private fun RestockFabricGammeDialog(
    gammeName: String,
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (RestockFabricGammeAdminRequest) -> Unit
) {
    val pal = LocalAdminPalette.current
    val lineInputs = remember(fabrics) {
        fabrics.associate { it.id to mutableStateOf("0") }
    }
    var useTotalInvoice by remember { mutableStateOf(true) }
    var totalInvoiceStr by remember { mutableStateOf("") }
    var perMeterStr by remember {
        mutableStateOf(fabrics.firstOrNull()?.purchasePricePerMeterDzd?.toString().orEmpty())
    }
    var supplierStr by remember { mutableStateOf("") }

    val activeLines = fabrics.mapNotNull { fab ->
        val raw = lineInputs[fab.id]?.value.orEmpty()
        val cm = DzdMath.parseNonNegativeMetersToCm(raw)?.value ?: return@mapNotNull null
        if (cm > 0L && cm <= Int.MAX_VALUE.toLong()) {
            GammeRestockLineInputDto(fabricId = fab.id, addedCm = cm.toInt())
        } else {
            null
        }
    }
    val hasInvalidInput = fabrics.any { fab ->
        DzdMath.parseNonNegativeMetersToCm(lineInputs[fab.id]?.value.orEmpty()) == null
    }
    val totalAddedCm = activeLines.sumOf { it.addedCm.toLong() }
    val computedTotalDzd = if (useTotalInvoice) {
        totalInvoiceStr.toLongOrNull() ?: 0L
    } else {
        exactCostDzd(totalAddedCm, perMeterStr.toLongOrNull() ?: 0L)
    }

    AdminModalDialog(
        title = "تموين غاما: $gammeName",
        subtitle = "فاتورة واحدة من الصندوق تُوزّع بدقة هاميلتون دون أي ضياع دينار",
        icon = Icons.Rounded.LibraryAdd,
        iconTint = pal.emerald,
        confirmColor = pal.emerald,
        confirmTextColor = pal.onEmerald,
        confirmText = "تأكيد التموين",
        confirmEnabled = !isSubmitting && !hasInvalidInput && activeLines.isNotEmpty() && computedTotalDzd > 0L,
        onDismiss = onDismiss,
        onConfirm = {
            onConfirm(
                RestockFabricGammeAdminRequest(
                    items = activeLines,
                    totalCostDzd = computedTotalDzd,
                    supplierName = supplierStr.trim().ifBlank { null }
                )
            )
        }
    ) {
        fabrics.forEach { fab ->
            val state = lineInputs.getValue(fab.id)
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(16.dp)
                        .clip(CircleShape)
                        .background(resolveColorSwatch(fab.color ?: fab.name, pal.emerald))
                        .border(1.dp, pal.hairline, CircleShape)
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(fab.color?.takeIf { it.isNotBlank() } ?: fab.name, color = pal.textPrimary, style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.Bold)
                    Text("المتوفر: ${formatCmAsMeters(fab.availableCm)}", color = pal.textMuted, style = MaterialTheme.typography.labelSmall)
                }
                OutlinedTextField(
                    value = state.value,
                    onValueChange = { state.value = it },
                    label = { Text("+ أمتار") },
                    singleLine = true,
                    isError = DzdMath.parseNonNegativeMetersToCm(state.value) == null,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.width(110.dp)
                )
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminPillButton(
                label = "إجمالي الفاتورة",
                selected = useTotalInvoice,
                onClick = { useTotalInvoice = true },
                accent = pal.emerald,
                modifier = Modifier.weight(1f)
            )
            AdminPillButton(
                label = "سعر المتر",
                selected = !useTotalInvoice,
                onClick = { useTotalInvoice = false },
                accent = pal.gold,
                modifier = Modifier.weight(1f)
            )
        }

        if (useTotalInvoice) {
            DzdAmountField(value = totalInvoiceStr, onValueChange = { totalInvoiceStr = it }, label = "إجمالي الفاتورة المدفوعة من الصندوق (دج) *")
        } else {
            DzdAmountField(value = perMeterStr, onValueChange = { perMeterStr = it }, label = "سعر شراء المتر الواحد (دج) *")
        }

        OutlinedTextField(
            value = supplierStr,
            onValueChange = { supplierStr = it },
            label = { Text("اسم المورد (اختياري)") },
            singleLine = true,
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )

        Surface(
            shape = RoundedCornerShape(14.dp),
            color = pal.surfaceSubtle,
            border = BorderStroke(1.dp, pal.hairline),
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(12.dp),
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                AdminFabricMetric("مجموع الأمتار", formatCmAsMeters(totalAddedCm), pal.emerald, Modifier.weight(1f))
                AdminFabricMetric("يُخصم من الصندوق", AlgerianMoneyFormatter.formatDzd(computedTotalDzd), pal.gold, Modifier.weight(1.2f))
            }
        }
    }
}

@Composable
private fun AdjustFabricStockDialog(
    fabric: AdminFabricDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (AdjustFabricStockAdminRequest) -> Unit
) {
    val pal = LocalAdminPalette.current
    var actualMetersStr by remember(fabric.id) {
        val m = fabric.availableCm / 100L
        val r = fabric.availableCm % 100L
        mutableStateOf(if (r == 0L) "$m" else "$m.${r.toString().padStart(2, '0').trimEnd('0')}")
    }
    var markAsExact by remember(fabric.id) { mutableStateOf(fabric.isEstimatedStock) }
    var reason by remember(fabric.id) { mutableStateOf("") }

    val parsedActual = DzdMath.parseNonNegativeMetersToCm(actualMetersStr)?.value
    val deltaCm = parsedActual?.let { it - fabric.availableCm }
    val needReason = !fabric.isEstimatedStock && deltaCm != null && deltaCm != 0L && reason.trim().length < 2

    AdminModalDialog(
        title = "تسوية ميتراج: ${fabric.name}",
        subtitle = "المسجل حالياً: ${formatCmAsMeters(fabric.availableCm)} • ${AlgerianMoneyFormatter.formatDzd(fabric.inventoryValueDzd)}",
        icon = Icons.Rounded.Straighten,
        iconTint = if (fabric.isEstimatedStock) pal.gold else pal.sky,
        confirmColor = if (fabric.isEstimatedStock) pal.gold else pal.sky,
        confirmTextColor = if (fabric.isEstimatedStock) pal.onGold else pal.onSky,
        confirmText = "اعتماد التسوية",
        confirmEnabled = !isSubmitting && parsedActual != null && !needReason,
        onDismiss = onDismiss,
        onConfirm = {
            onConfirm(
                AdjustFabricStockAdminRequest(
                    actualAvailableCm = parsedActual!!,
                    markAsExact = markAsExact,
                    reason = reason.trim().ifBlank { null }
                )
            )
        }
    ) {
        // Accounting clarity note
        Surface(
            shape = RoundedCornerShape(14.dp),
            color = if (fabric.isEstimatedStock) pal.goldSoft else pal.skySoft,
            border = BorderStroke(1.dp, if (fabric.isEstimatedStock) pal.hairlineGold else pal.sky.copy(alpha = 0.35f)),
            modifier = Modifier.fillMaxWidth()
        ) {
            Text(
                text = if (fabric.isEstimatedStock) {
                    "رولو تقريبي: أي فرق (نقص أو زيادة) يُسوّى مع رأس المال (3000) ولا يؤثر أبداً على صافي ربح المحل."
                } else {
                    "رولو مضبوط: النقص يُسجّل خسارة قماش (5030)، والزيادة إعادة تقييم (5060)."
                },
                color = pal.textPrimary,
                style = MaterialTheme.typography.bodySmall,
                modifier = Modifier.padding(12.dp)
            )
        }

        // 1-tap zero-out preset
        AdminSecondaryButton(
            text = "خلص الرولو (تصفير إلى 0 م)",
            icon = Icons.Rounded.ExposureZero,
            accent = pal.rose,
            onClick = {
                actualMetersStr = "0"
                markAsExact = true
            },
            modifier = Modifier.fillMaxWidth()
        )

        OutlinedTextField(
            value = actualMetersStr,
            onValueChange = { actualMetersStr = it },
            label = { Text("الميتراج الفعلي الحقيقي بالأمتار *") },
            singleLine = true,
            isError = parsedActual == null,
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )

        if (deltaCm != null) {
            val (label, col) = when {
                deltaCm == 0L -> "بدون تغيير في الكمية" to pal.emerald
                deltaCm < 0L -> "فرق بالنقص: ${formatSignedCmAsMeters(deltaCm)}" to pal.rose
                else -> "فرق بالزيادة: ${formatSignedCmAsMeters(deltaCm)}" to pal.emerald
            }
            AdminStatusPill(label = label, color = col, icon = Icons.AutoMirrored.Rounded.CompareArrows)
        }

        if (fabric.isEstimatedStock) {
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = pal.surfaceSubtle,
                border = BorderStroke(1.dp, pal.hairline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("تأكيد ضبط الميتراج نهائياً", color = pal.textPrimary, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold)
                        Text("يزيل شارة «ميتراج تقريبي» بعد الجرد الدقيق", color = pal.textSecondary, style = MaterialTheme.typography.labelSmall)
                    }
                    Switch(checked = markAsExact, onCheckedChange = { markAsExact = it })
                }
            }
        }

        OutlinedTextField(
            value = reason,
            onValueChange = { reason = it },
            label = { Text(if (needReason) "سبب التسوية (إجباري للرولو المضبوط) *" else "ملاحظة التسوية (اختيارية)") },
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )
    }
}

@Composable
private fun CreateSingleFabricDialog(
    initialGammeName: String,
    initialBuyPrice: String = "",
    initialSellPrice: String = "",
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (CreateFabricAdminRequest) -> Unit
) {
    val pal = LocalAdminPalette.current
    var gammeName by remember(initialGammeName) { mutableStateOf(initialGammeName) }
    var name by remember(initialGammeName) { mutableStateOf("") }
    var color by remember { mutableStateOf("") }
    var buyStr by remember(initialGammeName, initialBuyPrice) { mutableStateOf(initialBuyPrice) }
    var sellStr by remember(initialGammeName, initialSellPrice) { mutableStateOf(initialSellPrice) }
    var initMeters by remember { mutableStateOf("0") }
    var payFromCashbox by remember { mutableStateOf(false) }
    var isEstimated by remember { mutableStateOf(false) }

    val parsedInitCm = DzdMath.parseNonNegativeMetersToCm(initMeters)?.value
    val resolvedName = if (name.isBlank() && gammeName.isNotBlank() && color.isNotBlank()) {
        "${gammeName.trim()} - ${color.trim()}"
    } else {
        name.trim()
    }

    AdminModalDialog(
        title = if (initialGammeName.isNotBlank()) "إضافة لون إلى: $initialGammeName" else "إضافة نوع قماش فردي",
        subtitle = "يمكنك ربطه بغاما ألوان وتحديد إن كان ميتراجه تقريبياً",
        icon = Icons.Rounded.Layers,
        confirmText = "حفظ القماش",
        confirmEnabled = !isSubmitting &&
            resolvedName.length >= 2 &&
            buyStr.toLongOrNull() != null &&
            sellStr.toLongOrNull() != null &&
            parsedInitCm != null &&
            (!payFromCashbox || parsedInitCm > 0L),
        onDismiss = onDismiss,
        onConfirm = {
            onConfirm(
                CreateFabricAdminRequest(
                    name = resolvedName,
                    fabricGroup = gammeName.trim().ifBlank { null },
                    color = color.trim().ifBlank { null },
                    purchasePricePerMeterDzd = buyStr.toLong(),
                    salePricePerMeterDzd = sellStr.toLong(),
                    initialAvailableCm = parsedInitCm ?: 0L,
                    payFromCashbox = payFromCashbox,
                    isEstimatedStock = !payFromCashbox && isEstimated
                )
            )
        }
    ) {
        OutlinedTextField(value = gammeName, onValueChange = { gammeName = it }, label = { Text("اسم الغاما (اختياري لربط الألوان)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = name, onValueChange = { name = it }, label = { Text(if (gammeName.isNotBlank()) "اسم القماش (يُركّب تلقائياً مع اللون)" else "اسم القماش *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = color, onValueChange = { color = it }, label = { Text("اللون (اختياري)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            DzdAmountField(value = buyStr, onValueChange = { buyStr = it }, label = "سعر الشراء/م *", modifier = Modifier.weight(1f))
            DzdAmountField(value = sellStr, onValueChange = { sellStr = it }, label = "سعر البيع/م *", modifier = Modifier.weight(1f))
        }
        OutlinedTextField(
            value = initMeters,
            onValueChange = { initMeters = it },
            label = { Text("الرصيد الافتتاحي بالأمتار (مثال: 40 أو 0)") },
            isError = parsedInitCm == null,
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminPillButton("جرد افتتاحي", !payFromCashbox, { payFromCashbox = false }, icon = Icons.Rounded.Inventory2, accent = pal.violet, modifier = Modifier.weight(1f))
            AdminPillButton("شراء من الصندوق", payFromCashbox, { payFromCashbox = true; isEstimated = false }, icon = Icons.Rounded.Payments, accent = pal.emerald, modifier = Modifier.weight(1f))
        }
        if (!payFromCashbox) {
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = pal.surfaceSubtle,
                border = BorderStroke(1.dp, if (isEstimated) pal.gold.copy(alpha = 0.55f) else pal.hairline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("ميتراج تقريبي (رولو مقطوع)", color = pal.textPrimary, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold)
                        Text("تعديله لاحقاً يُسوّى مع رأس المال (3000)", color = pal.textSecondary, style = MaterialTheme.typography.labelSmall)
                    }
                    Switch(checked = isEstimated, onCheckedChange = { isEstimated = it })
                }
            }
        }
    }
}
