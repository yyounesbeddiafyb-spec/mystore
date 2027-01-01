package dz.mystore.feature.worker

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.*
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.theme.MyStoreColors

/**
 * Delivery & Settlement Modal (Anti-"نقصلي شوي وحشمت" Guard):
 * Shows remaining due; worker enters actual cash received; ANY shortfall MUST be
 * explicitly classified into Delivery Discount (logged with worker name & reason)
 * or Customer Debt (Credit / كريدي) or exact zero-sum split!
 */
@Composable
fun DeliverySettlementDialog(
    order: WorkerOrderDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (DeliverOrderRequest) -> Unit
) {
    val remaining = order.remainingBeforeDeliveryDzd
    var cashStr by remember { mutableStateOf(remaining.toString()) }
    var shortfallMode by remember { mutableStateOf("CONCESSION") } // CONCESSION | DEBT | SPLIT
    var concessionStr by remember { mutableStateOf("0") }
    var concessionReason by remember { mutableStateOf("") }

    val cash = cashStr.toLongOrNull() ?: 0L
    val shortfall = (remaining - cash).coerceAtLeast(0L)

    val (concession, debt) = when {
        shortfall == 0L -> 0L to 0L
        shortfallMode == "CONCESSION" -> shortfall to 0L
        shortfallMode == "DEBT" -> 0L to shortfall
        else -> {
            val c = (concessionStr.toLongOrNull() ?: 0L).coerceIn(0L, shortfall)
            c to (shortfall - c)
        }
    }

    val valid = cash <= remaining &&
        (cash + concession + debt == remaining) &&
        (concession == 0L || concessionReason.trim().length >= 3)

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("تسليم وتسوية الطلب #${order.orderNumber}", fontWeight = FontWeight.Bold) },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text("الزبون: ${order.customerName}")
                Text(
                    "المتبقي المطلوب: ${AlgerianMoneyFormatter.formatDzd(remaining)}",
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.primary
                )

                DzdAmountField(
                    value = cashStr,
                    onValueChange = { cashStr = it },
                    label = "المبلغ الفعلي المقبوض نقداً"
                )

                if (shortfall > 0L) {
                    Surface(
                        color = MyStoreColors.WarningAmber.copy(alpha = 0.14f),
                        shape = MaterialTheme.shapes.medium
                    ) {
                        Column(
                            modifier = Modifier.padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text(
                                "يوجد فارق ناقص قدره ${AlgerianMoneyFormatter.formatDzd(shortfall)} — يجب تصنيفه:",
                                fontWeight = FontWeight.Bold,
                                color = MyStoreColors.WarningAmber
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                FilterChip(
                                    selected = shortfallMode == "CONCESSION",
                                    onClick = { shortfallMode = "CONCESSION" },
                                    label = { Text("تخفيض") }
                                )
                                FilterChip(
                                    selected = shortfallMode == "DEBT",
                                    onClick = { shortfallMode = "DEBT" },
                                    label = { Text("كريدي") }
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
                                    label = "مبلغ التخفيض (والباقي كريدي: ${AlgerianMoneyFormatter.formatDzd(debt)})"
                                )
                            }
                            if (concession > 0L) {
                                Text(
                                    "تنبيه: يُسجَّل التخفيض (${AlgerianMoneyFormatter.formatDzd(concession)}) باسمك وتوقيتك في سجل المحل.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MyStoreColors.DangerRed,
                                    fontWeight = FontWeight.SemiBold
                                )
                                OutlinedTextField(
                                    value = concessionReason,
                                    onValueChange = { concessionReason = it },
                                    label = { Text("سبب التخفيض (إجباري)") },
                                    modifier = Modifier.fillMaxWidth()
                                )
                            }
                            if (debt > 0L) {
                                Text(
                                    "سيُفتح دين (كريدي) على ${order.customerName} بقيمة ${AlgerianMoneyFormatter.formatDzd(debt)}.",
                                    style = MaterialTheme.typography.bodySmall,
                                    fontWeight = FontWeight.SemiBold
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
                onClick = {
                    onConfirm(
                        DeliverOrderRequest(
                            deliveryCashPaidDzd = cash,
                            deliveryConcessionDzd = concession,
                            concessionReason = concessionReason.trim().takeIf { concession > 0L },
                            debtCreatedDzd = debt
                        )
                    )
                }
            ) {
                Text(if (isSubmitting) "جارٍ الحفظ..." else "تأكيد التسليم")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("إلغاء") }
        }
    )
}

/**
 * Order Cancellation Modal supporting flexible deposit refund/forfeit,
 * all 3 fabric outcomes (RETURN_TO_STOCK | SPOILED_CUT_LOSS | CONVERTED_TO_READY_MADE),
 * and `tailoring_completed` toggle (without ever revealing tailor_share_dzd to Worker!).
 */
@Composable
fun OrderCancellationDialog(
    order: WorkerOrderDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (CancelOrderRequest) -> Unit
) {
    var reason by remember { mutableStateOf("") }
    var depositAction by remember { mutableStateOf(DepositCancelAction.FULL_REFUND) }
    var partialRefundStr by remember { mutableStateOf("0") }
    var tailoringCompleted by remember { mutableStateOf(order.status == OrderStatus.READY_FOR_PICKUP) }
    val fabricItems = remember(order) { order.items.filter { it.fabricId != null } }
    val fabricActions = remember(order) {
        mutableStateMapOf<String, CancellationFabricAction>().apply {
            fabricItems.forEach { put(it.id, CancellationFabricAction.RETURN_TO_STOCK) }
        }
    }

    val valid = reason.trim().length >= 3 &&
        (depositAction != DepositCancelAction.PARTIAL_REFUND ||
            (partialRefundStr.toLongOrNull() ?: -1L) in 0L..order.depositPaidDzd)

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("إلغاء الطلب #${order.orderNumber}", fontWeight = FontWeight.Bold) },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                OutlinedTextField(
                    value = reason,
                    onValueChange = { reason = it },
                    label = { Text("سبب الإلغاء (إجباري)") },
                    modifier = Modifier.fillMaxWidth()
                )

                if (order.depositPaidDzd > 0L) {
                    Text(
                        "مصير العربون (${AlgerianMoneyFormatter.formatDzd(order.depositPaidDzd)}):",
                        fontWeight = FontWeight.Bold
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
                            label = "المبلغ المُرجَع للزبون"
                        )
                    }
                }

                Row(verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(
                        checked = tailoringCompleted,
                        onCheckedChange = { tailoringCompleted = it }
                    )
                    Text("هل أُنجزت الخياطة فعلياً قبل الإلغاء؟")
                }

                if (fabricItems.isNotEmpty()) {
                    Text("مصير القماش لكل عباية:", fontWeight = FontWeight.Bold)
                    fabricItems.forEach { item ->
                        val selected = fabricActions[item.id] ?: CancellationFabricAction.RETURN_TO_STOCK
                        Text("${item.description} (${item.fabricName ?: ""})", style = MaterialTheme.typography.bodySmall)
                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            FilterChip(
                                selected = selected == CancellationFabricAction.RETURN_TO_STOCK,
                                onClick = { fabricActions[item.id] = CancellationFabricAction.RETURN_TO_STOCK },
                                label = { Text("للمخزون") }
                            )
                            FilterChip(
                                selected = selected == CancellationFabricAction.SPOILED_CUT_LOSS,
                                onClick = { fabricActions[item.id] = CancellationFabricAction.SPOILED_CUT_LOSS },
                                label = { Text("تالف/مقصوص") }
                            )
                            FilterChip(
                                selected = selected == CancellationFabricAction.CONVERTED_TO_READY_MADE,
                                onClick = { fabricActions[item.id] = CancellationFabricAction.CONVERTED_TO_READY_MADE },
                                label = { Text("تحويل لجاهز") }
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(
                colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.DangerRed),
                enabled = valid && !isSubmitting,
                onClick = {
                    onConfirm(
                        CancelOrderRequest(
                            reason = reason.trim(),
                            depositAction = depositAction,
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
                Text(if (isSubmitting) "جارٍ الإلغاء..." else "تأكيد الإلغاء")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("تراجع") }
        }
    )
}
