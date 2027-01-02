package dz.mystore.feature.admin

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
import dz.mystore.core.model.Centimeters
import dz.mystore.core.model.DzdMath
import dz.mystore.core.model.ReadyMadeBatchStatus
import dz.mystore.core.model.formatCmAsMeters
import dz.mystore.core.ui.components.AdminGlassCard
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.components.MetersInputField
import dz.mystore.core.ui.theme.MyStoreColors

/**
 * Admin-only 2-stage Ready-Made Production Batches UI (`1210 -> 1232 -> 1220`):
 * - Open a roll/remnant batch without creating fake abayas or tailor debt yet.
 * - Add extra fabric rolls/cuts while the batch is still OPEN.
 * - Receive finished pieces mid-batch (immediately sellable + pay tailors on payday).
 * - Close the batch by returning intact leftover meters and entering final models/sizes
 *   (natural cutting waste absorbed across produced abayas with 0 DZD drift).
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

    val filtered = remember(batches, statusFilter) {
        when (statusFilter) {
            null -> batches
            else -> batches.filter { it.status == statusFilter }
        }
    }

    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // KPI Summary Card
        AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = MyStoreColors.GoldAccent) {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Column {
                    Text("قماش قيد التشغيل بالورشة", color = Color.White.copy(alpha = 0.78f), style = MaterialTheme.typography.bodySmall)
                    Text(
                        AlgerianMoneyFormatter.formatDzd(wipTotalDzd),
                        color = MyStoreColors.GoldAccent,
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Black
                    )
                    Text(
                        "${formatCmAsMeters(wipTotalCm)} متبقية في ${openBatches.size} دفعة مفتوحة",
                        color = Color.White.copy(alpha = 0.72f),
                        style = MaterialTheme.typography.labelSmall
                    )
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text("إجمالي الدفعات", color = Color.White.copy(alpha = 0.72f), style = MaterialTheme.typography.labelSmall)
                    Text("${batches.size}", color = Color.White, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                }
            }
        }

        // Primary Action Buttons
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(
                onClick = { showOpenDialog = true },
                enabled = fabrics.any { it.isActive && it.availableCm > 0L },
                modifier = Modifier.weight(1.4f),
                colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald)
            ) {
                Text("+ فتح دفعة قماش", fontWeight = FontWeight.Bold)
            }
            OutlinedButton(
                onClick = { showQuickSingleDialog = true },
                enabled = fabrics.any { it.isActive && it.availableCm > 0L },
                modifier = Modifier.weight(1f)
            ) {
                Text("+ قطعة سريعة", color = Color.White)
            }
        }

        // Open / Closed / All Filter
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            FilterChip(
                selected = statusFilter == ReadyMadeBatchStatus.OPEN,
                onClick = { statusFilter = ReadyMadeBatchStatus.OPEN },
                label = { Text("مفتوحة (${openBatches.size})") }
            )
            FilterChip(
                selected = statusFilter == ReadyMadeBatchStatus.CLOSED,
                onClick = { statusFilter = ReadyMadeBatchStatus.CLOSED },
                label = { Text("مغلقة (${batches.count { it.status == ReadyMadeBatchStatus.CLOSED }})") }
            )
            FilterChip(
                selected = statusFilter == null,
                onClick = { statusFilter = null },
                label = { Text("الكل (${batches.size})") }
            )
        }

        // Batches List
        if (filtered.isEmpty()) {
            AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
                Text(
                    if (statusFilter == ReadyMadeBatchStatus.OPEN)
                        "لا توجد دفعات مفتوحة بالورشة حالياً — اضغط «+ فتح دفعة قماش» لإرسال رولو أو قصاصات للتفصيل."
                    else
                        "لا توجد دفعات في هذا الفلتر.",
                    color = Color.White.copy(alpha = 0.85f)
                )
            }
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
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
            fabrics = fabrics.filter { it.isActive && it.availableCm > 0L },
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
            fabrics = fabrics.filter { it.isActive && it.availableCm > 0L },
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
            fabrics = fabrics.filter { it.isActive && it.availableCm > 0L },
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
    val badgeColor = if (isOpen) MyStoreColors.GoldAccent else MyStoreColors.EmeraldGlow

    AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = badgeColor) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        "دفعة #${batch.batchNumber} — ${batch.title}",
                        color = Color.White,
                        fontWeight = FontWeight.ExtraBold
                    )
                    Text(
                        "${batch.status.labelAr} • أُنتج ${batch.totalProducedCount} قطعة",
                        color = badgeColor,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Bold
                    )
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text(
                        AlgerianMoneyFormatter.formatDzd(
                            if (isOpen) batch.totalRemainingCostDzd else batch.totalInitialCostDzd
                        ),
                        color = badgeColor,
                        fontWeight = FontWeight.ExtraBold
                    )
                    Text(
                        if (isOpen) "متبقي: ${formatCmAsMeters(batch.totalRemainingCm)}"
                        else "مُرجع: ${formatCmAsMeters(batch.totalReturnedCm)}",
                        color = Color.White.copy(alpha = 0.7f),
                        style = MaterialTheme.typography.labelSmall
                    )
                }
            }

            // Per-fabric progress bars
            batch.fabrics.forEach { bf ->
                val consumedRatio = if (bf.initialCm > 0L) {
                    ((bf.initialCm - bf.remainingCm).toFloat() / bf.initialCm.toFloat()).coerceIn(0f, 1f)
                } else 1f
                Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text(
                            "${bf.fabricName} (${bf.producedCount} قطعة)",
                            color = Color.White.copy(alpha = 0.9f),
                            style = MaterialTheme.typography.bodySmall,
                            fontWeight = FontWeight.SemiBold
                        )
                        Text(
                            "${formatCmAsMeters(bf.remainingCm)} / ${formatCmAsMeters(bf.initialCm)}",
                            color = Color.White.copy(alpha = 0.72f),
                            style = MaterialTheme.typography.labelSmall
                        )
                    }
                    LinearProgressIndicator(
                        progress = { consumedRatio },
                        modifier = Modifier.fillMaxWidth().height(6.dp),
                        color = if (isOpen) MyStoreColors.CyanAccent else MyStoreColors.EmeraldGlow,
                        trackColor = Color.White.copy(alpha = 0.14f)
                    )
                }
            }

            if (batch.abayas.isNotEmpty()) {
                val groupedByStyle = batch.abayas.groupBy { it.modelStyle?.takeIf { s -> s.isNotBlank() } ?: it.title }
                Text(
                    "الموديلات المستلمة: " + groupedByStyle.entries.joinToString(" • ") { "${it.key} (${it.value.size})" },
                    color = Color.White.copy(alpha = 0.75f),
                    style = MaterialTheme.typography.labelSmall
                )
            }

            if (isOpen) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    OutlinedButton(
                        enabled = !isSubmitting,
                        onClick = onAddFabric,
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 6.dp)
                    ) { Text("+ قماش", color = Color.White, style = MaterialTheme.typography.labelMedium) }
                    FilledTonalButton(
                        enabled = !isSubmitting,
                        onClick = onReceive,
                        modifier = Modifier.weight(1.2f),
                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 6.dp)
                    ) { Text("+ استلام قطع", style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold) }
                    Button(
                        enabled = !isSubmitting,
                        onClick = onClose,
                        modifier = Modifier.weight(1.2f),
                        colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.GoldAccent),
                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 6.dp)
                    ) { Text("إغلاق الدفعة", color = MyStoreColors.Obsidian, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.ExtraBold) }
                }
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

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("فتح دفعة قماش جديدة بالورشة", fontWeight = FontWeight.ExtraBold) },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    "يتم نقل الأمتار من المخزون إلى «قيد الإنتاج بالورشة» دون إنشاء عبايات أو مستحقات خياطة حتى تستلم القطع.",
                    style = MaterialTheme.typography.bodySmall
                )
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    label = { Text("اسم الدفعة (مثلاً: دفعة رولو كريب أسود) *") },
                    modifier = Modifier.fillMaxWidth()
                )
                lines.forEachIndexed { idx, line ->
                    val chosen = fabrics.find { it.id == line.fabricId } ?: fabrics.first()
                    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text("قماش #${idx + 1}: ${chosen.name}", fontWeight = FontWeight.Bold)
                                if (lines.size > 1) {
                                    TextButton(onClick = { lines.removeAt(idx) }) { Text("حذف") }
                                }
                            }
                            Row(
                                modifier = Modifier.horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                fabrics.forEach { f ->
                                    FilterChip(
                                        selected = line.fabricId == f.id,
                                        onClick = { lines[idx] = line.copy(fabricId = f.id) },
                                        label = { Text("${f.name} (${formatCmAsMeters(f.availableCm)})") }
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
                OutlinedButton(
                    onClick = {
                        lines.add(DraftBatchFabricLine(id = nextId++, fabricId = fabrics.firstOrNull()?.id.orEmpty()))
                    },
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("+ إضافة رولو / نوع قماش آخر")
                }
                OutlinedTextField(
                    value = notes,
                    onValueChange = { notes = it },
                    label = { Text("ملاحظات (اختياري)") },
                    modifier = Modifier.fillMaxWidth()
                )
            }
        },
        confirmButton = {
            Button(
                enabled = !isSubmitting && valid,
                onClick = {
                    onConfirm(
                        OpenReadyMadeBatchRequest(
                            title = title.trim(),
                            fabrics = lines.map { BatchFabricInput(it.fabricId, it.cm!!.value) },
                            notes = notes.trim().ifBlank { null }
                        )
                    )
                }
            ) { Text("فتح الدفعة") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء") } }
    )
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

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("إضافة قماش للدفعة #${batch.batchNumber}") },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    fabrics.forEach { f ->
                        FilterChip(
                            selected = selectedFab?.id == f.id,
                            onClick = { selectedFab = f },
                            label = { Text("${f.name} (${formatCmAsMeters(f.availableCm)})") }
                        )
                    }
                }
                MetersInputField(value = metersRaw, onValueChange = { r, c -> metersRaw = r; cm = c }, showQuickPresets = true)
                OutlinedTextField(value = notes, onValueChange = { notes = it }, label = { Text("ملاحظة (اختياري)") }, modifier = Modifier.fillMaxWidth())
            }
        },
        confirmButton = {
            Button(
                enabled = !isSubmitting && selectedFab != null && cm != null,
                onClick = {
                    onConfirm(
                        AddBatchFabricRequest(
                            fabrics = listOf(BatchFabricInput(selectedFab!!.id, cm!!.value)),
                            notes = notes.trim().ifBlank { null }
                        )
                    )
                }
            ) { Text("إضافة") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء") } }
    )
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

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("تحويل قطعة جاهزة سريعة (بدون دفعة)") },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedTextField(value = title, onValueChange = { title = it }, label = { Text("اسم/موديل العباية *") }, modifier = Modifier.fillMaxWidth())
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    fabrics.forEach { f ->
                        FilterChip(
                            selected = fab?.id == f.id,
                            onClick = { fab = f },
                            label = { Text("${f.name} (${formatCmAsMeters(f.availableCm)})") }
                        )
                    }
                }
                MetersInputField(value = metersRaw, onValueChange = { r, c -> metersRaw = r; cm = c }, showQuickPresets = true)
                DzdAmountField(value = tailoringCost, onValueChange = { tailoringCost = it }, label = "تكلفة الخياطة (دج)")
                OutlinedTextField(value = sizeLabel, onValueChange = { sizeLabel = it }, label = { Text("المقاس (اختياري)") }, modifier = Modifier.fillMaxWidth())
                DzdAmountField(value = suggestedPrice, onValueChange = { suggestedPrice = it }, label = "سعر البيع المقترح (اختياري)")
            }
        },
        confirmButton = {
            Button(
                enabled = !isSubmitting && title.trim().length >= 2 && fab != null && cm != null,
                onClick = {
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
            ) { Text("تحويل للمخزون") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء") } }
    )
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

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("استلام قطع من دفعة #${batch.batchNumber}") },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text("القطع المستلمة تُضاف فوراً للمخزون وتظهر في تبويب «توزيع -> جاهز» وتبقى الدفعة مفتوحة.", style = MaterialTheme.typography.bodySmall)
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    activeFabrics.forEach { bf ->
                        FilterChip(
                            selected = selectedBf?.id == bf.id,
                            onClick = { selectedBf = bf },
                            label = { Text("${bf.fabricName} (${formatCmAsMeters(bf.remainingCm)})") }
                        )
                    }
                }
                OutlinedTextField(value = modelStyle, onValueChange = { modelStyle = it }, label = { Text("الفصالة / الموديل (كلوش، فراشة...) *") }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(value = title, onValueChange = { title = it }, label = { Text("الاسم الكامل للقطعة (اختياري)") }, modifier = Modifier.fillMaxWidth())
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = qtyStr, onValueChange = { qtyStr = it.filter(Char::isDigit) }, label = { Text("العدد *") }, modifier = Modifier.weight(1f))
                    OutlinedTextField(value = sizeLabel, onValueChange = { sizeLabel = it }, label = { Text("المقاس") }, modifier = Modifier.weight(1f))
                }
                MetersInputField(value = metersRaw, onValueChange = { r, c -> metersRaw = r; cm = c }, label = "أمتار القطعة الواحدة", showQuickPresets = true)
                DzdAmountField(value = tailorCostStr, onValueChange = { tailorCostStr = it }, label = "حق خياطة القطعة الواحدة (دج)")
                DzdAmountField(value = suggestedStr, onValueChange = { suggestedStr = it }, label = "سعر البيع المقترح (اختياري)")
                if (selectedBf != null && neededCm > selectedBf!!.remainingCm) {
                    Text(
                        "المطلوب (${formatCmAsMeters(neededCm)}) يتجاوز المتبقي (${formatCmAsMeters(selectedBf!!.remainingCm)})",
                        color = MyStoreColors.DangerRed,
                        style = MaterialTheme.typography.bodySmall
                    )
                }
            }
        },
        confirmButton = {
            Button(
                enabled = !isSubmitting && valid,
                onClick = {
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
            ) { Text("استلام للمخزون") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء") } }
    )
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

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("إغلاق دفعة #${batch.batchNumber} وتسوية التكلفة") },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    "أرجع الأمتار السليمة فقط للمخزون؛ يتم توزيع باقي تكلفة القماش المستهلك (مع الشوت الطبيعي) بدقة تامة على العبايات النهائية دون أي فرق محاسبي.",
                    style = MaterialTheme.typography.bodySmall
                )

                Text("1) القماش السليم المرتجع للمخزون:", fontWeight = FontWeight.Bold)
                batch.fabrics.forEach { bf ->
                    if (bf.remainingCm > 0L) {
                        OutlinedTextField(
                            value = returnInputs[bf.id].orEmpty(),
                            onValueChange = { returnInputs[bf.id] = it },
                            label = { Text("مرتجع من ${bf.fabricName} (المتبقي ${formatCmAsMeters(bf.remainingCm)}) — بالمتر") },
                            modifier = Modifier.fillMaxWidth()
                        )
                    }
                }

                HorizontalDivider()
                Text("2) العبايات النهائية المستلمة عند الإغلاق:", fontWeight = FontWeight.Bold)
                finalGroups.forEachIndexed { idx, g ->
                    val bf = batch.fabrics.find { it.id == g.batchFabricId } ?: batch.fabrics.first()
                    ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                                Text("موديل #${idx + 1} (${bf.fabricName})", fontWeight = FontWeight.Bold)
                                TextButton(onClick = { finalGroups.removeAt(idx) }) { Text("حذف") }
                            }
                            Row(
                                modifier = Modifier.horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                batch.fabrics.forEach { opt ->
                                    FilterChip(
                                        selected = g.batchFabricId == opt.id,
                                        onClick = { finalGroups[idx] = g.copy(batchFabricId = opt.id) },
                                        label = { Text(opt.fabricName) }
                                    )
                                }
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                OutlinedTextField(
                                    value = g.modelStyle,
                                    onValueChange = { finalGroups[idx] = g.copy(modelStyle = it) },
                                    label = { Text("الفصالة *") },
                                    modifier = Modifier.weight(1.4f)
                                )
                                OutlinedTextField(
                                    value = g.sizeLabel,
                                    onValueChange = { finalGroups[idx] = g.copy(sizeLabel = it) },
                                    label = { Text("المقاس") },
                                    modifier = Modifier.weight(0.9f)
                                )
                                OutlinedTextField(
                                    value = g.quantityRaw,
                                    onValueChange = { finalGroups[idx] = g.copy(quantityRaw = it.filter(Char::isDigit)) },
                                    label = { Text("العدد *") },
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
                OutlinedButton(
                    onClick = {
                        batch.fabrics.firstOrNull()?.let { bf ->
                            finalGroups.add(DraftCloseGroup(id = nextId++, batchFabricId = bf.id))
                        }
                    },
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("+ إضافة موديل / مقاس آخر")
                }

                OutlinedTextField(value = notes, onValueChange = { notes = it }, label = { Text("ملاحظات الإغلاق (اختياري)") }, modifier = Modifier.fillMaxWidth())
            }
        },
        confirmButton = {
            Button(
                enabled = !isSubmitting && returnsValid && groupsValid,
                onClick = {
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
            ) { Text("تأكيد الإغلاق والتسوية") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("إلغاء") } }
    )
}
