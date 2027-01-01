package dz.mystore.feature.worker

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.CreateUnifiedOrderRequest
import dz.mystore.core.data.remote.UnifiedOrderItemRequest
import dz.mystore.core.data.remote.WorkerFabricDto
import dz.mystore.core.model.*
import dz.mystore.core.ui.components.*
import dz.mystore.core.ui.theme.MyStoreColors

/**
 * Scrollable horizontal picker displaying ALL active fabrics (fixes `fabrics.take(4)` truncation).
 */
@Composable
fun FabricPickerStrip(
    fabrics: List<WorkerFabricDto>,
    selectedFabric: WorkerFabricDto?,
    onSelect: (WorkerFabricDto) -> Unit,
    modifier: Modifier = Modifier
) {
    if (fabrics.isEmpty()) {
        Surface(
            color = MyStoreColors.RoseSoft,
            shape = RoundedCornerShape(12.dp),
            modifier = modifier.fillMaxWidth()
        ) {
            Text(
                text = "لا توجد أقمشة متاحة في المخزون حالياً",
                color = MyStoreColors.DangerRed,
                style = MaterialTheme.typography.bodySmall,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(12.dp)
            )
        }
        return
    }

    LazyRow(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        items(fabrics, key = { it.id }) { fab ->
            val isSelected = selectedFabric?.id == fab.id
            val borderColor = when {
                isSelected -> MyStoreColors.AtelierEmerald
                fab.isLowStock -> MyStoreColors.WarningAmber.copy(alpha = 0.6f)
                else -> MyStoreColors.WarmBorder
            }
            val bgColor = if (isSelected) MyStoreColors.EmeraldSoft else MyStoreColors.IvoryCard

            Surface(
                shape = RoundedCornerShape(14.dp),
                color = bgColor,
                border = BorderStroke(if (isSelected) 2.dp else 1.dp, borderColor),
                modifier = Modifier
                    .widthIn(min = 148.dp, max = 200.dp)
                    .clickable { onSelect(fab) }
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(3.dp)
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        if (isSelected) {
                            Icon(
                                Icons.Default.CheckCircle,
                                contentDescription = null,
                                tint = MyStoreColors.AtelierEmerald,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                        Text(
                            text = fab.name,
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.ExtraBold,
                            color = MyStoreColors.SlateInk,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    if (!fab.color.isNullOrBlank()) {
                        Text(
                            text = fab.color!!,
                            style = MaterialTheme.typography.labelSmall,
                            color = MyStoreColors.MutedInk,
                            maxLines = 1
                        )
                    }
                    Text(
                        text = "${AlgerianMoneyFormatter.formatDzd(fab.salePricePerMeterDzd)} / م",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.Bold,
                        color = MyStoreColors.AtelierEmerald
                    )
                    Text(
                        text = "المتاح: ${formatCmAsMeters(fab.availableCm)}",
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = if (fab.isLowStock) FontWeight.Bold else FontWeight.Normal,
                        color = if (fab.isLowStock) MyStoreColors.WarningAmber else MyStoreColors.MutedInk
                    )
                }
            }
        }
    }
}

fun itemKindColors(kind: OrderItemKind): Pair<Color, Color> = when (kind) {
    OrderItemKind.CUSTOM_SHOP_FABRIC -> MyStoreColors.EmeraldSoft to MyStoreColors.AtelierEmerald
    OrderItemKind.CUSTOMER_OWN_FABRIC -> MyStoreColors.ChampagneSoft to Color(0xFF926916)
    OrderItemKind.BRICOLE -> MyStoreColors.SapphireSoft to MyStoreColors.Sapphire
}

private data class DraftUnifiedLine(
    val kind: OrderItemKind,
    val description: String,
    val fabric: WorkerFabricDto?,
    val lengthCm: Centimeters?,
    val tailoringDzd: Long
) {
    val fabricSaleDzd: Long
        get() = if (fabric != null && lengthCm != null) {
            DzdMath.calcFabricAmount(lengthCm, Dzd(fabric.salePricePerMeterDzd)).amount
        } else 0L

    val lineTotalDzd: Long
        get() = fabricSaleDzd + tailoringDzd
}

/**
 * Unified Mixed Order Screen ("طلب زبون جديد — كوموند شامل"):
 * Lets the shop combine:
 *   1) قماش المحل (Custom Abaya using shop fabric)
 *   2) قماش الزبون (Tailoring-only — ZERO trace of hidden shop cut!)
 *   3) بريكول / تعديل (with optional shop fabric)
 * inside ONE customer order with ONE deposit and ONE delivery settlement.
 */
@Composable
fun UnifiedOrderScreen(
    fabrics: List<WorkerFabricDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onSubmit: (CreateUnifiedOrderRequest) -> Unit
) {
    var customerName by remember { mutableStateOf("") }
    var customerPhone by remember { mutableStateOf("") }
    var depositStr by remember { mutableStateOf("0") }
    var notes by remember { mutableStateOf("") }

    val draftLines = remember { mutableStateListOf<DraftUnifiedLine>() }

    // Active line builder state
    var activeKind by remember { mutableStateOf(OrderItemKind.CUSTOM_SHOP_FABRIC) }
    var selectedFabric by remember(fabrics) { mutableStateOf(fabrics.firstOrNull()) }
    var metersStr by remember { mutableStateOf("3.0") }
    var parsedCm by remember { mutableStateOf<Centimeters?>(Centimeters(300)) }
    var tailoringStr by remember { mutableStateOf("2500") }
    var itemDesc by remember { mutableStateOf("عباية تفصيل") }
    var bricoleNeedsFabric by remember { mutableStateOf(false) }

    val fabricTotal = draftLines.sumOf { it.fabricSaleDzd }
    val tailoringTotal = draftLines.sumOf { it.tailoringDzd }
    val grandTotal = fabricTotal + tailoringTotal
    val deposit = depositStr.toLongOrNull() ?: 0L
    val remaining = (grandTotal - deposit).coerceAtLeast(0L)

    val draftFabricSale = when (activeKind) {
        OrderItemKind.CUSTOM_SHOP_FABRIC ->
            if (selectedFabric != null && parsedCm != null) {
                DzdMath.calcFabricAmount(parsedCm!!, Dzd(selectedFabric!!.salePricePerMeterDzd)).amount
            } else 0L
        OrderItemKind.BRICOLE ->
            if (bricoleNeedsFabric && selectedFabric != null && parsedCm != null) {
                DzdMath.calcFabricAmount(parsedCm!!, Dzd(selectedFabric!!.salePricePerMeterDzd)).amount
            } else 0L
        OrderItemKind.CUSTOMER_OWN_FABRIC -> 0L
    }
    val draftTailoring = tailoringStr.toLongOrNull() ?: 0L
    val canAddLine = when (activeKind) {
        OrderItemKind.CUSTOM_SHOP_FABRIC ->
            itemDesc.trim().length >= 2 && selectedFabric != null && parsedCm != null
        OrderItemKind.CUSTOMER_OWN_FABRIC ->
            itemDesc.trim().length >= 2 && draftTailoring > 0L
        OrderItemKind.BRICOLE ->
            itemDesc.trim().length >= 2 &&
                (draftTailoring > 0L || (bricoleNeedsFabric && selectedFabric != null && parsedCm != null))
    }

    val fieldShape = RoundedCornerShape(14.dp)
    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedContainerColor = MyStoreColors.InputFill,
        unfocusedContainerColor = MyStoreColors.InputFill,
        focusedBorderColor = MyStoreColors.AtelierEmerald,
        unfocusedBorderColor = MyStoreColors.WarmBorder
    )

    Scaffold(
        containerColor = MyStoreColors.WarmAlabaster,
        topBar = {
            ElfakherHeaderBar(
                title = "طلب زبون جديد",
                subtitle = "قماش المحل • قماش الزبون • بريكول في طلب واحد",
                onBack = onBack
            )
        }
    ) { pad ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(pad)
                .verticalScroll(rememberScrollState())
                .padding(16.dp)
                .navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            // Card 1: Customer Details
            ElfakherSectionCard(
                title = "بيانات الزبون",
                subtitle = "الاسم إجباري والهاتف لتسهيل التواصل عند الجاهزية",
                icon = Icons.Default.Person,
                accentColor = MyStoreColors.AtelierEmerald
            ) {
                OutlinedTextField(
                    value = customerName,
                    onValueChange = { customerName = it },
                    label = { Text("اسم الزبون *") },
                    leadingIcon = { Icon(Icons.Default.Badge, null, tint = MyStoreColors.AtelierEmerald) },
                    singleLine = true,
                    shape = fieldShape,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = customerPhone,
                    onValueChange = { customerPhone = it },
                    label = { Text("رقم الهاتف (اختياري)") },
                    leadingIcon = { Icon(Icons.Default.Phone, null, tint = MyStoreColors.MutedInk) },
                    singleLine = true,
                    shape = fieldShape,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )
            }

            // Card 2: Add Piece Builder
            ElfakherSectionCard(
                title = "إضافة قطعة إلى الطلب",
                subtitle = "اختر نوع القطعة وأضف ما تشاء في نفس الوصل",
                icon = Icons.Default.AddCircleOutline,
                accentColor = MyStoreColors.ChampagneGold
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf(
                        OrderItemKind.CUSTOM_SHOP_FABRIC to "قماش المحل",
                        OrderItemKind.CUSTOMER_OWN_FABRIC to "قماش الزبون",
                        OrderItemKind.BRICOLE to "بريكول"
                    ).forEach { (kind, shortLabel) ->
                        val selected = activeKind == kind
                        val (softBg, inkColor) = itemKindColors(kind)
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = if (selected) inkColor else softBg,
                            border = BorderStroke(1.dp, if (selected) inkColor else inkColor.copy(alpha = 0.25f)),
                            modifier = Modifier
                                .weight(1f)
                                .height(44.dp)
                                .clickable {
                                    activeKind = kind
                                    itemDesc = when (kind) {
                                        OrderItemKind.CUSTOM_SHOP_FABRIC -> "عباية تفصيل"
                                        OrderItemKind.CUSTOMER_OWN_FABRIC -> "خياطة قماش الزبون"
                                        OrderItemKind.BRICOLE -> ""
                                    }
                                    tailoringStr = when (kind) {
                                        OrderItemKind.CUSTOM_SHOP_FABRIC -> "2500"
                                        OrderItemKind.CUSTOMER_OWN_FABRIC -> "4000"
                                        OrderItemKind.BRICOLE -> ""
                                    }
                                    if (kind == OrderItemKind.BRICOLE) {
                                        bricoleNeedsFabric = false
                                        metersStr = "0.5"
                                        parsedCm = Centimeters(50)
                                    } else if (kind == OrderItemKind.CUSTOM_SHOP_FABRIC) {
                                        metersStr = "3.0"
                                        parsedCm = Centimeters(300)
                                    }
                                }
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = shortLabel,
                                    color = if (selected) Color.White else inkColor,
                                    style = MaterialTheme.typography.labelMedium,
                                    fontWeight = FontWeight.ExtraBold,
                                    maxLines = 1
                                )
                            }
                        }
                    }
                }

                when (activeKind) {
                    OrderItemKind.CUSTOM_SHOP_FABRIC -> {
                        Text(
                            "اختر نوع القماش (${fabrics.size}):",
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.Bold,
                            color = MyStoreColors.SlateInk
                        )
                        FabricPickerStrip(
                            fabrics = fabrics,
                            selectedFabric = selectedFabric,
                            onSelect = { selectedFabric = it }
                        )
                        MetersInputField(
                            value = metersStr,
                            onValueChange = { raw, cm -> metersStr = raw; parsedCm = cm },
                            showQuickPresets = true
                        )
                        DzdAmountField(
                            value = tailoringStr,
                            onValueChange = { tailoringStr = it },
                            label = "سعر الخياطة (منفصل عن القماش)"
                        )
                    }
                    OrderItemKind.CUSTOMER_OWN_FABRIC -> {
                        Surface(
                            color = MyStoreColors.ChampagneSoft,
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(10.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(Icons.Default.ContentCut, null, tint = Color(0xFF926916), modifier = Modifier.size(18.dp))
                                Text(
                                    "لا يخصم أي متر من مخزون المحل — أدخل المبلغ الإجمالي فقط.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = Color(0xFF78530E),
                                    fontWeight = FontWeight.SemiBold
                                )
                            }
                        }
                        DzdAmountField(
                            value = tailoringStr,
                            onValueChange = { tailoringStr = it },
                            label = "المبلغ الإجمالي للخياطة (دج) *"
                        )
                    }
                    OrderItemKind.BRICOLE -> {
                        DzdAmountField(
                            value = tailoringStr,
                            onValueChange = { tailoringStr = it },
                            label = "تكلفة العمل / التعديل (دج)"
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                "إضافة قطعة قماش من المحل",
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.SemiBold,
                                color = MyStoreColors.SlateInk
                            )
                            Switch(
                                checked = bricoleNeedsFabric,
                                onCheckedChange = { bricoleNeedsFabric = it }
                            )
                        }
                        if (bricoleNeedsFabric) {
                            FabricPickerStrip(
                                fabrics = fabrics,
                                selectedFabric = selectedFabric,
                                onSelect = { selectedFabric = it }
                            )
                            MetersInputField(
                                value = metersStr,
                                onValueChange = { raw, cm -> metersStr = raw; parsedCm = cm },
                                label = "أمتار قطعة التعديل (مثلاً 0.5)"
                            )
                        }
                    }
                }

                OutlinedTextField(
                    value = itemDesc,
                    onValueChange = { itemDesc = it },
                    label = { Text("وصف القطعة / الموديل *") },
                    singleLine = true,
                    shape = fieldShape,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )

                // Live subtotal preview for draft line
                if (draftFabricSale > 0L || draftTailoring > 0L) {
                    Surface(
                        color = MyStoreColors.InputFill,
                        shape = RoundedCornerShape(12.dp),
                        border = BorderStroke(1.dp, MyStoreColors.WarmBorder),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                "مجموع هذه القطعة:",
                                style = MaterialTheme.typography.bodySmall,
                                color = MyStoreColors.MutedInk,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                AlgerianMoneyFormatter.formatDzd(draftFabricSale + draftTailoring),
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.ExtraBold,
                                color = MyStoreColors.AtelierEmerald
                            )
                        }
                    }
                }

                ElfakherPrimaryButton(
                    text = "+ إضافة القطعة إلى الطلب",
                    enabled = canAddLine,
                    containerColor = MyStoreColors.Obsidian,
                    contentColor = MyStoreColors.ChampagneGold,
                    onClick = {
                        val useShopFabric = activeKind == OrderItemKind.CUSTOM_SHOP_FABRIC ||
                            (activeKind == OrderItemKind.BRICOLE && bricoleNeedsFabric)
                        draftLines.add(
                            DraftUnifiedLine(
                                kind = activeKind,
                                description = itemDesc.trim(),
                                fabric = if (useShopFabric) selectedFabric else null,
                                lengthCm = if (useShopFabric) parsedCm else null,
                                tailoringDzd = draftTailoring
                            )
                        )
                        if (activeKind == OrderItemKind.BRICOLE) {
                            itemDesc = ""
                            tailoringStr = ""
                        }
                    }
                )
            }

            // Card 3: Added Lines List
            ElfakherSectionCard(
                title = "قطع الطلب المضافة (${draftLines.size})",
                icon = Icons.Default.Checklist,
                accentColor = MyStoreColors.Sapphire
            ) {
                if (draftLines.isEmpty()) {
                    Text(
                        "لم تضف أي قطعة بعد — أضف أول قطعة من الأعلى.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MyStoreColors.MutedInk
                    )
                } else {
                    draftLines.forEachIndexed { idx, line ->
                        val (badgeBg, badgeInk) = itemKindColors(line.kind)
                        Surface(
                            color = MyStoreColors.InputFill,
                            shape = RoundedCornerShape(14.dp),
                            border = BorderStroke(1.dp, MyStoreColors.WarmBorder),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Column(
                                    modifier = Modifier.weight(1f),
                                    verticalArrangement = Arrangement.spacedBy(4.dp)
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                                    ) {
                                        ElfakherStatusBadge(
                                            label = line.kind.labelAr,
                                            containerColor = badgeBg,
                                            contentColor = badgeInk
                                        )
                                        Text(
                                            "${idx + 1}. ${line.description}",
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.Bold,
                                            color = MyStoreColors.SlateInk,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    if (line.fabric != null && line.lengthCm != null) {
                                        Text(
                                            "${line.fabric.name} • ${line.lengthCm.toDisplayMeters()} (${AlgerianMoneyFormatter.formatDzd(line.fabricSaleDzd)})",
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MyStoreColors.MutedInk
                                        )
                                    }
                                    Text(
                                        "خياطة/عمل: ${AlgerianMoneyFormatter.formatDzd(line.tailoringDzd)}  •  الإجمالي: ${AlgerianMoneyFormatter.formatDzd(line.lineTotalDzd)}",
                                        style = MaterialTheme.typography.labelSmall,
                                        fontWeight = FontWeight.Bold,
                                        color = MyStoreColors.SlateInk
                                    )
                                }
                                IconButton(onClick = { draftLines.removeAt(idx) }) {
                                    Icon(Icons.Default.DeleteOutline, "حذف", tint = MyStoreColors.DangerRed)
                                }
                            }
                        }
                    }
                }
            }

            // Card 4: Dark Obsidian Receipt Summary & Deposit
            Surface(
                shape = RoundedCornerShape(22.dp),
                color = MyStoreColors.Obsidian,
                border = BorderStroke(1.5.dp, MyStoreColors.ChampagneGold.copy(alpha = 0.55f)),
                shadowElevation = 6.dp,
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(
                        "ملخص الفاتورة",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.ExtraBold,
                        color = MyStoreColors.ChampagneGold
                    )
                    ReceiptRow("إجمالي القماش وحده", AlgerianMoneyFormatter.formatDzd(fabricTotal), Color.White)
                    ReceiptRow("إجمالي الخياطة والبريكول", AlgerianMoneyFormatter.formatDzd(tailoringTotal), Color.White)
                    HorizontalDivider(color = Color.White.copy(alpha = 0.16f), modifier = Modifier.padding(vertical = 4.dp))
                    ReceiptRow(
                        "الإجمالي الكلي",
                        AlgerianMoneyFormatter.formatDzd(grandTotal),
                        MyStoreColors.ChampagneGold,
                        boldLarge = true
                    )
                    if (deposit > 0L) {
                        ReceiptRow("المتبقي عند الاستلام", AlgerianMoneyFormatter.formatDzd(remaining), Color(0xFF6EE7B7))
                    }
                }
            }

            ElfakherSectionCard(
                title = "العربون والملاحظات",
                icon = Icons.Default.Payments,
                accentColor = MyStoreColors.AtelierEmerald
            ) {
                DzdAmountField(
                    value = depositStr,
                    onValueChange = { depositStr = it },
                    label = "العربون المقبوض الآن (دج)"
                )
                OutlinedTextField(
                    value = notes,
                    onValueChange = { notes = it },
                    label = { Text("ملاحظات إضافية (اختياري)") },
                    shape = fieldShape,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )
            }

            ElfakherPrimaryButton(
                text = if (isSubmitting) "جارٍ التسجيل..." else "تأكيد وتسجيل الطلب الشامل",
                icon = Icons.Default.CheckCircle,
                isLoading = isSubmitting,
                enabled = customerName.trim().length >= 2 &&
                    draftLines.isNotEmpty() &&
                    grandTotal > 0L &&
                    deposit <= grandTotal,
                onClick = {
                    onSubmit(
                        CreateUnifiedOrderRequest(
                            customerName = customerName.trim(),
                            customerPhone = customerPhone.trim().ifBlank { null },
                            items = draftLines.map { line ->
                                UnifiedOrderItemRequest(
                                    itemKind = line.kind,
                                    description = line.description,
                                    fabricId = line.fabric?.id,
                                    lengthCm = line.lengthCm?.value,
                                    tailoringPriceDzd = line.tailoringDzd
                                )
                            },
                            depositPaidDzd = deposit,
                            notes = notes.trim().ifBlank { null }
                        )
                    )
                }
            )
        }
    }
}

@Composable
private fun ReceiptRow(
    label: String,
    value: String,
    valueColor: Color,
    boldLarge: Boolean = false
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = label,
            color = Color.White.copy(alpha = if (boldLarge) 1f else 0.78f),
            style = if (boldLarge) MaterialTheme.typography.titleSmall else MaterialTheme.typography.bodyMedium,
            fontWeight = if (boldLarge) FontWeight.Bold else FontWeight.Normal
        )
        Text(
            text = value,
            color = valueColor,
            style = if (boldLarge) MaterialTheme.typography.titleLarge else MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.Black
        )
    }
}
