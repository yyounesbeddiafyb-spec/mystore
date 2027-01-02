package dz.mystore.feature.admin

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.AlgerianMoneyFormatter
import dz.mystore.core.model.AtelierWorkCategory
import dz.mystore.core.model.ReadyMadeBatchStatus
import dz.mystore.core.model.TailorCompType
import dz.mystore.core.ui.components.AdminGlassCard
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.theme.MyStoreColors

private fun formatAtelierStatusAr(statusLabel: String): String = when (statusLabel.uppercase()) {
    "READY" -> "جاهز للتسليم"
    "READY_FOR_PICKUP" -> "جاهز للتسليم"
    "DELIVERED" -> "مُسلّم"
    "PARTIALLY_DELIVERED" -> "مُسلّم جزئياً"
    "IN_ALTERATION" -> "قيد التعديل"
    "CANCELLED" -> "ملغى"
    "IN_PROGRESS" -> "قيد التنفيذ"
    "IN_STOCK" -> "متوفر بالمخزون"
    "SOLD" -> "مُباع"
    "DAMAGED" -> "تالف"
    else -> statusLabel
}

private fun formatWorkCategoryAr(cat: String): String = when (cat.uppercase()) {
    "TAILORING" -> AtelierWorkCategory.TAILORING.labelAr
    "BRICOLE" -> AtelierWorkCategory.BRICOLE.labelAr
    "READY_MADE" -> AtelierWorkCategory.READY_MADE.labelAr
    else -> cat
}

private fun workCategoryColor(cat: String): Color = when (cat.uppercase()) {
    "TAILORING" -> MyStoreColors.CyanAccent
    "BRICOLE" -> MyStoreColors.GoldAccent
    "READY_MADE" -> MyStoreColors.EmeraldGlow
    else -> Color.White
}

/**
 * Organized Atelier & Multi-Tailor Management Screen (In-Memory Only):
 * 1) توزيع — Isolated into 3 distinct categories: تفصيل | بريكول | جاهز (grouped by batch with 1-tap bulk allocation).
 * 2) دفعات الجاهز — 2-stage Ready-Made Production Batches (1210 -> 1232 -> 1220).
 * 3) الخياطون — Piece-rate & monthly tailors with category-tagged statements, advances, salaries, and payouts.
 * 4) كاس لاتولي — Dedicated Atelier P&L including breakdown by activity + open batches WIP.
 */
@Composable
fun AdminAtelierTab(
    state: AdminUiState,
    onCreateTailor: (CreateTailorAdminRequest) -> Unit,
    onAllocateWork: (AllocateTailorWorkRequest) -> Unit,
    onBulkAllocateWork: (BulkAllocateTailorWorkRequest) -> Unit,
    onOpenBatch: (OpenReadyMadeBatchRequest) -> Unit,
    onAddFabricToBatch: (String, AddBatchFabricRequest) -> Unit,
    onReceiveFromBatch: (String, ReceiveReadyMadeBatchRequest) -> Unit,
    onCloseBatch: (String, CloseReadyMadeBatchRequest) -> Unit,
    onProduceSingleReadyMade: (ProduceReadyMadeRequest) -> Unit,
    onOpenStatement: (String) -> Unit,
    onDismissStatement: () -> Unit,
    onGiveAdvance: (String, Long, String?) -> Unit,
    onAccrueSalary: (String, String, Long?, String?) -> Unit,
    onSettleTailor: (String, Long, String?) -> Unit
) {
    var subTab by remember { mutableIntStateOf(0) }
    var selectedCategory by remember { mutableStateOf("TAILORING") }
    var showCreateTailor by remember { mutableStateOf(false) }
    var allocateTarget by remember { mutableStateOf<UnallocatedTailorWorkDto?>(null) }
    var bulkAllocateTargets by remember { mutableStateOf<List<UnallocatedTailorWorkDto>?>(null) }
    val selectedBulkKeys = remember { mutableStateListOf<String>() }

    val namedTailors = remember(state.adminTailors) {
        state.adminTailors.filter { !it.isDefaultPool && it.isActive }
    }
    val openBatchesCount = remember(state.readyMadeBatches) {
        state.readyMadeBatches.count { it.status == ReadyMadeBatchStatus.OPEN }
    }

    val tailoringItems = remember(state.unallocatedWork) {
        state.unallocatedWork.filter { it.workCategory.uppercase() == "TAILORING" }
    }
    val bricoleItems = remember(state.unallocatedWork) {
        state.unallocatedWork.filter { it.workCategory.uppercase() == "BRICOLE" }
    }
    val readyMadeItems = remember(state.unallocatedWork) {
        state.unallocatedWork.filter { it.workCategory.uppercase() == "READY_MADE" }
    }

    val activeCategoryItems = when (selectedCategory) {
        "BRICOLE" -> bricoleItems
        "READY_MADE" -> readyMadeItems
        else -> tailoringItems
    }
    val activeCategoryTotalDzd = remember(activeCategoryItems) {
        activeCategoryItems.sumOf { it.poolAmountDzd }
    }

    // Drop stale selections after refresh
    LaunchedEffect(state.unallocatedWork, selectedCategory) {
        val validKeys = activeCategoryItems.map { "${it.sourceType}_${it.sourceId}" }.toSet()
        selectedBulkKeys.removeAll { it !in validKeys }
    }

    Column(
        modifier = Modifier.fillMaxSize().padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        // 4 horizontally scrollable sub-tab chips
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            FilterChip(
                selected = subTab == 0,
                onClick = { subTab = 0 },
                label = { Text("توزيع (${state.unallocatedWork.size})") }
            )
            FilterChip(
                selected = subTab == 1,
                onClick = { subTab = 1 },
                label = { Text("دفعات الجاهز ($openBatchesCount)") }
            )
            FilterChip(
                selected = subTab == 2,
                onClick = { subTab = 2 },
                label = { Text("الخياطون (${namedTailors.size})") }
            )
            FilterChip(
                selected = subTab == 3,
                onClick = { subTab = 3 },
                label = { Text("كاس لاتولي") }
            )
        }

        when (subTab) {
            0 -> {
                // 3 isolated category chips
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    FilterChip(
                        selected = selectedCategory == "TAILORING",
                        onClick = { selectedCategory = "TAILORING"; selectedBulkKeys.clear() },
                        label = { Text("تفصيل (${tailoringItems.size})") },
                        modifier = Modifier.weight(1f)
                    )
                    FilterChip(
                        selected = selectedCategory == "BRICOLE",
                        onClick = { selectedCategory = "BRICOLE"; selectedBulkKeys.clear() },
                        label = { Text("بريكول (${bricoleItems.size})") },
                        modifier = Modifier.weight(1f)
                    )
                    FilterChip(
                        selected = selectedCategory == "READY_MADE",
                        onClick = { selectedCategory = "READY_MADE"; selectedBulkKeys.clear() },
                        label = { Text("جاهز (${readyMadeItems.size})") },
                        modifier = Modifier.weight(1f)
                    )
                }

                // Category summary header
                AdminGlassCard(
                    modifier = Modifier.fillMaxWidth(),
                    accentColor = workCategoryColor(selectedCategory)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column {
                            Text(
                                formatWorkCategoryAr(selectedCategory),
                                color = workCategoryColor(selectedCategory),
                                fontWeight = FontWeight.ExtraBold
                            )
                            Text(
                                "${activeCategoryItems.size} قطعة بانتظار التوزيع",
                                color = Color.White.copy(alpha = 0.78f),
                                style = MaterialTheme.typography.bodySmall
                            )
                        }
                        Text(
                            AlgerianMoneyFormatter.formatDzd(activeCategoryTotalDzd),
                            color = MyStoreColors.GoldAccent,
                            fontWeight = FontWeight.Black,
                            style = MaterialTheme.typography.titleMedium
                        )
                    }
                }

                if (selectedBulkKeys.isNotEmpty()) {
                    val chosenItems = activeCategoryItems.filter {
                        "${it.sourceType}_${it.sourceId}" in selectedBulkKeys
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Button(
                            onClick = { bulkAllocateTargets = chosenItems },
                            colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald),
                            modifier = Modifier.weight(1f)
                        ) {
                            Text("توزيع جماعي للمحدد (${chosenItems.size})", fontWeight = FontWeight.Bold)
                        }
                        OutlinedButton(onClick = { selectedBulkKeys.clear() }) {
                            Text("إلغاء", color = Color.White)
                        }
                    }
                }

                if (activeCategoryItems.isEmpty()) {
                    AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
                        Text(
                            "لا توجد أعمال غير موزّعة في قسم «${formatWorkCategoryAr(selectedCategory)}» حالياً.",
                            color = Color.White,
                            fontWeight = FontWeight.Medium
                        )
                    }
                } else if (selectedCategory == "READY_MADE") {
                    val grouped = remember(readyMadeItems) {
                        readyMadeItems.groupBy { it.batchId ?: "SINGLE" }
                    }
                    LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        grouped.forEach { (groupKey, groupItems) ->
                            val first = groupItems.first()
                            val headerTitle = if (groupKey == "SINGLE") {
                                "قطع جاهزة فردية (${groupItems.size})"
                            } else {
                                "دفعة #${first.batchNumber ?: 0} — ${first.batchTitle.orEmpty()} (${groupItems.size} قطعة)"
                            }
                            val groupTotal = groupItems.sumOf { it.poolAmountDzd }
                            item(key = "hdr_$groupKey") {
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(headerTitle, color = MyStoreColors.EmeraldGlow, fontWeight = FontWeight.ExtraBold)
                                        Text(
                                            "مجموع حق الخياطة: ${AlgerianMoneyFormatter.formatDzd(groupTotal)}",
                                            color = Color.White.copy(alpha = 0.72f),
                                            style = MaterialTheme.typography.labelSmall
                                        )
                                    }
                                    if (groupItems.size > 1) {
                                        FilledTonalButton(
                                            onClick = { bulkAllocateTargets = groupItems },
                                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                        ) {
                                            Text("توزيع جماعي للدفعة", style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.Bold)
                                        }
                                    }
                                }
                            }
                            items(groupItems, key = { "${it.sourceType}_${it.sourceId}" }) { item ->
                                val key = "${item.sourceType}_${item.sourceId}"
                                val checked = key in selectedBulkKeys
                                UnallocatedWorkCard(
                                    item = item,
                                    checked = checked,
                                    onToggleCheck = {
                                        if (checked) selectedBulkKeys.remove(key) else selectedBulkKeys.add(key)
                                    },
                                    onClick = { allocateTarget = item }
                                )
                            }
                        }
                    }
                } else {
                    LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        items(activeCategoryItems, key = { "${it.sourceType}_${it.sourceId}" }) { item ->
                            val key = "${item.sourceType}_${item.sourceId}"
                            val checked = key in selectedBulkKeys
                            UnallocatedWorkCard(
                                item = item,
                                checked = checked,
                                onToggleCheck = {
                                    if (checked) selectedBulkKeys.remove(key) else selectedBulkKeys.add(key)
                                },
                                onClick = { allocateTarget = item }
                            )
                        }
                    }
                }
            }

            1 -> {
                AdminReadyMadeBatchesSection(
                    batches = state.readyMadeBatches,
                    fabrics = state.fabrics,
                    isSubmitting = state.isSubmitting,
                    onOpenBatch = onOpenBatch,
                    onAddFabric = onAddFabricToBatch,
                    onReceive = onReceiveFromBatch,
                    onCloseBatch = onCloseBatch,
                    onProduceSingle = onProduceSingleReadyMade
                )
            }

            2 -> {
                Button(onClick = { showCreateTailor = true }, modifier = Modifier.fillMaxWidth()) {
                    Text("+ إضافة خياط / خياطة")
                }
                LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    items(namedTailors, key = { it.tailorId }) { t ->
                        val balanceText = when {
                            t.netBalanceDzd > 0 -> "له ${AlgerianMoneyFormatter.formatDzd(t.netBalanceDzd)}"
                            t.netBalanceDzd < 0 -> "متسلف ${AlgerianMoneyFormatter.formatDzd(-t.netBalanceDzd)}"
                            else -> "خالص (0 دج)"
                        }
                        val balanceColor = when {
                            t.netBalanceDzd > 0 -> MyStoreColors.EmeraldGlow
                            t.netBalanceDzd < 0 -> MyStoreColors.GoldAccent
                            else -> Color.White.copy(alpha = 0.75f)
                        }

                        AdminGlassCard(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onOpenStatement(t.tailorId) }
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(t.fullName, color = Color.White, fontWeight = FontWeight.Bold)
                                    val sub = if (t.compensationType == TailorCompType.MONTHLY_SALARY) {
                                        "شهري (${AlgerianMoneyFormatter.formatDzd(t.monthlySalaryDzd ?: 0L)}) • ${t.piecesWorkedCount} قطعة"
                                    } else {
                                        "بالقطعة • ${t.piecesWorkedCount} قطعة"
                                    }
                                    Text(sub, color = Color.White.copy(alpha = 0.75f), style = MaterialTheme.typography.bodySmall)
                                }
                                Column(horizontalAlignment = Alignment.End) {
                                    Text(balanceText, color = balanceColor, fontWeight = FontWeight.ExtraBold)
                                    Text("الكشف والمحاسبة ◄", color = MyStoreColors.CyanAccent, style = MaterialTheme.typography.labelSmall)
                                }
                            }
                        }
                    }
                }
            }

            3 -> {
                val sum = state.atelierSummary
                if (sum == null) {
                    AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
                        Text("جارٍ تحميل ملخص ورشة الخياطة...", color = Color.White)
                    }
                } else {
                    Column(
                        modifier = Modifier.verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        val profitColor = if (sum.atelierNetProfitDzd >= 0) MyStoreColors.EmeraldGlow else MyStoreColors.RoseGlow
                        AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = profitColor) {
                            Text("صافي فائدة ورشة الخياطة (كاس لاتولي)", color = Color.White.copy(alpha = 0.8f))
                            Text(
                                AlgerianMoneyFormatter.formatDzd(sum.atelierNetProfitDzd),
                                style = MaterialTheme.typography.headlineMedium,
                                fontWeight = FontWeight.Black,
                                color = profitColor
                            )
                            Text(
                                "فائض الورشة (${AlgerianMoneyFormatter.formatDzd(sum.totalAtelierRetainedDzd)}) − رواتب الشهريين (${AlgerianMoneyFormatter.formatDzd(sum.totalMonthlySalariesDzd)})",
                                color = Color.White.copy(alpha = 0.72f),
                                style = MaterialTheme.typography.bodySmall
                            )
                        }

                        // Breakdown by activity card
                        AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = MyStoreColors.CyanAccent) {
                            Text(
                                "فائض الورشة حسب النشاط",
                                color = Color.White,
                                fontWeight = FontWeight.ExtraBold,
                                modifier = Modifier.padding(bottom = 6.dp)
                            )
                            AtelierActivityRow(
                                label = "تفصيل العبايات (${sum.tailoringAllocatedCount})",
                                poolDzd = sum.tailoringAllocatedPoolDzd,
                                retainedDzd = sum.tailoringAtelierRetainedDzd,
                                accent = MyStoreColors.CyanAccent
                            )
                            HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp), color = Color.White.copy(alpha = 0.12f))
                            AtelierActivityRow(
                                label = "البريكول والتعديلات (${sum.bricoleAllocatedCount})",
                                poolDzd = sum.bricoleAllocatedPoolDzd,
                                retainedDzd = sum.bricoleAtelierRetainedDzd,
                                accent = MyStoreColors.GoldAccent
                            )
                            HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp), color = Color.White.copy(alpha = 0.12f))
                            AtelierActivityRow(
                                label = "إنتاج الجاهز (${sum.readyMadeAllocatedCount})",
                                poolDzd = sum.readyMadeAllocatedPoolDzd,
                                retainedDzd = sum.readyMadeAtelierRetainedDzd,
                                accent = MyStoreColors.EmeraldGlow
                            )
                        }

                        AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
                            AtelierMetricRow("إجمالي الخياطة الموزّعة", sum.totalAllocatedPoolDzd, Color.White)
                            AtelierMetricRow("حصة خياطي القطعة", sum.totalPieceRateAllocatedDzd, MyStoreColors.CyanAccent)
                            AtelierMetricRow("فائض كاس لاتولي المتجمع", sum.totalAtelierRetainedDzd, MyStoreColors.EmeraldGlow)
                            HorizontalDivider(modifier = Modifier.padding(vertical = 6.dp), color = Color.White.copy(alpha = 0.15f))
                            AtelierMetricRow("رواتب الخياطين الشهريين", sum.totalMonthlySalariesDzd, MyStoreColors.RoseGlow)
                            AtelierMetricRow("أعمال بانتظار التوزيع (${sum.unallocatedItemsCount})", sum.unallocatedPoolDzd, MyStoreColors.GoldAccent)
                            AtelierMetricRow("دفعات جاهز مفتوحة (${sum.openReadyMadeBatchesCount})", sum.wipReadyMadeFabricDzd, MyStoreColors.GoldAccent)
                            AtelierMetricRow("مستحقات الخياطين الحالية", sum.namedTailorsPayableDzd, MyStoreColors.CyanAccent)
                            AtelierMetricRow("سلف مفتوحة عند الخياطين", sum.totalTailorAdvancesDzd, MyStoreColors.GoldAccent)
                        }
                    }
                }
            }
        }
    }

    // Dialog 1: Create Tailor
    if (showCreateTailor) {
        var fullName by remember { mutableStateOf("") }
        var phone by remember { mutableStateOf("") }
        var compType by remember { mutableStateOf(TailorCompType.PIECE_RATE) }
        var salaryStr by remember { mutableStateOf("") }

        AlertDialog(
            onDismissRequest = { showCreateTailor = false },
            title = { Text("إضافة خياط / خياطة") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = fullName, onValueChange = { fullName = it }, label = { Text("الاسم الكامل *") })
                    OutlinedTextField(value = phone, onValueChange = { phone = it }, label = { Text("الهاتف (اختياري)") })
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(
                            selected = compType == TailorCompType.PIECE_RATE,
                            onClick = { compType = TailorCompType.PIECE_RATE },
                            label = { Text("بالقطعة") }
                        )
                        FilterChip(
                            selected = compType == TailorCompType.MONTHLY_SALARY,
                            onClick = { compType = TailorCompType.MONTHLY_SALARY },
                            label = { Text("شهري") }
                        )
                    }
                    if (compType == TailorCompType.MONTHLY_SALARY) {
                        DzdAmountField(value = salaryStr, onValueChange = { salaryStr = it }, label = "الراتب الشهري (دج) *")
                    }
                }
            },
            confirmButton = {
                val validSalary = compType == TailorCompType.PIECE_RATE || (salaryStr.toLongOrNull() ?: 0L) > 0L
                Button(
                    enabled = !state.isSubmitting && fullName.trim().length >= 2 && validSalary,
                    onClick = {
                        onCreateTailor(
                            CreateTailorAdminRequest(
                                fullName = fullName.trim(),
                                phone = phone.trim().ifBlank { null },
                                compensationType = compType,
                                monthlySalaryDzd = if (compType == TailorCompType.MONTHLY_SALARY) salaryStr.toLong() else null
                            )
                        )
                        showCreateTailor = false
                    }
                ) { Text("حفظ") }
            },
            dismissButton = { TextButton(onClick = { showCreateTailor = false }) { Text("إلغاء") } }
        )
    }

    // Dialog 2: Single Allocate Work Item
    allocateTarget?.let { work ->
        AllocateWorkDialog(
            work = work,
            tailors = namedTailors,
            isSubmitting = state.isSubmitting,
            onDismiss = { allocateTarget = null },
            onConfirm = { req ->
                onAllocateWork(req)
                allocateTarget = null
            }
        )
    }

    // Dialog 3: Bulk Allocate Work Items
    bulkAllocateTargets?.let { itemsList ->
        if (itemsList.isNotEmpty()) {
            BulkAllocateWorkDialog(
                items = itemsList,
                tailors = namedTailors,
                isSubmitting = state.isSubmitting,
                onDismiss = { bulkAllocateTargets = null },
                onConfirm = { req ->
                    onBulkAllocateWork(req)
                    bulkAllocateTargets = null
                    selectedBulkKeys.clear()
                }
            )
        }
    }

    // Dialog 4: Single Tailor Statement & Settlement
    state.selectedTailorStatement?.let { stmt ->
        TailorStatementDialog(
            statement = stmt,
            isSubmitting = state.isSubmitting,
            onDismiss = onDismissStatement,
            onGiveAdvance = { amt, note -> onGiveAdvance(stmt.tailor.tailorId, amt, note) },
            onAccrueSalary = { month, override, note -> onAccrueSalary(stmt.tailor.tailorId, month, override, note) },
            onSettle = { amt, note -> onSettleTailor(stmt.tailor.tailorId, amt, note) }
        )
    }
}

@Composable
private fun UnallocatedWorkCard(
    item: UnallocatedTailorWorkDto,
    checked: Boolean,
    onToggleCheck: () -> Unit,
    onClick: () -> Unit
) {
    AdminGlassCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Checkbox(
                checked = checked,
                onCheckedChange = { onToggleCheck() }
            )
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                val prefix = item.orderNumber?.let { "طلب #$it — " } ?: "جاهز — "
                Text("$prefix${item.title}", color = Color.White, fontWeight = FontWeight.Bold)
                val meta = buildList {
                    item.modelStyle?.takeIf { it.isNotBlank() }?.let { add("موديل: $it") }
                    item.sizeLabel?.takeIf { it.isNotBlank() }?.let { add("مقاس: $it") }
                    item.customerName?.takeIf { it.isNotBlank() }?.let { add(it) }
                    add(formatAtelierStatusAr(item.statusLabel))
                }
                Text(
                    meta.joinToString(" • "),
                    color = Color.White.copy(alpha = 0.72f),
                    style = MaterialTheme.typography.bodySmall
                )
            }
            Column(horizontalAlignment = Alignment.End) {
                Text(
                    AlgerianMoneyFormatter.formatDzd(item.poolAmountDzd),
                    color = MyStoreColors.GoldAccent,
                    fontWeight = FontWeight.ExtraBold
                )
                Text(
                    "اضغط للتوزيع",
                    color = MyStoreColors.CyanAccent,
                    style = MaterialTheme.typography.labelSmall
                )
            }
        }
    }
}

@Composable
private fun AtelierActivityRow(label: String, poolDzd: Long, retainedDzd: Long, accent: Color) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(label, color = Color.White, fontWeight = FontWeight.Bold)
            Text(
                "إجمالي الموزّع: ${AlgerianMoneyFormatter.formatDzd(poolDzd)}",
                color = Color.White.copy(alpha = 0.68f),
                style = MaterialTheme.typography.labelSmall
            )
        }
        Text(
            "فائض: ${AlgerianMoneyFormatter.formatDzd(retainedDzd)}",
            color = accent,
            fontWeight = FontWeight.ExtraBold
        )
    }
}

@Composable
private fun AtelierMetricRow(label: String, amountDzd: Long, color: Color) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(label, color = Color.White.copy(alpha = 0.85f))
        Text(AlgerianMoneyFormatter.formatDzd(amountDzd), color = color, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun AllocateWorkDialog(
    work: UnallocatedTailorWorkDto,
    tailors: List<AdminTailorSummaryDto>,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (AllocateTailorWorkRequest) -> Unit
) {
    val selectedIds = remember { mutableStateListOf<String>() }
    val amountInputs = remember { mutableStateMapOf<String, String>() }
    var notes by remember { mutableStateOf("") }

    val pieceTotal = selectedIds.sumOf { tid ->
        val t = tailors.find { it.tailorId == tid }
        if (t?.compensationType == TailorCompType.PIECE_RATE) {
            amountInputs[tid]?.toLongOrNull() ?: 0L
        } else 0L
    }
    val atelierRetained = work.poolAmountDzd - pieceTotal
    val allSelectedValid = selectedIds.isNotEmpty() && selectedIds.all { tid ->
        val t = tailors.find { it.tailorId == tid }
        t != null && (t.compensationType == TailorCompType.MONTHLY_SALARY || (amountInputs[tid]?.toLongOrNull() ?: 0L) > 0L)
    } && pieceTotal <= work.poolAmountDzd

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Column {
                Text("توزيع: ${work.title}", fontWeight = FontWeight.Bold)
                Text(
                    "${formatWorkCategoryAr(work.workCategory)} • حق الخياطة: ${AlgerianMoneyFormatter.formatDzd(work.poolAmountDzd)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.primary
                )
            }
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                if (tailors.isEmpty()) {
                    Text("أضف خياطاً واحداً على الأقل من تبويب «الخياطون» أولاً.")
                } else {
                    Text("اختر من خدم القطعة (واحد أو أكثر):", fontWeight = FontWeight.SemiBold)
                    TailorSplitSelector(
                        tailors = tailors,
                        poolPerItemDzd = work.poolAmountDzd,
                        selectedIds = selectedIds,
                        amountInputs = amountInputs,
                        amountLabelPrefix = "حصة"
                    )

                    Surface(
                        color = if (atelierRetained >= 0) MyStoreColors.SuccessEmerald.copy(alpha = 0.14f)
                        else MyStoreColors.DangerRed.copy(alpha = 0.18f),
                        shape = MaterialTheme.shapes.medium,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text("للخياطين بالقطعة: ${AlgerianMoneyFormatter.formatDzd(pieceTotal)}", fontWeight = FontWeight.SemiBold)
                            Text(
                                if (atelierRetained >= 0) "الباقي لكاس لاتولي: ${AlgerianMoneyFormatter.formatDzd(atelierRetained)}"
                                else "خطأ: المجموع يتجاوز حق الخياطة!",
                                fontWeight = FontWeight.ExtraBold,
                                color = if (atelierRetained >= 0) MyStoreColors.SuccessEmerald else MyStoreColors.DangerRed
                            )
                        }
                    }

                    OutlinedTextField(
                        value = notes,
                        onValueChange = { notes = it },
                        label = { Text("ملاحظة (اختياري)") },
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            }
        },
        confirmButton = {
            Button(
                enabled = !isSubmitting && allSelectedValid,
                onClick = {
                    val lines = selectedIds.mapNotNull { tid ->
                        val t = tailors.find { it.tailorId == tid } ?: return@mapNotNull null
                        if (t.compensationType == TailorCompType.PIECE_RATE) {
                            AllocateWorkLineInput(
                                tailorId = tid,
                                payableAmountDzd = amountInputs[tid]?.toLongOrNull() ?: 0L
                            )
                        } else {
                            AllocateWorkLineInput(
                                tailorId = tid,
                                payableAmountDzd = 0L,
                                productivityValueDzd = work.poolAmountDzd / selectedIds.size.coerceAtLeast(1)
                            )
                        }
                    }
                    onConfirm(
                        AllocateTailorWorkRequest(
                            sourceType = work.sourceType,
                            sourceId = work.sourceId,
                            lines = lines,
                            notes = notes.trim().ifBlank { null }
                        )
                    )
                }
            ) { Text("حفظ التوزيع") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء") } }
    )
}

@Composable
private fun BulkAllocateWorkDialog(
    items: List<UnallocatedTailorWorkDto>,
    tailors: List<AdminTailorSummaryDto>,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (BulkAllocateTailorWorkRequest) -> Unit
) {
    val selectedIds = remember { mutableStateListOf<String>() }
    val amountInputs = remember { mutableStateMapOf<String, String>() }
    var notes by remember { mutableStateOf("") }

    val minPool = remember(items) { items.minOf { it.poolAmountDzd } }
    val totalPool = remember(items) { items.sumOf { it.poolAmountDzd } }

    val pieceTotalPerItem = selectedIds.sumOf { tid ->
        val t = tailors.find { it.tailorId == tid }
        if (t?.compensationType == TailorCompType.PIECE_RATE) {
            amountInputs[tid]?.toLongOrNull() ?: 0L
        } else 0L
    }
    val pieceTotalAll = pieceTotalPerItem * items.size.toLong()
    val atelierRetainedAll = totalPool - pieceTotalAll
    val allSelectedValid = selectedIds.isNotEmpty() && selectedIds.all { tid ->
        val t = tailors.find { it.tailorId == tid }
        t != null && (t.compensationType == TailorCompType.MONTHLY_SALARY || (amountInputs[tid]?.toLongOrNull() ?: 0L) > 0L)
    } && pieceTotalPerItem <= minPool

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Column {
                Text("توزيع جماعي (${items.size} قطعة)", fontWeight = FontWeight.ExtraBold)
                Text(
                    "الحد الأدنى للقطعة: ${AlgerianMoneyFormatter.formatDzd(minPool)} • المجموع: ${AlgerianMoneyFormatter.formatDzd(totalPool)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.primary
                )
            }
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                if (tailors.isEmpty()) {
                    Text("أضف خياطاً واحداً على الأقل من تبويب «الخياطون» أولاً.")
                } else {
                    Text("تُطبَّق نفس الحصة للقطعة الواحدة على جميع القطع المختارة دفعة واحدة:", style = MaterialTheme.typography.bodySmall)
                    TailorSplitSelector(
                        tailors = tailors,
                        poolPerItemDzd = minPool,
                        selectedIds = selectedIds,
                        amountInputs = amountInputs,
                        amountLabelPrefix = "حصة القطعة لـ"
                    )

                    Surface(
                        color = if (pieceTotalPerItem <= minPool) MyStoreColors.SuccessEmerald.copy(alpha = 0.14f)
                        else MyStoreColors.DangerRed.copy(alpha = 0.18f),
                        shape = MaterialTheme.shapes.medium,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(
                                "إجمالي للخياطين (${items.size}×${AlgerianMoneyFormatter.formatDzd(pieceTotalPerItem)}): ${AlgerianMoneyFormatter.formatDzd(pieceTotalAll)}",
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                if (pieceTotalPerItem <= minPool)
                                    "إجمالي لكاس لاتولي: ${AlgerianMoneyFormatter.formatDzd(atelierRetainedAll)}"
                                else
                                    "خطأ: حصة القطعة تتجاوز أقل مبلغ (${AlgerianMoneyFormatter.formatDzd(minPool)})!",
                                fontWeight = FontWeight.ExtraBold,
                                color = if (pieceTotalPerItem <= minPool) MyStoreColors.SuccessEmerald else MyStoreColors.DangerRed
                            )
                        }
                    }

                    OutlinedTextField(
                        value = notes,
                        onValueChange = { notes = it },
                        label = { Text("ملاحظة (اختياري)") },
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            }
        },
        confirmButton = {
            Button(
                enabled = !isSubmitting && allSelectedValid,
                onClick = {
                    val lines = selectedIds.mapNotNull { tid ->
                        val t = tailors.find { it.tailorId == tid } ?: return@mapNotNull null
                        if (t.compensationType == TailorCompType.PIECE_RATE) {
                            AllocateWorkLineInput(
                                tailorId = tid,
                                payableAmountDzd = amountInputs[tid]?.toLongOrNull() ?: 0L
                            )
                        } else {
                            AllocateWorkLineInput(
                                tailorId = tid,
                                payableAmountDzd = 0L,
                                productivityValueDzd = minPool / selectedIds.size.coerceAtLeast(1)
                            )
                        }
                    }
                    onConfirm(
                        BulkAllocateTailorWorkRequest(
                            items = items.map { BulkAllocateTargetInput(it.sourceType, it.sourceId) },
                            lines = lines,
                            notes = notes.trim().ifBlank { null }
                        )
                    )
                }
            ) { Text("تأكيد التوزيع الجماعي") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء") } }
    )
}

@Composable
private fun TailorSplitSelector(
    tailors: List<AdminTailorSummaryDto>,
    poolPerItemDzd: Long,
    selectedIds: MutableList<String>,
    amountInputs: MutableMap<String, String>,
    amountLabelPrefix: String
) {
    tailors.forEach { t ->
        val isSelected = selectedIds.contains(t.tailorId)
        ElevatedCard(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth().clickable {
                        if (isSelected) {
                            selectedIds.remove(t.tailorId)
                            amountInputs.remove(t.tailorId)
                        } else {
                            selectedIds.add(t.tailorId)
                            if (t.compensationType == TailorCompType.PIECE_RATE && amountInputs[t.tailorId].isNullOrBlank()) {
                                amountInputs[t.tailorId] = (poolPerItemDzd / 3L).coerceAtLeast(1L).toString()
                            }
                        }
                    },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = isSelected,
                            onCheckedChange = { checked ->
                                if (checked) {
                                    if (!selectedIds.contains(t.tailorId)) selectedIds.add(t.tailorId)
                                    if (t.compensationType == TailorCompType.PIECE_RATE && amountInputs[t.tailorId].isNullOrBlank()) {
                                        amountInputs[t.tailorId] = (poolPerItemDzd / 3L).coerceAtLeast(1L).toString()
                                    }
                                } else {
                                    selectedIds.remove(t.tailorId)
                                    amountInputs.remove(t.tailorId)
                                }
                            }
                        )
                        Column {
                            Text(t.fullName, fontWeight = FontWeight.Bold)
                            Text(t.compensationType.labelAr, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }

                if (isSelected && t.compensationType == TailorCompType.PIECE_RATE) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        AssistChip(
                            onClick = { amountInputs[t.tailorId] = (poolPerItemDzd / 3L).coerceAtLeast(1L).toString() },
                            label = { Text("⅓ الثلث") }
                        )
                        AssistChip(
                            onClick = { amountInputs[t.tailorId] = (poolPerItemDzd / 2L).coerceAtLeast(1L).toString() },
                            label = { Text("½ النصف") }
                        )
                        AssistChip(
                            onClick = { amountInputs[t.tailorId] = poolPerItemDzd.toString() },
                            label = { Text("كامل") }
                        )
                    }
                    DzdAmountField(
                        value = amountInputs[t.tailorId].orEmpty(),
                        onValueChange = { amountInputs[t.tailorId] = it },
                        label = "$amountLabelPrefix ${t.fullName} (دج)"
                    )
                } else if (isSelected && t.compensationType == TailorCompType.MONTHLY_SALARY) {
                    Text(
                        "خياط شهري — يُسجل كإنجاز في ملفه (0 دج زيادة على رصيده والباقي لكاس لاتولي)",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.secondary
                    )
                }
            }
        }
    }
}

@Composable
private fun TailorStatementDialog(
    statement: TailorStatementDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onGiveAdvance: (Long, String?) -> Unit,
    onAccrueSalary: (String, Long?, String?) -> Unit,
    onSettle: (Long, String?) -> Unit
) {
    val t = statement.tailor
    var activeAction by remember { mutableStateOf<String?>(null) } // "advance", "settle", "salary"
    var amountStr by remember { mutableStateOf("") }
    var noteStr by remember { mutableStateOf("") }
    var monthStr by remember { mutableStateOf("2027-01") }

    val tailoringCount = remember(statement.workLines) {
        statement.workLines.count { it.workCategory.uppercase() == "TAILORING" }
    }
    val bricoleCount = remember(statement.workLines) {
        statement.workLines.count { it.workCategory.uppercase() == "BRICOLE" }
    }
    val readyMadeCount = remember(statement.workLines) {
        statement.workLines.count { it.workCategory.uppercase() == "READY_MADE" }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Column {
                Text(t.fullName, fontWeight = FontWeight.ExtraBold)
                val balLabel = when {
                    t.netBalanceDzd > 0 -> "المتبقي له: ${AlgerianMoneyFormatter.formatDzd(t.netBalanceDzd)}"
                    t.netBalanceDzd < 0 -> "متسلف: ${AlgerianMoneyFormatter.formatDzd(-t.netBalanceDzd)}"
                    else -> "الحساب خالص (0 دج)"
                }
                Text(balLabel, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.primary)
            }
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    OutlinedButton(
                        onClick = { activeAction = "advance"; amountStr = ""; noteStr = "" },
                        modifier = Modifier.weight(1f)
                    ) { Text("سلفة") }
                    Button(
                        enabled = t.currentPayableDzd > 0,
                        onClick = {
                            activeAction = "settle"
                            amountStr = t.currentPayableDzd.toString()
                            noteStr = "محاسبة وخلاص"
                        },
                        modifier = Modifier.weight(1f)
                    ) { Text("خلاص") }
                }
                if (t.compensationType == TailorCompType.MONTHLY_SALARY) {
                    FilledTonalButton(
                        onClick = {
                            activeAction = "salary"
                            amountStr = (t.monthlySalaryDzd ?: 0L).toString()
                            noteStr = ""
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) { Text("اعتماد راتب الشهر (يخصم السلفيات تلقائياً)") }
                }

                if (activeAction != null) {
                    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            when (activeAction) {
                                "advance" -> {
                                    Text("تسجيل سلفة من الصندوق", fontWeight = FontWeight.Bold)
                                    DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "مبلغ السلفة (دج)")
                                    OutlinedTextField(value = noteStr, onValueChange = { noteStr = it }, label = { Text("ملاحظة") })
                                    Button(
                                        enabled = !isSubmitting && (amountStr.toLongOrNull() ?: 0L) > 0L,
                                        onClick = {
                                            onGiveAdvance(amountStr.toLong(), noteStr.trim().ifBlank { null })
                                            activeAction = null
                                        },
                                        modifier = Modifier.fillMaxWidth()
                                    ) { Text("تأكيد السلفة") }
                                }
                                "settle" -> {
                                    Text("محاسبة / صرف الباقي من الصندوق", fontWeight = FontWeight.Bold)
                                    DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "المبلغ المصروف (دج)")
                                    OutlinedTextField(value = noteStr, onValueChange = { noteStr = it }, label = { Text("ملاحظة") })
                                    Button(
                                        enabled = !isSubmitting && (amountStr.toLongOrNull() ?: 0L) in 1L..t.currentPayableDzd,
                                        onClick = {
                                            onSettle(amountStr.toLong(), noteStr.trim().ifBlank { null })
                                            activeAction = null
                                        },
                                        modifier = Modifier.fillMaxWidth()
                                    ) { Text("تأكيد الخلاص") }
                                }
                                "salary" -> {
                                    Text("اعتماد راتب شهري", fontWeight = FontWeight.Bold)
                                    OutlinedTextField(value = monthStr, onValueChange = { monthStr = it }, label = { Text("الشهر (YYYY-MM)") })
                                    DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "الراتب الإجمالي (دج)")
                                    OutlinedTextField(value = noteStr, onValueChange = { noteStr = it }, label = { Text("ملاحظة") })
                                    Button(
                                        enabled = !isSubmitting && monthStr.trim().length == 7 && (amountStr.toLongOrNull() ?: 0L) > 0L,
                                        onClick = {
                                            onAccrueSalary(monthStr.trim(), amountStr.toLongOrNull(), noteStr.trim().ifBlank { null })
                                            activeAction = null
                                        },
                                        modifier = Modifier.fillMaxWidth()
                                    ) { Text("اعتماد الراتب") }
                                }
                            }
                        }
                    }
                }

                // Works Done History with category breakdown chips
                HorizontalDivider()
                Text("الأعمال المنجزة (${statement.workLines.size})", fontWeight = FontWeight.Bold)
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    AssistChip(onClick = {}, label = { Text("تفصيل: $tailoringCount") })
                    AssistChip(onClick = {}, label = { Text("بريكول: $bricoleCount") })
                    AssistChip(onClick = {}, label = { Text("جاهز: $readyMadeCount") })
                }
                if (statement.workLines.isEmpty()) {
                    Text("لا توجد أعمال موزّعة بعد.", style = MaterialTheme.typography.bodySmall)
                } else {
                    statement.workLines.take(20).forEach { w ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(w.title, style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.SemiBold)
                                Text(
                                    formatWorkCategoryAr(w.workCategory),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.secondary
                                )
                            }
                            Text(
                                if (w.payableAmountDzd > 0) "+${AlgerianMoneyFormatter.formatDzd(w.payableAmountDzd)}"
                                else "شهري",
                                fontWeight = FontWeight.SemiBold,
                                style = MaterialTheme.typography.bodySmall
                            )
                        }
                    }
                }

                HorizontalDivider()
                Text("السلفيات والدفعات (${statement.payoutsAndAdvances.size})", fontWeight = FontWeight.Bold)
                if (statement.payoutsAndAdvances.isEmpty()) {
                    Text("لا توجد سلفيات أو دفعات بعد.", style = MaterialTheme.typography.bodySmall)
                } else {
                    statement.payoutsAndAdvances.take(15).forEach { p ->
                        val kindAr = if (p.payoutKind == "ADVANCE") "سلفة" else "خلاص"
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text("$kindAr (${p.paidByName})", modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodySmall)
                            Text("-${AlgerianMoneyFormatter.formatDzd(p.amountDzd)}", fontWeight = FontWeight.Bold, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("إغلاق") } }
    )
}
