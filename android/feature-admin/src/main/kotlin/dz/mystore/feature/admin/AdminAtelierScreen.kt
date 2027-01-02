package dz.mystore.feature.admin

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.AlgerianMoneyFormatter
import dz.mystore.core.model.AtelierWorkCategory
import dz.mystore.core.model.ReadyMadeBatchStatus
import dz.mystore.core.model.TailorCompType
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.theme.MyStoreColors

private fun formatAtelierStatusAr(statusLabel: String): String = when (statusLabel.uppercase()) {
    "READY", "READY_FOR_PICKUP" -> "جاهز للتسليم"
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
    "TAILORING" -> MyStoreColors.AdminSky
    "BRICOLE" -> MyStoreColors.AdminGold
    "READY_MADE" -> MyStoreColors.AdminEmerald
    else -> MyStoreColors.AdminTextPrimary
}

private fun workCategoryIcon(cat: String): ImageVector = when (cat.uppercase()) {
    "TAILORING" -> Icons.Rounded.ContentCut
    "BRICOLE" -> Icons.Rounded.Build
    "READY_MADE" -> Icons.Rounded.Checkroom
    else -> Icons.Rounded.Work
}

/**
 * Redesigned Executive Atelier & Multi-Tailor Management Screen:
 * 1) توزيع — 3 color-coded isolated category cards (تفصيل Sky / بريكول Gold / جاهز Emerald),
 *    batch grouping with 1-tap bulk allocation, multi-select bar, and zero raw English strings.
 * 2) دفعات الجاهز — 2-stage Ready-Made Production Batches (1210 -> 1232 -> 1220).
 * 3) الخياطون — Piece-rate & monthly tailors with monogram avatars and category-tagged statements.
 * 4) كاس لاتولي — Executive Atelier P&L hero card + proportional breakdown by activity.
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

    LaunchedEffect(state.unallocatedWork, selectedCategory) {
        val validKeys = activeCategoryItems.map { "${it.sourceType}_${it.sourceId}" }.toSet()
        selectedBulkKeys.removeAll { it !in validKeys }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        AdminSegmentedBar(
            items = listOf(
                AdminSegmentedItem("توزيع", Icons.Rounded.AssignmentTurnedIn, badgeCount = state.unallocatedWork.size),
                AdminSegmentedItem("دفعات الجاهز", Icons.Rounded.PrecisionManufacturing, badgeCount = openBatchesCount),
                AdminSegmentedItem("الخياطون", Icons.Rounded.Groups, badgeCount = namedTailors.size),
                AdminSegmentedItem("كاس لاتولي", Icons.Rounded.Savings)
            ),
            selectedIndex = subTab,
            onSelect = { subTab = it },
            scrollable = true
        )

        when (subTab) {
            0 -> {
                // 3 sleek color-coded category cards (isolated queues)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    CategoryTabCard(
                        title = "تفصيل",
                        count = tailoringItems.size,
                        totalDzd = tailoringItems.sumOf { it.poolAmountDzd },
                        icon = Icons.Rounded.ContentCut,
                        accent = MyStoreColors.AdminSky,
                        selected = selectedCategory == "TAILORING",
                        onClick = { selectedCategory = "TAILORING"; selectedBulkKeys.clear() },
                        modifier = Modifier.weight(1f)
                    )
                    CategoryTabCard(
                        title = "بريكول",
                        count = bricoleItems.size,
                        totalDzd = bricoleItems.sumOf { it.poolAmountDzd },
                        icon = Icons.Rounded.Build,
                        accent = MyStoreColors.AdminGold,
                        selected = selectedCategory == "BRICOLE",
                        onClick = { selectedCategory = "BRICOLE"; selectedBulkKeys.clear() },
                        modifier = Modifier.weight(1f)
                    )
                    CategoryTabCard(
                        title = "جاهز",
                        count = readyMadeItems.size,
                        totalDzd = readyMadeItems.sumOf { it.poolAmountDzd },
                        icon = Icons.Rounded.Checkroom,
                        accent = MyStoreColors.AdminEmerald,
                        selected = selectedCategory == "READY_MADE",
                        onClick = { selectedCategory = "READY_MADE"; selectedBulkKeys.clear() },
                        modifier = Modifier.weight(1f)
                    )
                }

                if (selectedBulkKeys.isNotEmpty()) {
                    val chosenItems = activeCategoryItems.filter {
                        "${it.sourceType}_${it.sourceId}" in selectedBulkKeys
                    }
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = MyStoreColors.AdminEmeraldSoft,
                        border = BorderStroke(1.dp, MyStoreColors.AdminEmerald.copy(alpha = 0.45f)),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Row(
                            modifier = Modifier.padding(10.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            AdminPrimaryButton(
                                text = "توزيع جماعي (${chosenItems.size})",
                                icon = Icons.Rounded.DynamicFeed,
                                containerColor = MyStoreColors.AdminEmerald,
                                contentColor = Color(0xFF041D15),
                                onClick = { bulkAllocateTargets = chosenItems },
                                modifier = Modifier.weight(1f)
                            )
                            AdminSecondaryButton(
                                text = "إلغاء",
                                icon = Icons.Rounded.Close,
                                onClick = { selectedBulkKeys.clear() }
                            )
                        }
                    }
                }

                if (activeCategoryItems.isEmpty()) {
                    AdminEmptyState(
                        icon = workCategoryIcon(selectedCategory),
                        accent = workCategoryColor(selectedCategory),
                        title = "القسم منظّم وخالٍ من المعلقات",
                        subtitle = "لا توجد أعمال غير موزّعة في قسم «${formatWorkCategoryAr(selectedCategory)}» حالياً."
                    )
                } else if (selectedCategory == "READY_MADE") {
                    val grouped = remember(readyMadeItems) {
                        readyMadeItems.groupBy { it.batchId ?: "SINGLE" }
                    }
                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                        contentPadding = PaddingValues(bottom = 16.dp)
                    ) {
                        grouped.forEach { (groupKey, groupItems) ->
                            val first = groupItems.first()
                            val headerTitle = if (groupKey == "SINGLE") {
                                "قطع جاهزة فردية"
                            } else {
                                "دفعة #${first.batchNumber ?: 0} — ${first.batchTitle.orEmpty()}"
                            }
                            val groupTotal = groupItems.sumOf { it.poolAmountDzd }
                            item(key = "hdr_$groupKey") {
                                AdminSectionHeader(
                                    title = headerTitle,
                                    subtitle = "${groupItems.size} قطعة • ${AlgerianMoneyFormatter.formatDzd(groupTotal)}",
                                    icon = if (groupKey == "SINGLE") Icons.Rounded.Checkroom else Icons.Rounded.Inventory2,
                                    accent = MyStoreColors.AdminEmerald,
                                    modifier = Modifier.padding(top = 6.dp),
                                    trailing = if (groupItems.size > 1) {
                                        {
                                            AdminSecondaryButton(
                                                text = "توزيع الدفعة",
                                                icon = Icons.Rounded.DynamicFeed,
                                                accent = MyStoreColors.AdminEmerald,
                                                onClick = { bulkAllocateTargets = groupItems }
                                            )
                                        }
                                    } else null
                                )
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
                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                        contentPadding = PaddingValues(bottom = 16.dp)
                    ) {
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
                AdminPrimaryButton(
                    text = "إضافة خياط / خياطة",
                    icon = Icons.Rounded.PersonAdd,
                    onClick = { showCreateTailor = true },
                    modifier = Modifier.fillMaxWidth()
                )
                if (namedTailors.isEmpty()) {
                    AdminEmptyState(
                        icon = Icons.Rounded.Groups,
                        title = "لا يوجد خياطون مسجلون بعد",
                        subtitle = "أضف الخياطين بالقطعة أو بالراتب الشهري لتوزيع الأعمال وتتبع السلفيات والخلاص."
                    )
                } else {
                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                        contentPadding = PaddingValues(bottom = 16.dp)
                    ) {
                        items(namedTailors, key = { it.tailorId }) { t ->
                            val (balanceText, balanceColor, balIcon) = when {
                                t.netBalanceDzd > 0 -> Triple(
                                    "له ${AlgerianMoneyFormatter.formatDzd(t.netBalanceDzd)}",
                                    MyStoreColors.AdminEmerald,
                                    Icons.AutoMirrored.Rounded.TrendingUp
                                )
                                t.netBalanceDzd < 0 -> Triple(
                                    "متسلف ${AlgerianMoneyFormatter.formatDzd(-t.netBalanceDzd)}",
                                    MyStoreColors.AdminGold,
                                    Icons.Rounded.MoneyOff
                                )
                                else -> Triple(
                                    "خالص (0 دج)",
                                    MyStoreColors.AdminTextSecondary,
                                    Icons.Rounded.CheckCircle
                                )
                            }
                            val isMonthly = t.compensationType == TailorCompType.MONTHLY_SALARY
                            val roleColor = if (isMonthly) MyStoreColors.AdminViolet else MyStoreColors.AdminSky

                            AdminLuxuryCard(
                                accentColor = roleColor,
                                onClick = { onOpenStatement(t.tailorId) }
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    AdminAvatarBadge(name = t.fullName, accent = roleColor, size = 46.dp)
                                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                        Text(
                                            t.fullName,
                                            color = MyStoreColors.AdminTextPrimary,
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.ExtraBold
                                        )
                                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                                            AdminStatusPill(
                                                label = if (isMonthly) "شهري" else "بالقطعة",
                                                color = roleColor
                                            )
                                            Text(
                                                "${t.piecesWorkedCount} قطعة",
                                                color = MyStoreColors.AdminTextSecondary,
                                                style = MaterialTheme.typography.labelSmall
                                            )
                                        }
                                    }
                                    Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                        AdminStatusPill(label = balanceText, color = balanceColor, icon = balIcon)
                                        Text(
                                            "الكشف والمحاسبة",
                                            color = MyStoreColors.AdminTextMuted,
                                            style = MaterialTheme.typography.labelSmall
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            3 -> {
                val sum = state.atelierSummary
                if (sum == null) {
                    AdminEmptyState(
                        icon = Icons.Rounded.Savings,
                        title = "جارٍ تحميل ملخص الورشة",
                        subtitle = "يتم احتساب فائض كل نشاط ومستحقات الخياطين..."
                    )
                } else {
                    val scrollState = rememberScrollState()
                    val profitColor = if (sum.atelierNetProfitDzd >= 0) MyStoreColors.AdminEmerald else MyStoreColors.AdminRose
                    val maxRetained = maxOf(
                        sum.tailoringAtelierRetainedDzd,
                        sum.bricoleAtelierRetainedDzd,
                        sum.readyMadeAtelierRetainedDzd,
                        1L
                    )

                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .verticalScroll(scrollState),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        AdminHeroCard(accentColor = profitColor) {
                            AdminStatusPill(
                                label = if (sum.atelierNetProfitDzd >= 0) "ورشة رابحة" else "عجز بالورشة",
                                color = profitColor,
                                icon = if (sum.atelierNetProfitDzd >= 0) Icons.AutoMirrored.Rounded.TrendingUp else Icons.AutoMirrored.Rounded.TrendingDown
                            )
                            Text("صافي فائدة ورشة الخياطة (كاس لاتولي)", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.bodySmall)
                            Text(
                                AlgerianMoneyFormatter.formatDzd(sum.atelierNetProfitDzd),
                                style = MaterialTheme.typography.headlineLarge,
                                fontWeight = FontWeight.Black,
                                color = profitColor
                            )
                            Text(
                                "فائض الورشة (${AlgerianMoneyFormatter.formatDzd(sum.totalAtelierRetainedDzd)}) − رواتب الشهريين (${AlgerianMoneyFormatter.formatDzd(sum.totalMonthlySalariesDzd)})",
                                color = MyStoreColors.AdminTextSecondary,
                                style = MaterialTheme.typography.labelSmall
                            )
                        }

                        // Breakdown by activity with proportional bars
                        AdminLuxuryCard(accentColor = MyStoreColors.AdminSky) {
                            AdminSectionHeader(
                                title = "فائض الورشة حسب النشاط",
                                subtitle = "مفصول بين التفصيل والبريكول والجاهز",
                                icon = Icons.Rounded.DonutLarge,
                                accent = MyStoreColors.AdminSky
                            )
                            AtelierActivityRow(
                                label = "تفصيل العبايات (${sum.tailoringAllocatedCount})",
                                poolDzd = sum.tailoringAllocatedPoolDzd,
                                retainedDzd = sum.tailoringAtelierRetainedDzd,
                                ratio = (sum.tailoringAtelierRetainedDzd.toFloat() / maxRetained.toFloat()).coerceIn(0f, 1f),
                                icon = Icons.Rounded.ContentCut,
                                accent = MyStoreColors.AdminSky
                            )
                            HorizontalDivider(color = MyStoreColors.AdminHairline)
                            AtelierActivityRow(
                                label = "البريكول والتعديلات (${sum.bricoleAllocatedCount})",
                                poolDzd = sum.bricoleAllocatedPoolDzd,
                                retainedDzd = sum.bricoleAtelierRetainedDzd,
                                ratio = (sum.bricoleAtelierRetainedDzd.toFloat() / maxRetained.toFloat()).coerceIn(0f, 1f),
                                icon = Icons.Rounded.Build,
                                accent = MyStoreColors.AdminGold
                            )
                            HorizontalDivider(color = MyStoreColors.AdminHairline)
                            AtelierActivityRow(
                                label = "إنتاج الجاهز (${sum.readyMadeAllocatedCount})",
                                poolDzd = sum.readyMadeAllocatedPoolDzd,
                                retainedDzd = sum.readyMadeAtelierRetainedDzd,
                                ratio = (sum.readyMadeAtelierRetainedDzd.toFloat() / maxRetained.toFloat()).coerceIn(0f, 1f),
                                icon = Icons.Rounded.Checkroom,
                                accent = MyStoreColors.AdminEmerald
                            )
                        }

                        AdminLuxuryCard {
                            AdminSectionHeader(
                                title = "التفاصيل المحاسبية للورشة",
                                icon = Icons.AutoMirrored.Rounded.ReceiptLong,
                                accent = MyStoreColors.AdminGold
                            )
                            AtelierMetricRow("إجمالي الخياطة الموزّعة", sum.totalAllocatedPoolDzd, MyStoreColors.AdminTextPrimary)
                            AtelierMetricRow("حصة خياطي القطعة", sum.totalPieceRateAllocatedDzd, MyStoreColors.AdminSky)
                            AtelierMetricRow("فائض كاس لاتولي المتجمع", sum.totalAtelierRetainedDzd, MyStoreColors.AdminEmerald)
                            HorizontalDivider(color = MyStoreColors.AdminHairline)
                            AtelierMetricRow("رواتب الخياطين الشهريين", sum.totalMonthlySalariesDzd, MyStoreColors.AdminRose)
                            AtelierMetricRow("أعمال بانتظار التوزيع (${sum.unallocatedItemsCount})", sum.unallocatedPoolDzd, MyStoreColors.AdminGold)
                            AtelierMetricRow("دفعات جاهز مفتوحة (${sum.openReadyMadeBatchesCount})", sum.wipReadyMadeFabricDzd, MyStoreColors.AdminViolet)
                            AtelierMetricRow("مستحقات الخياطين الحالية", sum.namedTailorsPayableDzd, MyStoreColors.AdminSky)
                            AtelierMetricRow("سلف مفتوحة عند الخياطين", sum.totalTailorAdvancesDzd, MyStoreColors.AdminGold)
                        }
                        Spacer(Modifier.height(12.dp))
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
        val validSalary = compType == TailorCompType.PIECE_RATE || (salaryStr.toLongOrNull() ?: 0L) > 0L

        AdminModalDialog(
            title = "إضافة خياط / خياطة",
            subtitle = "اختر نظام الدفع (بالقطعة أو شهري)",
            icon = Icons.Rounded.PersonAdd,
            confirmText = "حفظ الخياط",
            confirmEnabled = !state.isSubmitting && fullName.trim().length >= 2 && validSalary,
            onDismiss = { showCreateTailor = false },
            onConfirm = {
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
        ) {
            OutlinedTextField(value = fullName, onValueChange = { fullName = it }, label = { Text("الاسم الكامل *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = phone, onValueChange = { phone = it }, label = { Text("رقم الهاتف (اختياري)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                AdminPillButton(
                    label = "بالقطعة",
                    selected = compType == TailorCompType.PIECE_RATE,
                    onClick = { compType = TailorCompType.PIECE_RATE },
                    icon = Icons.Rounded.ContentCut,
                    accent = MyStoreColors.AdminSky,
                    modifier = Modifier.weight(1f)
                )
                AdminPillButton(
                    label = "راتب شهري",
                    selected = compType == TailorCompType.MONTHLY_SALARY,
                    onClick = { compType = TailorCompType.MONTHLY_SALARY },
                    icon = Icons.AutoMirrored.Rounded.EventNote,
                    accent = MyStoreColors.AdminViolet,
                    modifier = Modifier.weight(1f)
                )
            }
            if (compType == TailorCompType.MONTHLY_SALARY) {
                DzdAmountField(value = salaryStr, onValueChange = { salaryStr = it }, label = "الراتب الشهري (دج) *")
            }
        }
    }

    // Dialog 2: Single Allocate Work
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

    // Dialog 3: Bulk Allocate Work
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

    // Dialog 4: Tailor Statement & Settlement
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
private fun CategoryTabCard(
    title: String,
    count: Int,
    totalDzd: Long,
    icon: ImageVector,
    accent: Color,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        shape = RoundedCornerShape(18.dp),
        color = if (selected) accent.copy(alpha = 0.16f) else MyStoreColors.AdminSurface,
        border = BorderStroke(
            if (selected) 1.5.dp else 1.dp,
            if (selected) accent.copy(alpha = 0.72f) else MyStoreColors.AdminHairline
        ),
        modifier = modifier
            .clip(RoundedCornerShape(18.dp))
            .clickable(onClick = onClick)
    ) {
        Column(
            modifier = Modifier.padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                AdminIconBadge(icon = icon, tint = accent, size = 28.dp, iconSize = 15.dp)
                Text(
                    "$count",
                    color = if (selected) accent else MyStoreColors.AdminTextPrimary,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Black
                )
            }
            Text(
                title,
                color = if (selected) accent else MyStoreColors.AdminTextPrimary,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.ExtraBold,
                maxLines = 1
            )
            Text(
                AlgerianMoneyFormatter.formatDzd(totalDzd),
                color = MyStoreColors.AdminTextSecondary,
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun UnallocatedWorkCard(
    item: UnallocatedTailorWorkDto,
    checked: Boolean,
    onToggleCheck: () -> Unit,
    onClick: () -> Unit
) {
    val accent = workCategoryColor(item.workCategory)
    AdminLuxuryCard(
        accentColor = if (checked) MyStoreColors.AdminEmerald else accent,
        onClick = onClick,
        contentPadding = PaddingValues(12.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Checkbox(checked = checked, onCheckedChange = { onToggleCheck() })
            AdminIconBadge(icon = workCategoryIcon(item.workCategory), tint = accent, size = 36.dp, iconSize = 18.dp)
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                val prefix = item.orderNumber?.let { "طلب #$it — " } ?: "جاهز — "
                Text(
                    "$prefix${item.title}",
                    color = MyStoreColors.AdminTextPrimary,
                    style = MaterialTheme.typography.bodyMedium,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                val meta = buildList {
                    item.modelStyle?.takeIf { it.isNotBlank() }?.let { add("موديل: $it") }
                    item.sizeLabel?.takeIf { it.isNotBlank() }?.let { add("مقاس: $it") }
                    item.customerName?.takeIf { it.isNotBlank() }?.let { add(it) }
                    add(formatAtelierStatusAr(item.statusLabel))
                }
                Text(
                    meta.joinToString(" • "),
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.labelSmall,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    AlgerianMoneyFormatter.formatDzd(item.poolAmountDzd),
                    color = MyStoreColors.AdminGold,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.Black
                )
                AdminStatusPill("توزيع", accent)
            }
        }
    }
}

@Composable
private fun AtelierActivityRow(
    label: String,
    poolDzd: Long,
    retainedDzd: Long,
    ratio: Float,
    icon: ImageVector,
    accent: Color
) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(vertical = 2.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            AdminIconBadge(icon = icon, tint = accent, size = 34.dp, iconSize = 18.dp)
            Column(modifier = Modifier.weight(1f)) {
                Text(label, color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
                Text(
                    "الموزّع: ${AlgerianMoneyFormatter.formatDzd(poolDzd)}",
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.labelSmall
                )
            }
            Text(
                "فائض: ${AlgerianMoneyFormatter.formatDzd(retainedDzd)}",
                color = accent,
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.ExtraBold
            )
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(RoundedCornerShape(50))
                .background(MyStoreColors.AdminSurfaceSubtle)
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(ratio.coerceAtLeast(0.02f))
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(50))
                    .background(accent)
            )
        }
    }
}

@Composable
private fun AtelierMetricRow(label: String, amountDzd: Long, color: Color) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(label, color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.bodySmall)
        Text(AlgerianMoneyFormatter.formatDzd(amountDzd), color = color, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.bodyMedium)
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

    AdminModalDialog(
        title = "توزيع: ${work.title}",
        subtitle = "${formatWorkCategoryAr(work.workCategory)} • حق الخياطة: ${AlgerianMoneyFormatter.formatDzd(work.poolAmountDzd)}",
        icon = workCategoryIcon(work.workCategory),
        iconTint = workCategoryColor(work.workCategory),
        confirmText = "حفظ التوزيع",
        confirmEnabled = !isSubmitting && allSelectedValid,
        onDismiss = onDismiss,
        onConfirm = {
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
    ) {
        if (tailors.isEmpty()) {
            Text("أضف خياطاً واحداً على الأقل من تبويب «الخياطون» أولاً.", color = MyStoreColors.AdminTextSecondary)
        } else {
            Text("اختر من خدم القطعة (واحد أو أكثر):", color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.SemiBold)
            TailorSplitSelector(
                tailors = tailors,
                poolPerItemDzd = work.poolAmountDzd,
                selectedIds = selectedIds,
                amountInputs = amountInputs,
                amountLabelPrefix = "حصة"
            )
            Surface(
                shape = RoundedCornerShape(16.dp),
                color = if (atelierRetained >= 0) MyStoreColors.AdminEmeraldSoft else MyStoreColors.AdminRoseSoft,
                border = BorderStroke(
                    1.dp,
                    if (atelierRetained >= 0) MyStoreColors.AdminEmerald.copy(alpha = 0.45f) else MyStoreColors.AdminRose.copy(alpha = 0.45f)
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        "للخياطين بالقطعة: ${AlgerianMoneyFormatter.formatDzd(pieceTotal)}",
                        color = MyStoreColors.AdminTextPrimary,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        if (atelierRetained >= 0) "الباقي لكاس لاتولي: ${AlgerianMoneyFormatter.formatDzd(atelierRetained)}"
                        else "خطأ: المجموع يتجاوز حق الخياطة!",
                        fontWeight = FontWeight.ExtraBold,
                        color = if (atelierRetained >= 0) MyStoreColors.AdminEmerald else MyStoreColors.AdminRose
                    )
                }
            }
            OutlinedTextField(
                value = notes,
                onValueChange = { notes = it },
                label = { Text("ملاحظة (اختياري)") },
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth()
            )
        }
    }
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

    AdminModalDialog(
        title = "توزيع جماعي (${items.size} قطعة)",
        subtitle = "أقل مبلغ للقطعة: ${AlgerianMoneyFormatter.formatDzd(minPool)} • المجموع: ${AlgerianMoneyFormatter.formatDzd(totalPool)}",
        icon = Icons.Rounded.DynamicFeed,
        iconTint = MyStoreColors.AdminEmerald,
        confirmColor = MyStoreColors.AdminEmerald,
        confirmTextColor = Color(0xFF041D15),
        confirmText = "تأكيد التوزيع الجماعي",
        confirmEnabled = !isSubmitting && allSelectedValid,
        onDismiss = onDismiss,
        onConfirm = {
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
    ) {
        if (tailors.isEmpty()) {
            Text("أضف خياطاً واحداً على الأقل من تبويب «الخياطون» أولاً.", color = MyStoreColors.AdminTextSecondary)
        } else {
            Text(
                "تُطبَّق نفس الحصة للقطعة الواحدة على جميع القطع المختارة دفعة واحدة:",
                color = MyStoreColors.AdminTextSecondary,
                style = MaterialTheme.typography.bodySmall
            )
            TailorSplitSelector(
                tailors = tailors,
                poolPerItemDzd = minPool,
                selectedIds = selectedIds,
                amountInputs = amountInputs,
                amountLabelPrefix = "حصة القطعة لـ"
            )
            Surface(
                shape = RoundedCornerShape(16.dp),
                color = if (pieceTotalPerItem <= minPool) MyStoreColors.AdminEmeraldSoft else MyStoreColors.AdminRoseSoft,
                border = BorderStroke(
                    1.dp,
                    if (pieceTotalPerItem <= minPool) MyStoreColors.AdminEmerald.copy(alpha = 0.45f) else MyStoreColors.AdminRose.copy(alpha = 0.45f)
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        "إجمالي للخياطين (${items.size}×${AlgerianMoneyFormatter.formatDzd(pieceTotalPerItem)}): ${AlgerianMoneyFormatter.formatDzd(pieceTotalAll)}",
                        color = MyStoreColors.AdminTextPrimary,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        if (pieceTotalPerItem <= minPool)
                            "إجمالي لكاس لاتولي: ${AlgerianMoneyFormatter.formatDzd(atelierRetainedAll)}"
                        else
                            "خطأ: حصة القطعة تتجاوز أقل مبلغ (${AlgerianMoneyFormatter.formatDzd(minPool)})!",
                        fontWeight = FontWeight.ExtraBold,
                        color = if (pieceTotalPerItem <= minPool) MyStoreColors.AdminEmerald else MyStoreColors.AdminRose
                    )
                }
            }
            OutlinedTextField(
                value = notes,
                onValueChange = { notes = it },
                label = { Text("ملاحظة (اختياري)") },
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth()
            )
        }
    }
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
        val isMonthly = t.compensationType == TailorCompType.MONTHLY_SALARY
        val accent = if (isMonthly) MyStoreColors.AdminViolet else MyStoreColors.AdminSky
        Surface(
            shape = RoundedCornerShape(16.dp),
            color = if (isSelected) accent.copy(alpha = 0.12f) else MyStoreColors.AdminSurface,
            border = BorderStroke(1.dp, if (isSelected) accent.copy(alpha = 0.55f) else MyStoreColors.AdminHairline),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth().clickable {
                        if (isSelected) {
                            selectedIds.remove(t.tailorId)
                            amountInputs.remove(t.tailorId)
                        } else {
                            selectedIds.add(t.tailorId)
                            if (!isMonthly && amountInputs[t.tailorId].isNullOrBlank()) {
                                amountInputs[t.tailorId] = (poolPerItemDzd / 3L).coerceAtLeast(1L).toString()
                            }
                        }
                    },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Checkbox(
                        checked = isSelected,
                        onCheckedChange = { checked ->
                            if (checked) {
                                if (!selectedIds.contains(t.tailorId)) selectedIds.add(t.tailorId)
                                if (!isMonthly && amountInputs[t.tailorId].isNullOrBlank()) {
                                    amountInputs[t.tailorId] = (poolPerItemDzd / 3L).coerceAtLeast(1L).toString()
                                }
                            } else {
                                selectedIds.remove(t.tailorId)
                                amountInputs.remove(t.tailorId)
                            }
                        }
                    )
                    AdminAvatarBadge(name = t.fullName, accent = accent, size = 34.dp)
                    Column(modifier = Modifier.weight(1f)) {
                        Text(t.fullName, color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
                        Text(t.compensationType.labelAr, color = accent, style = MaterialTheme.typography.labelSmall)
                    }
                }

                if (isSelected && !isMonthly) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        AdminPillButton(
                            label = "⅓ الثلث",
                            selected = amountInputs[t.tailorId] == (poolPerItemDzd / 3L).coerceAtLeast(1L).toString(),
                            onClick = { amountInputs[t.tailorId] = (poolPerItemDzd / 3L).coerceAtLeast(1L).toString() },
                            accent = MyStoreColors.AdminSky
                        )
                        AdminPillButton(
                            label = "½ النصف",
                            selected = amountInputs[t.tailorId] == (poolPerItemDzd / 2L).coerceAtLeast(1L).toString(),
                            onClick = { amountInputs[t.tailorId] = (poolPerItemDzd / 2L).coerceAtLeast(1L).toString() },
                            accent = MyStoreColors.AdminSky
                        )
                        AdminPillButton(
                            label = "كامل",
                            selected = amountInputs[t.tailorId] == poolPerItemDzd.toString(),
                            onClick = { amountInputs[t.tailorId] = poolPerItemDzd.toString() },
                            accent = MyStoreColors.AdminGold
                        )
                    }
                    DzdAmountField(
                        value = amountInputs[t.tailorId].orEmpty(),
                        onValueChange = { amountInputs[t.tailorId] = it },
                        label = "$amountLabelPrefix ${t.fullName} (دج)"
                    )
                } else if (isSelected && isMonthly) {
                    Text(
                        "خياط شهري — يُسجل كإنجاز في ملفه (0 دج زيادة على رصيده والباقي لكاس لاتولي)",
                        style = MaterialTheme.typography.labelSmall,
                        color = MyStoreColors.AdminViolet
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
    var activeAction by remember { mutableStateOf<String?>(null) }
    var amountStr by remember { mutableStateOf("") }
    var noteStr by remember { mutableStateOf("") }
    var monthStr by remember { mutableStateOf("2027-01") }

    val tailoringCount = remember(statement.workLines) { statement.workLines.count { it.workCategory.uppercase() == "TAILORING" } }
    val bricoleCount = remember(statement.workLines) { statement.workLines.count { it.workCategory.uppercase() == "BRICOLE" } }
    val readyMadeCount = remember(statement.workLines) { statement.workLines.count { it.workCategory.uppercase() == "READY_MADE" } }

    val balLabel = when {
        t.netBalanceDzd > 0 -> "المتبقي له: ${AlgerianMoneyFormatter.formatDzd(t.netBalanceDzd)}"
        t.netBalanceDzd < 0 -> "متسلف: ${AlgerianMoneyFormatter.formatDzd(-t.netBalanceDzd)}"
        else -> "الحساب خالص (0 دج)"
    }

    AdminModalDialog(
        title = t.fullName,
        subtitle = "${t.compensationType.labelAr} • $balLabel",
        icon = Icons.Rounded.AccountCircle,
        iconTint = if (t.netBalanceDzd >= 0) MyStoreColors.AdminEmerald else MyStoreColors.AdminGold,
        confirmText = "إغلاق",
        onConfirm = onDismiss,
        dismissText = "إغلاق",
        showConfirmButton = false,
        onDismiss = onDismiss
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminSecondaryButton(
                text = "سلفة",
                icon = Icons.Rounded.MoneyOff,
                accent = MyStoreColors.AdminGold,
                onClick = { activeAction = "advance"; amountStr = ""; noteStr = "" },
                modifier = Modifier.weight(1f)
            )
            AdminPrimaryButton(
                text = "خلاص",
                icon = Icons.Rounded.Payments,
                enabled = t.currentPayableDzd > 0,
                containerColor = MyStoreColors.AdminEmerald,
                contentColor = Color(0xFF041D15),
                onClick = {
                    activeAction = "settle"
                    amountStr = t.currentPayableDzd.toString()
                    noteStr = "محاسبة وخلاص"
                },
                modifier = Modifier.weight(1f)
            )
        }
        if (t.compensationType == TailorCompType.MONTHLY_SALARY) {
            AdminSecondaryButton(
                text = "اعتماد راتب الشهر (يخصم السلفيات تلقائياً)",
                icon = Icons.AutoMirrored.Rounded.EventNote,
                accent = MyStoreColors.AdminViolet,
                onClick = {
                    activeAction = "salary"
                    amountStr = (t.monthlySalaryDzd ?: 0L).toString()
                    noteStr = ""
                },
                modifier = Modifier.fillMaxWidth()
            )
        }

        if (activeAction != null) {
            Surface(
                shape = RoundedCornerShape(16.dp),
                color = MyStoreColors.AdminSurface,
                border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    when (activeAction) {
                        "advance" -> {
                            Text("تسجيل سلفة من الصندوق", color = MyStoreColors.AdminGold, fontWeight = FontWeight.Bold)
                            DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "مبلغ السلفة (دج)")
                            OutlinedTextField(value = noteStr, onValueChange = { noteStr = it }, label = { Text("ملاحظة") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
                            AdminPrimaryButton(
                                text = "تأكيد السلفة",
                                icon = Icons.Rounded.Check,
                                enabled = !isSubmitting && (amountStr.toLongOrNull() ?: 0L) > 0L,
                                onClick = {
                                    onGiveAdvance(amountStr.toLong(), noteStr.trim().ifBlank { null })
                                    activeAction = null
                                },
                                modifier = Modifier.fillMaxWidth()
                            )
                        }
                        "settle" -> {
                            Text("محاسبة / صرف الباقي من الصندوق", color = MyStoreColors.AdminEmerald, fontWeight = FontWeight.Bold)
                            DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "المبلغ المصروف (دج)")
                            OutlinedTextField(value = noteStr, onValueChange = { noteStr = it }, label = { Text("ملاحظة") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
                            AdminPrimaryButton(
                                text = "تأكيد الخلاص",
                                icon = Icons.Rounded.Check,
                                containerColor = MyStoreColors.AdminEmerald,
                                contentColor = Color(0xFF041D15),
                                enabled = !isSubmitting && (amountStr.toLongOrNull() ?: 0L) in 1L..t.currentPayableDzd,
                                onClick = {
                                    onSettle(amountStr.toLong(), noteStr.trim().ifBlank { null })
                                    activeAction = null
                                },
                                modifier = Modifier.fillMaxWidth()
                            )
                        }
                        "salary" -> {
                            Text("اعتماد راتب شهري", color = MyStoreColors.AdminViolet, fontWeight = FontWeight.Bold)
                            OutlinedTextField(value = monthStr, onValueChange = { monthStr = it }, label = { Text("الشهر (YYYY-MM)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
                            DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "الراتب الإجمالي (دج)")
                            OutlinedTextField(value = noteStr, onValueChange = { noteStr = it }, label = { Text("ملاحظة") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
                            AdminPrimaryButton(
                                text = "اعتماد الراتب",
                                icon = Icons.Rounded.Check,
                                containerColor = MyStoreColors.AdminViolet,
                                contentColor = Color(0xFF150E2C),
                                enabled = !isSubmitting && monthStr.trim().length == 7 && (amountStr.toLongOrNull() ?: 0L) > 0L,
                                onClick = {
                                    onAccrueSalary(monthStr.trim(), amountStr.toLongOrNull(), noteStr.trim().ifBlank { null })
                                    activeAction = null
                                },
                                modifier = Modifier.fillMaxWidth()
                            )
                        }
                    }
                }
            }
        }

        HorizontalDivider(color = MyStoreColors.AdminHairline)
        Text("الأعمال المنجزة (${statement.workLines.size})", color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            AdminStatusPill("تفصيل: $tailoringCount", MyStoreColors.AdminSky, icon = Icons.Rounded.ContentCut)
            AdminStatusPill("بريكول: $bricoleCount", MyStoreColors.AdminGold, icon = Icons.Rounded.Build)
            AdminStatusPill("جاهز: $readyMadeCount", MyStoreColors.AdminEmerald, icon = Icons.Rounded.Checkroom)
        }
        if (statement.workLines.isEmpty()) {
            Text("لا توجد أعمال موزّعة بعد.", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.bodySmall)
        } else {
            statement.workLines.take(20).forEach { w ->
                val catColor = workCategoryColor(w.workCategory)
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    AdminIconBadge(icon = workCategoryIcon(w.workCategory), tint = catColor, size = 30.dp, iconSize = 15.dp)
                    Column(modifier = Modifier.weight(1f)) {
                        Text(w.title, color = MyStoreColors.AdminTextPrimary, style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.SemiBold)
                        Text(formatWorkCategoryAr(w.workCategory), color = catColor, style = MaterialTheme.typography.labelSmall)
                    }
                    Text(
                        if (w.payableAmountDzd > 0) "+${AlgerianMoneyFormatter.formatDzd(w.payableAmountDzd)}" else "شهري",
                        color = if (w.payableAmountDzd > 0) MyStoreColors.AdminEmerald else MyStoreColors.AdminViolet,
                        fontWeight = FontWeight.Bold,
                        style = MaterialTheme.typography.bodySmall
                    )
                }
            }
        }

        HorizontalDivider(color = MyStoreColors.AdminHairline)
        Text("السلفيات والدفعات (${statement.payoutsAndAdvances.size})", color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
        if (statement.payoutsAndAdvances.isEmpty()) {
            Text("لا توجد سلفيات أو دفعات بعد.", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.bodySmall)
        } else {
            statement.payoutsAndAdvances.take(15).forEach { p ->
                val isAdv = p.payoutKind == "ADVANCE"
                val kindAr = if (isAdv) "سلفة" else "خلاص"
                val col = if (isAdv) MyStoreColors.AdminGold else MyStoreColors.AdminEmerald
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("$kindAr (${p.paidByName})", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
                    Text("-${AlgerianMoneyFormatter.formatDzd(p.amountDzd)}", color = col, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}
