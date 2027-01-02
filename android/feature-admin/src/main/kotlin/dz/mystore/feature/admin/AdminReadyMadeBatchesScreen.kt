package dz.mystore.feature.admin

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.AlgerianMoneyFormatter
import dz.mystore.core.model.Centimeters
import dz.mystore.core.model.DzdMath
import dz.mystore.core.model.ReadyMadeBatchStatus
import dz.mystore.core.model.formatCmAsMeters
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.components.MetersInputField
import dz.mystore.core.ui.theme.MyStoreColors

/**
 * Redesigned Admin-only 2-stage Ready-Made Production Batches UI (`1210 -> 1232 -> 1220`).
 * Strictly integer-based (`DzdMath.parseMetersToCm`) with zero floats anywhere.
 */
@Composable
fun AdminReadyMadeBatchesSection(
    batches: List<AdminReadyMadeBatchDto>,
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onOpenBatch: (OpenReadyMadeBatchRequest) -> Unit,
    onAddFabric: (String, AddBatchFabricRequest) -> Unit,
    onReceive: (String, ReceiveReadyMadeBatchRequest) -> Unit,
    onCloseBatch: (String, CloseReadyMadeBatchRequest) -> Unit,
    onProduceSingle: (ProduceReadyMadeRequest) -> Unit
) {
    var statusFilter by remember { mutableStateOf<ReadyMadeBatchStatus?>(ReadyMadeBatchStatus.OPEN) }
    var showOpenDialog by remember { mutableStateOf(false) }
    var showQuickSingleDialog by remember { mutableStateOf(false) }
    var addFabricTarget by remember { mutableStateOf<AdminReadyMadeBatchDto?>(null) }
    var receiveTarget by remember { mutableStateOf<AdminReadyMadeBatchDto?>(null) }
    var closeTarget by remember { mutableStateOf<AdminReadyMadeBatchDto?>(null) }

    val openBatches = remember(batches) { batches.filter { it.status == ReadyMadeBatchStatus.OPEN } }
    val wipTotalDzd = remember(openBatches) { openBatches.sumOf { it.totalRemainingCostDzd } }
    val wipTotalCm = remember(openBatches) { openBatches.sumOf { it.totalRemainingCm } }
    val activeFabrics = remember(fabrics) { fabrics.filter { it.isActive && it.availableCm > 0L } }

    val filtered = remember(batches, statusFilter) {
        when (statusFilter) {
            null -> batches
            else -> batches.filter { it.status == statusFilter }
        }
    }

    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        AdminHeroCard(accentColor = MyStoreColors.AdminGold) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        "قماش قيد التشغيل بالورشة",
                        color = MyStoreColors.AdminTextSecondary,
                        style = MaterialTheme.typography.bodySmall
                    )
                    Text(
                        AlgerianMoneyFormatter.formatDzd(wipTotalDzd),
                        color = MyStoreColors.AdminGold,
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Black
                    )
                    Text(
                        "${formatCmAsMeters(wipTotalCm)} متبقية في ${openBatches.size} دفعة مفتوحة",
                        color = MyStoreColors.AdminTextSecondary,
                        style = MaterialTheme.typography.labelSmall
                    )
                }
                AdminStatusPill(
                    label = "${batches.size} دفعة",
                    color = MyStoreColors.AdminGold,
                    icon = Icons.Rounded.PrecisionManufacturing
                )
            }
        }

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminPrimaryButton(
                text = "فتح دفعة قماش",
                icon = Icons.Rounded.AddBox,
                enabled = activeFabrics.isNotEmpty(),
                containerColor = MyStoreColors.AdminEmerald,
                contentColor = Color(0xFF041D15),
                onClick = { showOpenDialog = true },
                modifier = Modifier.weight(1.3f)
            )
            AdminSecondaryButton(
                text = "قطعة سريعة",
                icon = Icons.Rounded.FlashOn,
                enabled = activeFabrics.isNotEmpty(),
                accent = MyStoreColors.AdminGold,
                onClick = { showQuickSingleDialog = true },
                modifier = Modifier.weight(1f)
            )
        }

        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            AdminPillButton(
                label = "مفتوحة (${openBatches.size})",
                selected = statusFilter == ReadyMadeBatchStatus.OPEN,
                onClick = { statusFilter = ReadyMadeBatchStatus.OPEN },
                icon = Icons.Rounded.PendingActions,
                accent = MyStoreColors.AdminGold
            )
            AdminPillButton(
                label = "مغلقة (${batches.count { it.status == ReadyMadeBatchStatus.CLOSED }})",
                selected = statusFilter == ReadyMadeBatchStatus.CLOSED,
                onClick = { statusFilter = ReadyMadeBatchStatus.CLOSED },
                icon = Icons.Rounded.TaskAlt,
                accent = MyStoreColors.AdminEmerald
            )
            AdminPillButton(
                label = "الكل (${batches.size})",
                selected = statusFilter == null,
                onClick = { statusFilter = null },
                accent = MyStoreColors.AdminSky
            )
        }

        if (filtered.isEmpty()) {
            AdminEmptyState(
                icon = Icons.Rounded.PrecisionManufacturing,
                title = if (statusFilter == ReadyMadeBatchStatus.OPEN) "لا توجد دفعات مفتوحة" else "لا توجد دفعات مطابقة",
                subtitle = if (statusFilter == ReadyMadeBatchStatus.OPEN)
                    "اضغط «فتح دفعة قماش» لإرسال رولو أو قصاصات للتفصيل وحساب تكلفتها بدقة."
                else
                    "جرّب التبديل بين المفتوحة والمغلقة.",
                actionLabel = if (statusFilter == ReadyMadeBatchStatus.OPEN && activeFabrics.isNotEmpty()) "فتح دفعة قماش" else null,
                onAction = if (statusFilter == ReadyMadeBatchStatus.OPEN && activeFabrics.isNotEmpty()) ({ showOpenDialog = true }) else null
            )
        } else {
            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                contentPadding = PaddingValues(bottom = 16.dp)
            ) {
                items(filtered, key = { it.id }) { batch ->
                    BatchCard(
                        batch = batch,
                        isSubmitting = isSubmitting,
                        onAddFabric = { addFabricTarget = batch },
                        onReceive = { receiveTarget = batch },
                        onClose = { closeTarget = batch }
                    )
                }
            }
        }
    }

    if (showOpenDialog) {
        OpenBatchDialog(
            fabrics = activeFabrics,
            isSubmitting = isSubmitting,
            onDismiss = { showOpenDialog = false },
            onConfirm = { req ->
                onOpenBatch(req)
                showOpenDialog = false
            }
        )
    }

    if (showQuickSingleDialog) {
        QuickSingleReadyMadeDialog(
            fabrics = activeFabrics,
            isSubmitting = isSubmitting,
            onDismiss = { showQuickSingleDialog = false },
            onConfirm = { req ->
                onProduceSingle(req)
                showQuickSingleDialog = false
            }
        )
    }

    addFabricTarget?.let { batch ->
        AddFabricToBatchDialog(
            batch = batch,
            fabrics = activeFabrics,
            isSubmitting = isSubmitting,
            onDismiss = { addFabricTarget = null },
            onConfirm = { req ->
                onAddFabric(batch.id, req)
                addFabricTarget = null
            }
        )
    }

    receiveTarget?.let { batch ->
        ReceiveFromBatchDialog(
            batch = batch,
            isSubmitting = isSubmitting,
            onDismiss = { receiveTarget = null },
            onConfirm = { req ->
                onReceive(batch.id, req)
                receiveTarget = null
            }
        )
    }

    closeTarget?.let { batch ->
        CloseBatchDialog(
            batch = batch,
            isSubmitting = isSubmitting,
            onDismiss = { closeTarget = null },
            onConfirm = { req ->
                onCloseBatch(batch.id, req)
                closeTarget = null
            }
        )
    }
}

@Composable
private fun BatchCard(
    batch: AdminReadyMadeBatchDto,
    isSubmitting: Boolean,
    onAddFabric: () -> Unit,
    onReceive: () -> Unit,
    onClose: () -> Unit
) {
    val isOpen = batch.status == ReadyMadeBatchStatus.OPEN
    val badgeColor = if (isOpen) MyStoreColors.AdminGold else MyStoreColors.AdminEmerald

    AdminLuxuryCard(accentColor = badgeColor) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            AdminIconBadge(
                icon = if (isOpen) Icons.Rounded.PrecisionManufacturing else Icons.Rounded.Verified,
                tint = badgeColor,
                size = 42.dp,
                iconSize = 21.dp
            )
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    "دفعة #${batch.batchNumber} — ${batch.title}",
                    color = MyStoreColors.AdminTextPrimary,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.ExtraBold
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    AdminStatusPill(batch.status.labelAr, badgeColor)
                    Text(
                        "${batch.totalProducedCount} قطعة",
                        color = MyStoreColors.AdminTextSecondary,
                        style = MaterialTheme.typography.labelSmall
                    )
                }
            }
            Column(horizontalAlignment = Alignment.End) {
                Text(
                    AlgerianMoneyFormatter.formatDzd(
                        if (isOpen) batch.totalRemainingCostDzd else batch.totalInitialCostDzd
                    ),
                    color = badgeColor,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.Black
                )
                Text(
                    if (isOpen) "متبقي ${formatCmAsMeters(batch.totalRemainingCm)}"
                    else "مُرجع ${formatCmAsMeters(batch.totalReturnedCm)}",
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.labelSmall
                )
            }
        }

        // Per-fabric progress bars
        batch.fabrics.forEach { bf ->
            val consumedRatio = if (bf.initialCm > 0L) {
                ((bf.initialCm - bf.remainingCm).toFloat() / bf.initialCm.toFloat()).coerceIn(0f, 1f)
            } else 1f
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(
                        "${bf.fabricName} (${bf.producedCount} قطعة)",
                        color = MyStoreColors.AdminTextPrimary,
                        style = MaterialTheme.typography.bodySmall,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        "${formatCmAsMeters(bf.remainingCm)} / ${formatCmAsMeters(bf.initialCm)}",
                        color = MyStoreColors.AdminTextSecondary,
                        style = MaterialTheme.typography.labelSmall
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
                            .fillMaxWidth(consumedRatio.coerceAtLeast(0.02f))
                            .fillMaxHeight()
                            .clip(RoundedCornerShape(50))
                            .background(if (isOpen) MyStoreColors.AdminSky else MyStoreColors.AdminEmerald)
                    )
                }
            }
        }

        if (batch.abayas.isNotEmpty()) {
            val groupedByStyle = batch.abayas.groupBy { it.modelStyle?.takeIf { s -> s.isNotBlank() } ?: it.title }
            Text(
                "الموديلات المستلمة: " + groupedByStyle.entries.joinToString(" • ") { "${it.key} (${it.value.size})" },
                color = MyStoreColors.AdminTextSecondary,
                style = MaterialTheme.typography.labelSmall
            )
        }

        if (isOpen) {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                AdminSecondaryButton(
                    text = "قماش",
                    icon = Icons.Rounded.Add,
                    enabled = !isSubmitting,
                    accent = MyStoreColors.AdminSky,
                    onClick = onAddFabric,
                    modifier = Modifier.weight(0.95f)
                )
                AdminSecondaryButton(
                    text = "استلام قطع",
                    icon = Icons.Rounded.MoveToInbox,
                    enabled = !isSubmitting,
                    accent = MyStoreColors.AdminEmerald,
                    onClick = onReceive,
                    modifier = Modifier.weight(1.2f)
                )
                AdminPrimaryButton(
                    text = "إغلاق",
                    icon = Icons.Rounded.Inventory,
                    enabled = !isSubmitting,
                    onClick = onClose,
                    modifier = Modifier.weight(1f)
                )
            }
        }
    }
}

private data class DraftBatchFabricLine(
    val id: Int,
    val fabricId: String,
    val metersRaw: String = "10.0",
    val cm: Centimeters? = Centimeters(1000)
)

@Composable
private fun OpenBatchDialog(
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (OpenReadyMadeBatchRequest) -> Unit
) {
    var title by remember { mutableStateOf("") }
    var notes by remember { mutableStateOf("") }
    var nextId by remember { mutableIntStateOf(1) }
    val lines = remember {
        mutableStateListOf(
            DraftBatchFabricLine(id = 0, fabricId = fabrics.firstOrNull()?.id.orEmpty())
        )
    }
    val valid = title.trim().length >= 2 && lines.isNotEmpty() && lines.all { it.fabricId.isNotBlank() && it.cm != null }

    AdminModalDialog(
        title = "فتح دفعة قماش بالورشة",
        subtitle = "تُنقل الأمتار إلى «قيد الإنتاج» دون تسجيل عبايات أو دين خياطة بعد",
        icon = Icons.Rounded.PrecisionManufacturing,
        confirmText = "فتح الدفعة",
        confirmEnabled = !isSubmitting && valid,
        onDismiss = onDismiss,
        onConfirm = {
            onConfirm(
                OpenReadyMadeBatchRequest(
                    title = title.trim(),
                    fabrics = lines.map { BatchFabricInput(it.fabricId, it.cm!!.value) },
                    notes = notes.trim().ifBlank { null }
                )
            )
        }
    ) {
        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            label = { Text("اسم الدفعة (مثال: دفعة رولو كريب أسود) *") },
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )
        lines.forEachIndexed { idx, line ->
            val chosen = fabrics.find { it.id == line.fabricId } ?: fabrics.first()
            Surface(
                shape = RoundedCornerShape(16.dp),
                color = MyStoreColors.AdminSurface,
                border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("قماش #${idx + 1}: ${chosen.name}", color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
                        if (lines.size > 1) {
                            IconButton(onClick = { lines.removeAt(idx) }, modifier = Modifier.size(28.dp)) {
                                Icon(Icons.Rounded.DeleteOutline, contentDescription = "حذف", tint = MyStoreColors.AdminRose)
                            }
                        }
                    }
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        fabrics.forEach { f ->
                            AdminPillButton(
                                label = "${f.name} (${formatCmAsMeters(f.availableCm)})",
                                selected = line.fabricId == f.id,
                                onClick = { lines[idx] = line.copy(fabricId = f.id) },
                                accent = MyStoreColors.AdminSky
                            )
                        }
                    }
                    MetersInputField(
                        value = line.metersRaw,
                        onValueChange = { raw, c -> lines[idx] = line.copy(metersRaw = raw, cm = c) },
                        showQuickPresets = true
                    )
                }
            }
        }
        AdminSecondaryButton(
            text = "إضافة رولو / نوع قماش آخر",
            icon = Icons.Rounded.Add,
            accent = MyStoreColors.AdminSky,
            onClick = { lines.add(DraftBatchFabricLine(id = nextId++, fabricId = fabrics.firstOrNull()?.id.orEmpty())) },
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = notes,
            onValueChange = { notes = it },
            label = { Text("ملاحظات (اختياري)") },
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )
    }
}

@Composable
private fun AddFabricToBatchDialog(
    batch: AdminReadyMadeBatchDto,
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (AddBatchFabricRequest) -> Unit
) {
    var selectedFab by remember { mutableStateOf(fabrics.firstOrNull()) }
    var metersRaw by remember { mutableStateOf("5.0") }
    var cm by remember { mutableStateOf<Centimeters?>(Centimeters(500)) }
    var notes by remember { mutableStateOf("") }

    AdminModalDialog(
        title = "إضافة قماش للدفعة #${batch.batchNumber}",
        subtitle = batch.title,
        icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
        iconTint = MyStoreColors.AdminSky,
        confirmColor = MyStoreColors.AdminSky,
        confirmTextColor = Color(0xFF071A30),
        confirmText = "إضافة للدفعة",
        confirmEnabled = !isSubmitting && selectedFab != null && cm != null,
        onDismiss = onDismiss,
        onConfirm = {
            onConfirm(
                AddBatchFabricRequest(
                    fabrics = listOf(BatchFabricInput(selectedFab!!.id, cm!!.value)),
                    notes = notes.trim().ifBlank { null }
                )
            )
        }
    ) {
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            fabrics.forEach { f ->
                AdminPillButton(
                    label = "${f.name} (${formatCmAsMeters(f.availableCm)})",
                    selected = selectedFab?.id == f.id,
                    onClick = { selectedFab = f },
                    accent = MyStoreColors.AdminSky
                )
            }
        }
        MetersInputField(value = metersRaw, onValueChange = { r, c -> metersRaw = r; cm = c }, showQuickPresets = true)
        OutlinedTextField(value = notes, onValueChange = { notes = it }, label = { Text("ملاحظة (اختياري)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
    }
}

@Composable
private fun QuickSingleReadyMadeDialog(
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (ProduceReadyMadeRequest) -> Unit
) {
    var title by remember { mutableStateOf("") }
    var fab by remember { mutableStateOf(fabrics.firstOrNull()) }
    var metersRaw by remember { mutableStateOf("3.0") }
    var cm by remember { mutableStateOf<Centimeters?>(Centimeters(300)) }
    var tailoringCost by remember { mutableStateOf("2000") }
    var sizeLabel by remember { mutableStateOf("") }
    var suggestedPrice by remember { mutableStateOf("") }

    AdminModalDialog(
        title = "تحويل قطعة جاهزة سريعة",
        subtitle = "قطعة واحدة مباشرة للمخزون بدون فتح دفعة",
        icon = Icons.Rounded.FlashOn,
        confirmText = "تحويل للمخزون",
        confirmEnabled = !isSubmitting && title.trim().length >= 2 && fab != null && cm != null,
        onDismiss = onDismiss,
        onConfirm = {
            onConfirm(
                ProduceReadyMadeRequest(
                    fabricId = fab!!.id,
                    lengthCm = cm!!.value,
                    tailoringCostDzd = tailoringCost.toLongOrNull() ?: 0L,
                    title = title.trim(),
                    sizeLabel = sizeLabel.trim().ifBlank { null },
                    suggestedSalePriceDzd = suggestedPrice.toLongOrNull()?.takeIf { it > 0L }
                )
            )
        }
    ) {
        OutlinedTextField(value = title, onValueChange = { title = it }, label = { Text("اسم/موديل العباية *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            fabrics.forEach { f ->
                AdminPillButton(
                    label = "${f.name} (${formatCmAsMeters(f.availableCm)})",
                    selected = fab?.id == f.id,
                    onClick = { fab = f },
                    accent = MyStoreColors.AdminGold
                )
            }
        }
        MetersInputField(value = metersRaw, onValueChange = { r, c -> metersRaw = r; cm = c }, showQuickPresets = true)
        DzdAmountField(value = tailoringCost, onValueChange = { tailoringCost = it }, label = "تكلفة الخياطة (دج)")
        OutlinedTextField(value = sizeLabel, onValueChange = { sizeLabel = it }, label = { Text("المقاس (اختياري)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        DzdAmountField(value = suggestedPrice, onValueChange = { suggestedPrice = it }, label = "سعر البيع المقترح (اختياري)")
    }
}

@Composable
private fun ReceiveFromBatchDialog(
    batch: AdminReadyMadeBatchDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (ReceiveReadyMadeBatchRequest) -> Unit
) {
    val activeFabrics = remember(batch) { batch.fabrics.filter { it.remainingCm > 0L } }
    var selectedBf by remember { mutableStateOf(activeFabrics.firstOrNull()) }
    var modelStyle by remember { mutableStateOf("كلوش") }
    var title by remember { mutableStateOf("") }
    var sizeLabel by remember { mutableStateOf("M") }
    var qtyStr by remember { mutableStateOf("1") }
    var metersRaw by remember { mutableStateOf("3.0") }
    var cm by remember { mutableStateOf<Centimeters?>(Centimeters(300)) }
    var tailorCostStr by remember { mutableStateOf("2000") }
    var suggestedStr by remember { mutableStateOf("") }

    val qty = qtyStr.toIntOrNull() ?: 0
    val neededCm = if (cm != null && qty > 0) cm!!.value.toLong() * qty.toLong() else 0L
    val valid = selectedBf != null && qty in 1..100 && cm != null && neededCm <= selectedBf!!.remainingCm &&
        (title.trim().length >= 2 || modelStyle.trim().length >= 2)

    AdminModalDialog(
        title = "استلام قطع من دفعة #${batch.batchNumber}",
        subtitle = "تُضاف فوراً للمخزون وقائمة التوزيع وتبقى الدفعة مفتوحة",
        icon = Icons.Rounded.MoveToInbox,
        iconTint = MyStoreColors.AdminEmerald,
        confirmColor = MyStoreColors.AdminEmerald,
        confirmTextColor = Color(0xFF041D15),
        confirmText = "استلام للمخزون",
        confirmEnabled = !isSubmitting && valid,
        onDismiss = onDismiss,
        onConfirm = {
            val finalTitle = title.trim().ifBlank { "عباية ${modelStyle.trim()}" }
            onConfirm(
                ReceiveReadyMadeBatchRequest(
                    items = listOf(
                        ReceiveBatchAbayaGroupInput(
                            batchFabricId = selectedBf!!.id,
                            title = finalTitle,
                            modelStyle = modelStyle.trim().ifBlank { null },
                            sizeLabel = sizeLabel.trim().ifBlank { null },
                            quantity = qty,
                            lengthCmPerPiece = cm!!.value,
                            tailoringCostDzd = tailorCostStr.toLongOrNull() ?: 0L,
                            suggestedSalePriceDzd = suggestedStr.toLongOrNull()?.takeIf { it > 0L }
                        )
                    )
                )
            )
        }
    ) {
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            activeFabrics.forEach { bf ->
                AdminPillButton(
                    label = "${bf.fabricName} (${formatCmAsMeters(bf.remainingCm)})",
                    selected = selectedBf?.id == bf.id,
                    onClick = { selectedBf = bf },
                    accent = MyStoreColors.AdminEmerald
                )
            }
        }
        OutlinedTextField(value = modelStyle, onValueChange = { modelStyle = it }, label = { Text("الفصالة / الموديل (كلوش، فراشة...) *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = title, onValueChange = { title = it }, label = { Text("الاسم الكامل للقطعة (اختياري)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(value = qtyStr, onValueChange = { qtyStr = it.filter(Char::isDigit) }, label = { Text("العدد *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.weight(1f))
            OutlinedTextField(value = sizeLabel, onValueChange = { sizeLabel = it }, label = { Text("المقاس") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.weight(1f))
        }
        MetersInputField(value = metersRaw, onValueChange = { r, c -> metersRaw = r; cm = c }, label = "أمتار القطعة الواحدة", showQuickPresets = true)
        DzdAmountField(value = tailorCostStr, onValueChange = { tailorCostStr = it }, label = "حق خياطة القطعة الواحدة (دج)")
        DzdAmountField(value = suggestedStr, onValueChange = { suggestedStr = it }, label = "سعر البيع المقترح (اختياري)")
        if (selectedBf != null && neededCm > selectedBf!!.remainingCm) {
            AdminStatusPill(
                label = "المطلوب (${formatCmAsMeters(neededCm)}) يتجاوز المتبقي (${formatCmAsMeters(selectedBf!!.remainingCm)})",
                color = MyStoreColors.AdminRose,
                icon = Icons.Rounded.WarningAmber
            )
        }
    }
}

private data class DraftCloseGroup(
    val id: Int,
    val batchFabricId: String,
    val modelStyle: String = "فراشة",
    val sizeLabel: String = "L",
    val quantityRaw: String = "1",
    val estMetersRaw: String = "3.0",
    val estCm: Centimeters? = Centimeters(300),
    val tailoringCostRaw: String = "2000",
    val suggestedPriceRaw: String = ""
)

private fun parseNonNegativeMetersToCm(raw: String): Long? {
    val clean = raw.trim().replace(',', '.')
    if (clean.isEmpty() || clean == "0" || clean == "0.0" || clean == "0.00") return 0L
    return DzdMath.parseMetersToCm(clean)?.value?.toLong()
}

@Composable
private fun CloseBatchDialog(
    batch: AdminReadyMadeBatchDto,
    isSubmitting: Boolean,
    onDismiss: () -> Unit,
    onConfirm: (CloseReadyMadeBatchRequest) -> Unit
) {
    val returnInputs = remember(batch) {
        mutableStateMapOf<String, String>().apply {
            batch.fabrics.forEach { put(it.id, "0") }
        }
    }
    var nextId by remember { mutableIntStateOf(1) }
    val finalGroups = remember(batch) {
        mutableStateListOf<DraftCloseGroup>().apply {
            batch.fabrics.firstOrNull { it.remainingCm > 0L }?.let { bf ->
                add(DraftCloseGroup(id = 0, batchFabricId = bf.id))
            }
        }
    }
    var notes by remember { mutableStateOf("") }

    val returnsValid = batch.fabrics.all { bf ->
        val cmVal = parseNonNegativeMetersToCm(returnInputs[bf.id].orEmpty()) ?: -1L
        cmVal in 0L..bf.remainingCm
    }
    val groupsValid = finalGroups.all { g ->
        val q = g.quantityRaw.toIntOrNull() ?: 0
        g.modelStyle.trim().length >= 2 && q in 1..100
    }

    AdminModalDialog(
        title = "إغلاق دفعة #${batch.batchNumber}",
        subtitle = "تُرجع الأمتار السليمة ويوزّع الشوت بدقة 0 دج على العبايات النهائية",
        icon = Icons.Rounded.Inventory,
        confirmText = "تأكيد الإغلاق والتسوية",
        confirmEnabled = !isSubmitting && returnsValid && groupsValid,
        onDismiss = onDismiss,
        onConfirm = {
            val returnsList = batch.fabrics.mapNotNull { bf ->
                val cmVal = parseNonNegativeMetersToCm(returnInputs[bf.id].orEmpty()) ?: 0L
                if (cmVal > 0L) BatchFabricReturnInput(bf.id, cmVal) else null
            }
            val itemsList = finalGroups.map { g ->
                CloseBatchAbayaGroupInput(
                    batchFabricId = g.batchFabricId,
                    title = "عباية ${g.modelStyle.trim()}",
                    modelStyle = g.modelStyle.trim(),
                    sizeLabel = g.sizeLabel.trim().ifBlank { null },
                    quantity = g.quantityRaw.toIntOrNull() ?: 1,
                    lengthCmPerPiece = g.estCm?.value,
                    tailoringCostDzd = g.tailoringCostRaw.toLongOrNull() ?: 0L,
                    suggestedSalePriceDzd = g.suggestedPriceRaw.toLongOrNull()?.takeIf { it > 0L }
                )
            }
            onConfirm(
                CloseReadyMadeBatchRequest(
                    returns = returnsList,
                    finalItems = itemsList,
                    notes = notes.trim().ifBlank { null }
                )
            )
        }
    ) {
        Text("1) القماش السليم المرتجع للمخزون:", color = MyStoreColors.AdminGold, fontWeight = FontWeight.Bold)
        batch.fabrics.forEach { bf ->
            if (bf.remainingCm > 0L) {
                OutlinedTextField(
                    value = returnInputs[bf.id].orEmpty(),
                    onValueChange = { returnInputs[bf.id] = it },
                    label = { Text("مرتجع من ${bf.fabricName} (المتبقي ${formatCmAsMeters(bf.remainingCm)}) — م") },
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth()
                )
            }
        }

        HorizontalDivider(color = MyStoreColors.AdminHairline)
        Text("2) العبايات النهائية المستلمة عند الإغلاق:", color = MyStoreColors.AdminEmerald, fontWeight = FontWeight.Bold)
        finalGroups.forEachIndexed { idx, g ->
            val bf = batch.fabrics.find { it.id == g.batchFabricId } ?: batch.fabrics.first()
            Surface(
                shape = RoundedCornerShape(16.dp),
                color = MyStoreColors.AdminSurface,
                border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("موديل #${idx + 1} (${bf.fabricName})", color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
                        IconButton(onClick = { finalGroups.removeAt(idx) }, modifier = Modifier.size(28.dp)) {
                            Icon(Icons.Rounded.DeleteOutline, contentDescription = "حذف", tint = MyStoreColors.AdminRose)
                        }
                    }
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        batch.fabrics.forEach { opt ->
                            AdminPillButton(
                                label = opt.fabricName,
                                selected = g.batchFabricId == opt.id,
                                onClick = { finalGroups[idx] = g.copy(batchFabricId = opt.id) },
                                accent = MyStoreColors.AdminEmerald
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        OutlinedTextField(
                            value = g.modelStyle,
                            onValueChange = { finalGroups[idx] = g.copy(modelStyle = it) },
                            label = { Text("الفصالة *") },
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(1.4f)
                        )
                        OutlinedTextField(
                            value = g.sizeLabel,
                            onValueChange = { finalGroups[idx] = g.copy(sizeLabel = it) },
                            label = { Text("المقاس") },
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(0.9f)
                        )
                        OutlinedTextField(
                            value = g.quantityRaw,
                            onValueChange = { finalGroups[idx] = g.copy(quantityRaw = it.filter(Char::isDigit)) },
                            label = { Text("العدد *") },
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(0.8f)
                        )
                    }
                    MetersInputField(
                        value = g.estMetersRaw,
                        onValueChange = { r, c -> finalGroups[idx] = g.copy(estMetersRaw = r, estCm = c) },
                        label = "وزن الأمتار التقريبي للقطعة (للتوزيع)",
                        showQuickPresets = false
                    )
                    DzdAmountField(
                        value = g.tailoringCostRaw,
                        onValueChange = { finalGroups[idx] = g.copy(tailoringCostRaw = it) },
                        label = "حق خياطة القطعة (دج)"
                    )
                    DzdAmountField(
                        value = g.suggestedPriceRaw,
                        onValueChange = { finalGroups[idx] = g.copy(suggestedPriceRaw = it) },
                        label = "سعر البيع المقترح (اختياري)"
                    )
                }
            }
        }
        AdminSecondaryButton(
            text = "إضافة موديل / مقاس آخر",
            icon = Icons.Rounded.Add,
            accent = MyStoreColors.AdminEmerald,
            onClick = {
                batch.fabrics.firstOrNull()?.let { bf ->
                    finalGroups.add(DraftCloseGroup(id = nextId++, batchFabricId = bf.id))
                }
            },
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = notes,
            onValueChange = { notes = it },
            label = { Text("ملاحظات الإغلاق (اختياري)") },
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )
    }
}
