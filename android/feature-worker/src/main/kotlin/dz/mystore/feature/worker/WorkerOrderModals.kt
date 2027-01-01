package dz.mystore.feature.worker

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.*
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.components.ElfakherStatusBadge
import dz.mystore.core.ui.theme.MyStoreColors
import java.time.LocalDate

/**
 * Unified Full & Partial Delivery Settlement Modal (Anti-"نقصلي شوي وحشمت" Guard):
 * - Allows selecting ALL remaining pieces OR specific pieces (Partial Pickup / Layaway Hold).
 * - Shows exact live math for selected pieces, unapplied deposit pool, carried-over deposit,
 *   or shortfall classification (Concession / Credit Debt / Split) with clear Worker warning.
 */
@Composable
fun DeliverySettlementDialog(
    order: WorkerOrderDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (DeliverOrderItemsRequest) -> Unit
) {
    val allUndelivered = remember(order) {
        order.items.filter { !it.isDelivered && it.itemStatus != OrderItemStatus.CANCELLED }
    }
    val deliverableItems = remember(allUndelivered) {
        allUndelivered.filter { it.itemStatus != OrderItemStatus.IN_ALTERATION }
    }
    val alteredUndelivered = remember(allUndelivered) {
        allUndelivered.filter { it.itemStatus == OrderItemStatus.IN_ALTERATION }
    }

    val selectedIds = remember(order) {
        val readyOnes = deliverableItems.filter { it.itemStatus == OrderItemStatus.READY }
        val defaults = if (readyOnes.isNotEmpty()) readyOnes else deliverableItems
        mutableStateListOf<String>().apply { addAll(defaults.map { it.id }) }
    }

    val selectedItems = deliverableItems.filter { it.id in selectedIds }
    val selectedTotal = selectedItems.sumOf { it.fabricSaleTotalDzd + it.tailoringPriceDzd }
    val allUndeliveredTotal = allUndelivered.sumOf { it.fabricSaleTotalDzd + it.tailoringPriceDzd }
    val remainingHeldTotal = (allUndeliveredTotal - selectedTotal).coerceAtLeast(0L)
    val remainingHeldCount = allUndelivered.size - selectedItems.size
    val isPartial = remainingHeldCount > 0

    val oldUnapplied = order.unappliedDepositDzd
    val minCashToCover = (selectedTotal - oldUnapplied).coerceAtLeast(0L)
    val maxCashAllowed = (allUndeliveredTotal - oldUnapplied).coerceAtLeast(0L)

    var cashStr by remember(order.id) { mutableStateOf(minCashToCover.toString()) }
    LaunchedEffect(selectedIds.toList()) {
        cashStr = minCashToCover.toString()
    }

    var shortfallMode by remember { mutableStateOf("DEBT") } // CONCESSION | DEBT | SPLIT
    var concessionStr by remember { mutableStateOf("0") }
    var concessionReason by remember { mutableStateOf("") }
    var holdDaysChoice by remember { mutableStateOf<Int?>(null) } // null | 7 | 15 | 30

    val cash = cashStr.toLongOrNull() ?: 0L
    val availableBeforeShortfall = oldUnapplied + cash
    val shortfall = (selectedTotal - availableBeforeShortfall).coerceAtLeast(0L)
    val carriedOverDeposit = if (shortfall == 0L && isPartial) {
        (availableBeforeShortfall - selectedTotal).coerceAtLeast(0L)
    } else 0L

    val (concession, debt) = when {
        shortfall == 0L -> 0L to 0L
        shortfallMode == "CONCESSION" -> shortfall to 0L
        shortfallMode == "DEBT" -> 0L to shortfall
        else -> {
            val c = (concessionStr.toLongOrNull() ?: 0L).coerceIn(0L, shortfall)
            c to (shortfall - c)
        }
    }

    val cashWithinBounds = if (isPartial) {
        cash <= maxCashAllowed && carriedOverDeposit <= remainingHeldTotal
    } else {
        cash <= minCashToCover
    }

    val settlementExact = if (isPartial) {
        if (debt > 0L) {
            oldUnapplied + cash + concession + debt == selectedTotal
        } else {
            availableBeforeShortfall + concession >= selectedTotal && carriedOverDeposit <= remainingHeldTotal
        }
    } else {
        oldUnapplied + cash + concession + debt == selectedTotal
    }

    val valid = selectedItems.isNotEmpty() &&
        cashWithinBounds &&
        settlementExact &&
        (concession == 0L || concessionReason.trim().length >= 3)

    val holdDateIso: String? = remember(holdDaysChoice, isPartial) {
        if (!isPartial || holdDaysChoice == null) null
        else LocalDate.now().plusDays(holdDaysChoice!!.toLong()).toString()
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        shape = RoundedCornerShape(24.dp),
        containerColor = MyStoreColors.IvoryCard,
        title = {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    if (isPartial) "تسليم جزئي للطلب #${order.orderNumber}"
                    else "تسليم وتسوية الطلب #${order.orderNumber}",
                    fontWeight = FontWeight.ExtraBold,
                    color = MyStoreColors.SlateInk
                )
                Text(order.customerName, style = MaterialTheme.typography.bodySmall, color = MyStoreColors.MutedInk)
            }
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                // Piece Selection List
                if (allUndelivered.size > 1 || alteredUndelivered.isNotEmpty()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            "اختر القطع التي يأخذها الزبون اليوم:",
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.ExtraBold,
                            color = MyStoreColors.SlateInk
                        )
                        if (deliverableItems.size > 1) {
                            TextButton(
                                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp),
                                onClick = {
                                    if (selectedIds.size == deliverableItems.size) {
                                        selectedIds.clear()
                                        deliverableItems.firstOrNull()?.let { selectedIds.add(it.id) }
                                    } else {
                                        selectedIds.clear()
                                        selectedIds.addAll(deliverableItems.map { it.id })
                                    }
                                }
                            ) {
                                Text(
                                    if (selectedIds.size == deliverableItems.size) "قطعة واحدة" else "تحديد الكل",
                                    style = MaterialTheme.typography.labelSmall,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                        }
                    }

                    deliverableItems.forEach { item ->
                        val checked = item.id in selectedIds
                        val itemPrice = item.fabricSaleTotalDzd + item.tailoringPriceDzd
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = if (checked) MyStoreColors.EmeraldSoft else MyStoreColors.InputFill,
                            border = BorderStroke(
                                1.dp,
                                if (checked) MyStoreColors.AtelierEmerald.copy(alpha = 0.4f) else MyStoreColors.WarmBorder
                            ),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    if (checked) selectedIds.remove(item.id) else selectedIds.add(item.id)
                                }
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Checkbox(
                                    checked = checked,
                                    onCheckedChange = { c ->
                                        if (c) {
                                            if (item.id !in selectedIds) selectedIds.add(item.id)
                                        } else {
                                            selectedIds.remove(item.id)
                                        }
                                    },
                                    modifier = Modifier.size(22.dp)
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        item.description,
                                        style = MaterialTheme.typography.bodySmall,
                                        fontWeight = FontWeight.Bold,
                                        color = MyStoreColors.SlateInk,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                    Text(
                                        "${item.itemKind.labelAr} • ${item.itemStatus.labelAr}",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MyStoreColors.MutedInk
                                    )
                                }
                                Text(
                                    AlgerianMoneyFormatter.formatDzd(itemPrice),
                                    style = MaterialTheme.typography.labelMedium,
                                    fontWeight = FontWeight.ExtraBold,
                                    color = MyStoreColors.SlateInk
                                )
                            }
                        }
                    }

                    alteredUndelivered.forEach { item ->
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = MyStoreColors.AmberSoft,
                            border = BorderStroke(1.dp, MyStoreColors.WarningAmber.copy(alpha = 0.35f)),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    "${item.description} (قيد التعديل)",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MyStoreColors.WarningAmber,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.weight(1f)
                                )
                                ElfakherStatusBadge("موقوف", MyStoreColors.IvoryCard, MyStoreColors.WarningAmber)
                            }
                        }
                    }
                }

                // Live Financial Summary Card
                Surface(
                    color = MyStoreColors.EmeraldSoft,
                    shape = RoundedCornerShape(14.dp),
                    border = BorderStroke(1.dp, MyStoreColors.AtelierEmerald.copy(alpha = 0.25f)),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text("قيمة القطع المختارة:", style = MaterialTheme.typography.bodySmall, color = MyStoreColors.SlateInk)
                            Text(AlgerianMoneyFormatter.formatDzd(selectedTotal), style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.ExtraBold)
                        }
                        if (oldUnapplied > 0L) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                Text("العربون المتاح بالطلب:", style = MaterialTheme.typography.bodySmall, color = MyStoreColors.AtelierEmerald)
                                Text("- ${AlgerianMoneyFormatter.formatDzd(oldUnapplied)}", style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.Bold, color = MyStoreColors.AtelierEmerald)
                            }
                        }
                        HorizontalDivider(color = MyStoreColors.AtelierEmerald.copy(alpha = 0.2f))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text("المطلوب اليوم للقطع المختارة:", style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Bold, color = MyStoreColors.SlateInk)
                            Text(
                                AlgerianMoneyFormatter.formatDzd(minCashToCover),
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Black,
                                color = MyStoreColors.AtelierEmerald
                            )
                        }
                    }
                }

                DzdAmountField(
                    value = cashStr,
                    onValueChange = { cashStr = it },
                    label = "المبلغ الفعلي المقبوض نقداً اليوم"
                )

                // Partial Delivery Layaway Hold Banner & Carried-over Deposit
                if (isPartial) {
                    Surface(
                        color = MyStoreColors.ChampagneSoft,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, MyStoreColors.ChampagneGold.copy(alpha = 0.45f)),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(10.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Text(
                                "سيبقى $remainingHeldCount قطعة محجوزة في المحل بقيمة ${AlgerianMoneyFormatter.formatDzd(remainingHeldTotal)}",
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.ExtraBold,
                                color = MyStoreColors.SlateInk
                            )
                            if (carriedOverDeposit > 0L) {
                                Text(
                                    "سيرحّل ${AlgerianMoneyFormatter.formatDzd(carriedOverDeposit)} كعربون للقطع المحجوزة (المتبقي لاحقاً: ${AlgerianMoneyFormatter.formatDzd((remainingHeldTotal - carriedOverDeposit).coerceAtLeast(0L))})",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MyStoreColors.AtelierEmerald,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                            Text(
                                "موعد متوقع لتكملة الدفع والاستلام (اختياري):",
                                style = MaterialTheme.typography.labelSmall,
                                color = MyStoreColors.MutedInk
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                listOf(7 to "أسبوع", 15 to "15 يوم", 30 to "شهر").forEach { (days, label) ->
                                    FilterChip(
                                        selected = holdDaysChoice == days,
                                        onClick = { holdDaysChoice = if (holdDaysChoice == days) null else days },
                                        label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                                    )
                                }
                            }
                            holdDateIso?.let {
                                Text(
                                    "التاريخ المسجّل للحجز: $it",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MyStoreColors.SlateInk,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                        }
                    }
                }

                if (!cashWithinBounds) {
                    Text(
                        "المبلغ المدخل يتجاوز الحد المسموح (${AlgerianMoneyFormatter.formatDzd(if (isPartial) maxCashAllowed else minCashToCover)})",
                        style = MaterialTheme.typography.labelSmall,
                        color = MyStoreColors.DangerRed,
                        fontWeight = FontWeight.Bold
                    )
                }

                if (shortfall > 0L) {
                    Surface(
                        color = MyStoreColors.AmberSoft,
                        shape = RoundedCornerShape(14.dp),
                        border = BorderStroke(1.dp, MyStoreColors.WarningAmber.copy(alpha = 0.35f)),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text(
                                if (isPartial)
                                    "تنبيه: المبلغ أقل من قيمة القطع المأخوذة اليوم بفارق ${AlgerianMoneyFormatter.formatDzd(shortfall)} — يجب تصنيفه:"
                                else
                                    "فارق ناقص قدره ${AlgerianMoneyFormatter.formatDzd(shortfall)} — يجب تصنيفه:",
                                fontWeight = FontWeight.Bold,
                                color = MyStoreColors.WarningAmber,
                                style = MaterialTheme.typography.bodySmall
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                FilterChip(
                                    selected = shortfallMode == "DEBT",
                                    onClick = { shortfallMode = "DEBT" },
                                    label = { Text("كريدي") }
                                )
                                FilterChip(
                                    selected = shortfallMode == "CONCESSION",
                                    onClick = { shortfallMode = "CONCESSION" },
                                    label = { Text("تخفيض") }
                                )
                                FilterChip(
                                    selected = shortfallMode == "SPLIT",
                                    onClick = { shortfallMode = "SPLIT" },
                                    label = { Text("تقسيم") }
                                )
                            }
                            if (shortfallMode == "SPLIT") {
                                DzdAmountField(
                                    value = concessionStr,
                                    onValueChange = { concessionStr = it },
                                    label = "التخفيض (والباقي كريدي: ${AlgerianMoneyFormatter.formatDzd(debt)})"
                                )
                            }
                            if (concession > 0L) {
                                Text(
                                    "تنبيه: يُسجَّل التخفيض (${AlgerianMoneyFormatter.formatDzd(concession)}) باسمك وتوقيتك في سجل المحل.",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MyStoreColors.DangerRed,
                                    fontWeight = FontWeight.Bold
                                )
                                OutlinedTextField(
                                    value = concessionReason,
                                    onValueChange = { concessionReason = it },
                                    label = { Text("سبب التخفيض (إجباري)") },
                                    shape = RoundedCornerShape(12.dp),
                                    modifier = Modifier.fillMaxWidth()
                                )
                            }
                            if (debt > 0L) {
                                Text(
                                    "سيُفتح دين (كريدي) على ${order.customerName} بقيمة ${AlgerianMoneyFormatter.formatDzd(debt)}.",
                                    style = MaterialTheme.typography.labelSmall,
                                    fontWeight = FontWeight.Bold,
                                    color = MyStoreColors.SlateInk
                                )
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(
                enabled = valid && !isSubmitting,
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald),
                onClick = {
                    onConfirm(
                        DeliverOrderItemsRequest(
                            itemIds = selectedItems.map { it.id },
                            deliveryCashPaidDzd = cash,
                            deliveryConcessionDzd = concession,
                            concessionReason = concessionReason.trim().takeIf { concession > 0L },
                            debtCreatedDzd = debt,
                            holdUntilDate = holdDateIso
                        )
                    )
                }
            ) {
                Text(
                    when {
                        isSubmitting -> "جارٍ الحفظ..."
                        isPartial -> "تأكيد التسليم الجزئي (${selectedItems.size})"
                        else -> "تأكيد التسليم الكامل"
                    },
                    fontWeight = FontWeight.Bold
                )
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("إلغاء") }
        }
    )
}

/**
 * Free Alteration / Rework Modal (Before OR After Delivery — Zero Financial Mutation):
 * Lets worker record why the abaya went back to the workshop with 1-tap quick reasons.
 */
@Composable
fun ItemAlterationDialog(
    orderNumber: Long,
    item: WorkerOrderItemDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit
) {
    var reason by remember { mutableStateOf("") }
    val presets = listOf("تقصير الطول", "تضييق الأكمام", "تضييق العرض", "تعديل الكتف/الرقبة")

    AlertDialog(
        onDismissRequest = onDismiss,
        shape = RoundedCornerShape(24.dp),
        containerColor = MyStoreColors.IvoryCard,
        title = {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    "إرجاع قطعة للتعديل — طلب #$orderNumber",
                    fontWeight = FontWeight.ExtraBold,
                    color = MyStoreColors.SlateInk
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text(item.description, style = MaterialTheme.typography.bodySmall, color = MyStoreColors.MutedInk)
                    ElfakherStatusBadge(
                        label = if (item.isDelivered) "بعد الاستلام • مجاني" else "قبل الاستلام • مجاني",
                        containerColor = MyStoreColors.AmberSoft,
                        contentColor = MyStoreColors.WarningAmber
                    )
                }
            }
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    "التعديل مجاني لتتبع القطعة في الورشة دون أي تغيير مالي أو تكرار في حساب الخياط.",
                    style = MaterialTheme.typography.labelSmall,
                    color = MyStoreColors.MutedInk
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    presets.take(2).forEach { p ->
                        FilterChip(
                            selected = reason == p,
                            onClick = { reason = p },
                            label = { Text(p, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    presets.drop(2).forEach { p ->
                        FilterChip(
                            selected = reason == p,
                            onClick = { reason = p },
                            label = { Text(p, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                OutlinedTextField(
                    value = reason,
                    onValueChange = { reason = it },
                    label = { Text("تفاصيل التعديل المطلوب (إجباري)") },
                    placeholder = { Text("مثلاً: تقصير 3 سم وتضييق الأكمام") },
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth()
                )
            }
        },
        confirmButton = {
            Button(
                enabled = reason.trim().length >= 3 && !isSubmitting,
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.WarningAmber),
                onClick = { onConfirm(reason.trim()) }
            ) {
                Text(if (isSubmitting) "جارٍ التسجيل..." else "إرسال للورشة", fontWeight = FontWeight.Bold, color = Color.White)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("إلغاء") }
        }
    )
}

/**
 * Order Cancellation Modal supporting full OR remaining-only cancellation (for PARTIALLY_DELIVERED orders),
 * flexible deposit refund/forfeit on `unappliedDepositDzd`,
 * and all 3 fabric outcomes (RETURN_TO_STOCK | SPOILED_CUT_LOSS | CONVERTED_TO_READY_MADE).
 */
@Composable
fun OrderCancellationDialog(
    order: WorkerOrderDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (CancelOrderRequest) -> Unit
) {
    val isPartial = order.status == OrderStatus.PARTIALLY_DELIVERED
    val remainingDeposit = order.unappliedDepositDzd
    val remainingItems = remember(order) {
        order.items.filter { !it.isDelivered && it.itemStatus != OrderItemStatus.CANCELLED }
    }
    val fabricItems = remember(remainingItems) { remainingItems.filter { it.fabricId != null } }

    var reason by remember { mutableStateOf("") }
    var depositAction by remember { mutableStateOf(DepositCancelAction.FULL_REFUND) }
    var partialRefundStr by remember { mutableStateOf("0") }
    var tailoringCompleted by remember {
        mutableStateOf(remainingItems.any { it.itemStatus == OrderItemStatus.READY })
    }
    val fabricActions = remember(order) {
        mutableStateMapOf<String, CancellationFabricAction>().apply {
            fabricItems.forEach { put(it.id, CancellationFabricAction.RETURN_TO_STOCK) }
        }
    }

    val valid = reason.trim().length >= 3 &&
        (depositAction != DepositCancelAction.PARTIAL_REFUND ||
            (partialRefundStr.toLongOrNull() ?: -1L) in 0L..remainingDeposit)

    AlertDialog(
        onDismissRequest = onDismiss,
        shape = RoundedCornerShape(24.dp),
        containerColor = MyStoreColors.IvoryCard,
        title = {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    if (isPartial) "إلغاء القطع المتبقية — طلب #${order.orderNumber}"
                    else "إلغاء الطلب #${order.orderNumber}",
                    fontWeight = FontWeight.ExtraBold,
                    color = MyStoreColors.DangerRed
                )
                if (isPartial) {
                    Text(
                        "القطع المُسلّمة سابقاً محفوظة ولن تتأثر بالإلغاء.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MyStoreColors.MutedInk
                    )
                }
            }
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                OutlinedTextField(
                    value = reason,
                    onValueChange = { reason = it },
                    label = { Text("سبب الإلغاء (إجباري)") },
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth()
                )

                if (remainingDeposit > 0L) {
                    Text(
                        "مصير العربون المتبقي (${AlgerianMoneyFormatter.formatDzd(remainingDeposit)}):",
                        fontWeight = FontWeight.Bold,
                        color = MyStoreColors.SlateInk
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChip(
                            selected = depositAction == DepositCancelAction.FULL_REFUND,
                            onClick = { depositAction = DepositCancelAction.FULL_REFUND },
                            label = { Text("إرجاع كامل") }
                        )
                        FilterChip(
                            selected = depositAction == DepositCancelAction.PARTIAL_REFUND,
                            onClick = { depositAction = DepositCancelAction.PARTIAL_REFUND },
                            label = { Text("جزئي") }
                        )
                        FilterChip(
                            selected = depositAction == DepositCancelAction.FORFEIT_ALL,
                            onClick = { depositAction = DepositCancelAction.FORFEIT_ALL },
                            label = { Text("تعويض قص") }
                        )
                    }
                    if (depositAction == DepositCancelAction.PARTIAL_REFUND) {
                        DzdAmountField(
                            value = partialRefundStr,
                            onValueChange = { partialRefundStr = it },
                            label = "المبلغ المُرجع للزبون من الصندوق"
                        )
                    }
                }

                if (fabricItems.isNotEmpty()) {
                    Text("مصير القماش للقطع الملغاة:", fontWeight = FontWeight.Bold, color = MyStoreColors.SlateInk)
                    fabricItems.forEach { item ->
                        val curr = fabricActions[item.id] ?: CancellationFabricAction.RETURN_TO_STOCK
                        Surface(
                            color = MyStoreColors.InputFill,
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, MyStoreColors.WarmBorder),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Column(
                                modifier = Modifier.padding(10.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    val (kb, ki) = itemKindColors(item.itemKind)
                                    ElfakherStatusBadge(item.itemKind.labelAr, kb, ki)
                                    Text(
                                        "${item.description} (${formatCmAsMeters(item.lengthCm.toLong())})",
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.Bold,
                                        color = MyStoreColors.SlateInk
                                    )
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                    FilterChip(
                                        selected = curr == CancellationFabricAction.RETURN_TO_STOCK,
                                        onClick = { fabricActions[item.id] = CancellationFabricAction.RETURN_TO_STOCK },
                                        label = { Text("إرجاع للمخزون", style = MaterialTheme.typography.labelSmall) }
                                    )
                                    FilterChip(
                                        selected = curr == CancellationFabricAction.SPOILED_CUT_LOSS,
                                        onClick = { fabricActions[item.id] = CancellationFabricAction.SPOILED_CUT_LOSS },
                                        label = { Text("تالف/مقصوص", style = MaterialTheme.typography.labelSmall) }
                                    )
                                    FilterChip(
                                        selected = curr == CancellationFabricAction.CONVERTED_TO_READY_MADE,
                                        onClick = { fabricActions[item.id] = CancellationFabricAction.CONVERTED_TO_READY_MADE },
                                        label = { Text("تحويل لجاهز", style = MaterialTheme.typography.labelSmall) }
                                    )
                                }
                            }
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        "هل تم إنجاز الخياطة للقطع الملغاة قبل الإلغاء؟",
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier.weight(1f)
                    )
                    Switch(checked = tailoringCompleted, onCheckedChange = { tailoringCompleted = it })
                }
            }
        },
        confirmButton = {
            Button(
                enabled = valid && !isSubmitting,
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.DangerRed),
                onClick = {
                    onConfirm(
                        CancelOrderRequest(
                            reason = reason.trim(),
                            depositAction = if (remainingDeposit == 0L) DepositCancelAction.FORFEIT_ALL else depositAction,
                            refundDzd = if (depositAction == DepositCancelAction.PARTIAL_REFUND) {
                                partialRefundStr.toLongOrNull() ?: 0L
                            } else null,
                            tailoringCompleted = tailoringCompleted,
                            fabricDispositions = fabricItems.map { item ->
                                CancelFabricDispositionRequest(
                                    orderItemId = item.id,
                                    action = fabricActions[item.id] ?: CancellationFabricAction.RETURN_TO_STOCK,
                                    readyMadeTitle = item.description
                                )
                            }
                        )
                    )
                }
            ) {
                Text(if (isSubmitting) "جارٍ الإلغاء..." else "تأكيد الإلغاء", fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("تراجع") }
        }
    )
}
