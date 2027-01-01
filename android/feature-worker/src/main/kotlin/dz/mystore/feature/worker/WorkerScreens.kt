package dz.mystore.feature.worker

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Logout
import androidx.compose.material.icons.automirrored.filled.ReceiptLong
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.*
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.components.MetersInputField
import dz.mystore.core.ui.components.OfflineBanner
import dz.mystore.core.ui.theme.MyStoreColors

private data class QuickAction(val route: String, val label: String, val icon: ImageVector)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WorkerRootScreen(
    workerName: String,
    isOnline: Boolean,
    viewModel: WorkerViewModel,
    onLogout: () -> Unit
) {
    val navController = rememberNavController()
    val uiState by viewModel.state.collectAsState()

    Column(modifier = Modifier.fillMaxSize()) {
        OfflineBanner(isOnline = isOnline)

        if (uiState.bannerMessage != null) {
            Surface(
                color = if (uiState.isErrorBanner) MyStoreColors.DangerRed else MyStoreColors.SuccessEmerald,
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = uiState.bannerMessage.orEmpty(),
                        color = MaterialTheme.colorScheme.onPrimary,
                        modifier = Modifier.weight(1f)
                    )
                    TextButton(onClick = { viewModel.clearBanner() }) {
                        Text("إغلاق", color = MaterialTheme.colorScheme.onPrimary)
                    }
                }
            }
        }

        NavHost(navController = navController, startDestination = "home", modifier = Modifier.weight(1f)) {
            composable("home") {
                WorkerHomeScreen(
                    workerName = workerName,
                    isLoading = uiState.isLoading,
                    onRefresh = { viewModel.refreshAll() },
                    onNavigate = { navController.navigate(it) },
                    onLogout = onLogout
                )
            }
            composable("custom_order") {
                CustomOrderScreen(
                    fabrics = uiState.fabrics,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onSubmit = { req -> viewModel.submitCustomOrder(req) { navController.popBackStack() } }
                )
            }
            composable("tailoring_only") {
                TailoringOnlyScreen(
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onSubmit = { req -> viewModel.submitTailoringOnly(req) { navController.popBackStack() } }
                )
            }
            composable("bricole") {
                BricoleScreen(
                    fabrics = uiState.fabrics,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onSubmit = { req -> viewModel.submitBricole(req) { navController.popBackStack() } }
                )
            }
            composable("fabric_sale") {
                FabricSaleScreen(
                    fabrics = uiState.fabrics,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onSubmit = { req -> viewModel.submitFabricSale(req) { navController.popBackStack() } }
                )
            }
            composable("orders") {
                WorkerOrdersScreen(
                    orders = uiState.orders,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onMarkReady = { viewModel.markReadyForPickup(it) },
                    onAddDeposit = { id, amt -> viewModel.addDeposit(id, AddDepositRequest(amt)) {} },
                    onDeliver = { id, req -> viewModel.deliverOrder(id, req) {} },
                    onCancel = { id, req -> viewModel.cancelOrder(id, req) {} }
                )
            }
            composable("ready_made") {
                ReadyMadeWorkerScreen(
                    fabrics = uiState.fabrics,
                    abayas = uiState.readyMade,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onProduce = { req -> viewModel.produceReadyMade(req) {} },
                    onSell = { id, req -> viewModel.sellReadyMade(id, req) {} },
                    onReturn = { id, cond, reason -> viewModel.returnReadyMade(id, cond, reason) {} }
                )
            }
            composable("debts") {
                WorkerDebtsScreen(
                    debts = uiState.debts,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onRepay = { id, amt -> viewModel.repayDebt(id, RepayDebtRequest(amt)) {} }
                )
            }
            composable("expenses") {
                WorkerExpensesScreen(
                    expenses = uiState.expenses,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onCreate = { req -> viewModel.createExpense(req) {} }
                )
            }
            composable("tailor_advance") {
                WorkerTailorAdvanceScreen(
                    tailors = uiState.tailors,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onSubmit = { tid, amt, note ->
                        viewModel.giveTailorAdvance(tid, amt, note) { navController.popBackStack() }
                    }
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkerHomeScreen(
    workerName: String,
    isLoading: Boolean,
    onRefresh: () -> Unit,
    onNavigate: (String) -> Unit,
    onLogout: () -> Unit
) {
    val actions = remember {
        listOf(
            QuickAction("custom_order", "طلب تفصيل جديد", Icons.Default.AddShoppingCart),
            QuickAction("fabric_sale", "بيع قماش فقط", Icons.Default.PointOfSale),
            QuickAction("tailoring_only", "خياطة فقط (قماش الزبون)", Icons.Default.ContentCut),
            QuickAction("bricole", "بريكول وتعديلات", Icons.Default.Build),
            QuickAction("orders", "الطلبات والتسليم", Icons.Default.LocalShipping),
            QuickAction("ready_made", "العبايات الجاهزة", Icons.Default.Checkroom),
            QuickAction("debts", "الديون (الكريدي)", Icons.Default.AccountBalanceWallet),
            QuickAction("expenses", "مصروف يومي", Icons.AutoMirrored.Filled.ReceiptLong),
            QuickAction("tailor_advance", "سلفة لخياط", Icons.Default.Payments)
        )
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("مرحباً، $workerName", fontWeight = FontWeight.Bold) },
                actions = {
                    IconButton(onClick = onRefresh) { Icon(Icons.Default.Refresh, "تحديث") }
                    IconButton(onClick = onLogout) { Icon(Icons.AutoMirrored.Filled.Logout, "خروج") }
                }
            )
        }
    ) { pad ->
        Column(modifier = Modifier.padding(pad).padding(16.dp).fillMaxSize()) {
            if (isLoading) LinearProgressIndicator(modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp))
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.fillMaxSize()
            ) {
                items(actions) { act ->
                    ElevatedCard(
                        onClick = { onNavigate(act.route) },
                        modifier = Modifier.height(118.dp).fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.fillMaxSize().padding(14.dp),
                            verticalArrangement = Arrangement.Center,
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            Icon(act.icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(34.dp))
                            Spacer(Modifier.height(10.dp))
                            Text(act.label, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }
    }
}

private data class DraftAbayaLine(
    val fabric: WorkerFabricDto,
    val lengthCm: Centimeters,
    val tailoringDzd: Long,
    val description: String
) {
    val fabricSaleDzd: Long
        get() = DzdMath.calcFabricAmount(lengthCm, Dzd(fabric.salePricePerMeterDzd)).amount
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CustomOrderScreen(
    fabrics: List<WorkerFabricDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onSubmit: (CreateCustomOrderRequest) -> Unit
) {
    var customerName by remember { mutableStateOf("") }
    var customerPhone by remember { mutableStateOf("") }
    var depositStr by remember { mutableStateOf("0") }
    var notes by remember { mutableStateOf("") }
    val lines = remember { mutableStateListOf<DraftAbayaLine>() }

    // Draft line editor
    var selectedFabric by remember(fabrics) { mutableStateOf(fabrics.firstOrNull()) }
    var metersStr by remember { mutableStateOf("3.0") }
    var parsedCm by remember { mutableStateOf<Centimeters?>(Centimeters(300)) }
    var tailoringStr by remember { mutableStateOf("2000") }
    var itemDesc by remember { mutableStateOf("عباية تفصيل") }

    val fabricTotal = lines.sumOf { it.fabricSaleDzd }
    val tailoringTotal = lines.sumOf { it.tailoringDzd }
    val grandTotal = fabricTotal + tailoringTotal
    val deposit = depositStr.toLongOrNull() ?: 0L

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("طلب تفصيل جديد (متعدد العبايات)") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } }
            )
        }
    ) { pad ->
        Column(
            modifier = Modifier.padding(pad).padding(16.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            OutlinedTextField(value = customerName, onValueChange = { customerName = it }, label = { Text("اسم الزبون *") }, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = customerPhone, onValueChange = { customerPhone = it }, label = { Text("رقم الهاتف (اختياري)") }, modifier = Modifier.fillMaxWidth())

            HorizontalDivider()
            Text("إضافة عباية للطلب", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            if (fabrics.isEmpty()) {
                Text("لا توجد أقمشة متوفرة حالياً", color = MyStoreColors.DangerRed)
            } else {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    fabrics.take(4).forEach { fab ->
                        FilterChip(
                            selected = selectedFabric?.id == fab.id,
                            onClick = { selectedFabric = fab },
                            label = { Text("${fab.name} (${formatCmAsMeters(fab.availableCm)})") }
                        )
                    }
                }
            }
            OutlinedTextField(value = itemDesc, onValueChange = { itemDesc = it }, label = { Text("وصف العباية") }, modifier = Modifier.fillMaxWidth())
            MetersInputField(value = metersStr, onValueChange = { raw, cm -> metersStr = raw; parsedCm = cm })
            DzdAmountField(value = tailoringStr, onValueChange = { tailoringStr = it }, label = "سعر الخياطة (منفصل عن القماش)")
            OutlinedButton(
                enabled = selectedFabric != null && parsedCm != null && itemDesc.isNotBlank(),
                onClick = {
                    val f = selectedFabric ?: return@OutlinedButton
                    val cm = parsedCm ?: return@OutlinedButton
                    lines.add(DraftAbayaLine(f, cm, tailoringStr.toLongOrNull() ?: 0L, itemDesc.trim()))
                },
                modifier = Modifier.fillMaxWidth().height(52.dp)
            ) { Text("+ إضافة العباية إلى القائمة") }

            lines.forEachIndexed { idx, line ->
                ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier.padding(12.dp).fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("${idx + 1}. ${line.description} — ${line.fabric.name} (${line.lengthCm.toDisplayMeters()})", fontWeight = FontWeight.Bold)
                            Text("القماش: ${AlgerianMoneyFormatter.formatDzd(line.fabricSaleDzd)} | الخياطة: ${AlgerianMoneyFormatter.formatDzd(line.tailoringDzd)}")
                        }
                        IconButton(onClick = { lines.removeAt(idx) }) { Icon(Icons.Default.Delete, "حذف", tint = MyStoreColors.DangerRed) }
                    }
                }
            }

            if (lines.isNotEmpty()) {
                // Strict visual separation: Fabric total vs Tailoring total
                Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer)) {
                    Column(modifier = Modifier.padding(14.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text("إجمالي القماش وحده: ${AlgerianMoneyFormatter.formatDzd(fabricTotal)}", fontWeight = FontWeight.Bold)
                        Text("إجمالي الخياطة وحدها: ${AlgerianMoneyFormatter.formatDzd(tailoringTotal)}", fontWeight = FontWeight.Bold)
                        HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp))
                        Text("الإجمالي الكلي: ${AlgerianMoneyFormatter.formatDzd(grandTotal)}", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.ExtraBold)
                    }
                }
            }

            DzdAmountField(value = depositStr, onValueChange = { depositStr = it }, label = "العربون المقبوض الآن (دج)")
            OutlinedTextField(value = notes, onValueChange = { notes = it }, label = { Text("ملاحظات (اختياري)") }, modifier = Modifier.fillMaxWidth())

            Button(
                enabled = !isSubmitting && customerName.trim().length >= 2 && lines.isNotEmpty() && deposit <= grandTotal,
                onClick = {
                    onSubmit(
                        CreateCustomOrderRequest(
                            customerName = customerName.trim(),
                            customerPhone = customerPhone.trim().ifEmpty { null },
                            items = lines.map {
                                CustomOrderItemRequest(
                                    fabricId = it.fabric.id,
                                    lengthCm = it.lengthCm.value,
                                    tailoringPriceDzd = it.tailoringDzd,
                                    description = it.description
                                )
                            },
                            depositPaidDzd = deposit,
                            notes = notes.trim().ifEmpty { null }
                        )
                    )
                },
                modifier = Modifier.fillMaxWidth().height(56.dp)
            ) {
                Text(if (isSubmitting) "جارٍ الحفظ..." else "تأكيد وتسجيل الطلب", fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** Case 3 (TAILORING_ONLY): Single total input — ZERO trace of hidden shop cut! */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TailoringOnlyScreen(
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onSubmit: (CreateTailoringOnlyRequest) -> Unit
) {
    var customerName by remember { mutableStateOf("") }
    var phone by remember { mutableStateOf("") }
    var totalStr by remember { mutableStateOf("") }
    var depositStr by remember { mutableStateOf("0") }
    val total = totalStr.toLongOrNull() ?: 0L
    val deposit = depositStr.toLongOrNull() ?: 0L

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("خياطة فقط (قماش الزبون)") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } }
            )
        }
    ) { pad ->
        Column(modifier = Modifier.padding(pad).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(value = customerName, onValueChange = { customerName = it }, label = { Text("اسم الزبون *") }, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = phone, onValueChange = { phone = it }, label = { Text("رقم الهاتف") }, modifier = Modifier.fillMaxWidth())
            DzdAmountField(value = totalStr, onValueChange = { totalStr = it }, label = "المبلغ الإجمالي (دج) *")
            DzdAmountField(value = depositStr, onValueChange = { depositStr = it }, label = "العربون المقبوض الآن (دج)")
            Button(
                enabled = !isSubmitting && customerName.trim().length >= 2 && total > 0L && deposit <= total,
                onClick = {
                    onSubmit(
                        CreateTailoringOnlyRequest(
                            customerName = customerName.trim(),
                            customerPhone = phone.trim().ifEmpty { null },
                            totalAmountDzd = total,
                            depositPaidDzd = deposit
                        )
                    )
                },
                modifier = Modifier.fillMaxWidth().height(56.dp)
            ) { Text(if (isSubmitting) "جارٍ الحفظ..." else "تسجيل طلب الخياطة") }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BricoleScreen(
    fabrics: List<WorkerFabricDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onSubmit: (CreateBricoleRequest) -> Unit
) {
    var customerName by remember { mutableStateOf("") }
    var description by remember { mutableStateOf("") }
    var tailoringStr by remember { mutableStateOf("") }
    var useFabric by remember { mutableStateOf(false) }
    var selectedFabric by remember(fabrics) { mutableStateOf(fabrics.firstOrNull()) }
    var metersStr by remember { mutableStateOf("0.5") }
    var parsedCm by remember { mutableStateOf<Centimeters?>(Centimeters(50)) }
    var immediate by remember { mutableStateOf(true) }
    var depositStr by remember { mutableStateOf("0") }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("بريكول / تعديلات") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } }
            )
        }
    ) { pad ->
        Column(modifier = Modifier.padding(pad).padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(value = customerName, onValueChange = { customerName = it }, label = { Text("اسم الزبون *") }, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = description, onValueChange = { description = it }, label = { Text("وصف التعديل *") }, modifier = Modifier.fillMaxWidth())
            DzdAmountField(value = tailoringStr, onValueChange = { tailoringStr = it }, label = "تكلفة العمل / الخياطة (دج)")
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(checked = useFabric, onCheckedChange = { useFabric = it })
                Text("إضافة قطعة قماش (اختياري)")
            }
            if (useFabric && fabrics.isNotEmpty()) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    fabrics.take(4).forEach { fab ->
                        FilterChip(selected = selectedFabric?.id == fab.id, onClick = { selectedFabric = fab }, label = { Text(fab.name) })
                    }
                }
                MetersInputField(value = metersStr, onValueChange = { r, c -> metersStr = r; parsedCm = c })
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(checked = immediate, onCheckedChange = { immediate = it })
                Text("تسليم وقبض فوري الآن")
            }
            if (!immediate) {
                DzdAmountField(value = depositStr, onValueChange = { depositStr = it }, label = "العربون (دج)")
            }
            Button(
                enabled = !isSubmitting && customerName.trim().length >= 2 && description.trim().length >= 2 &&
                    ((tailoringStr.toLongOrNull() ?: 0L) > 0L || (useFabric && selectedFabric != null && parsedCm != null)),
                onClick = {
                    val fabItems = if (useFabric && selectedFabric != null && parsedCm != null) {
                        listOf(BricoleFabricRequest(selectedFabric!!.id, parsedCm!!.value))
                    } else emptyList()
                    onSubmit(
                        CreateBricoleRequest(
                            customerName = customerName.trim(),
                            description = description.trim(),
                            tailoringPriceDzd = tailoringStr.toLongOrNull() ?: 0L,
                            fabricItems = fabItems,
                            depositPaidDzd = if (immediate) 0L else (depositStr.toLongOrNull() ?: 0L),
                            deliveredImmediately = immediate
                        )
                    )
                },
                modifier = Modifier.fillMaxWidth().height(56.dp)
            ) { Text(if (isSubmitting) "جارٍ الحفظ..." else "تسجيل البريكول") }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun FabricSaleScreen(
    fabrics: List<WorkerFabricDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onSubmit: (CreateFabricSaleRequest) -> Unit
) {
    var selectedFabric by remember(fabrics) { mutableStateOf(fabrics.firstOrNull()) }
    var metersStr by remember { mutableStateOf("3.0") }
    var parsedCm by remember { mutableStateOf<Centimeters?>(Centimeters(300)) }
    var discountStr by remember { mutableStateOf("0") }
    var discountReason by remember { mutableStateOf("") }
    var customerName by remember { mutableStateOf("") }

    val gross = if (selectedFabric != null && parsedCm != null) {
        DzdMath.calcFabricAmount(parsedCm!!, Dzd(selectedFabric!!.salePricePerMeterDzd)).amount
    } else 0L
    val discount = (discountStr.toLongOrNull() ?: 0L).coerceAtMost(gross)
    val net = gross - discount

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("بيع قماش مباشر (بالمتر)") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } }
            )
        }
    ) { pad ->
        Column(modifier = Modifier.padding(pad).padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                fabrics.take(4).forEach { fab ->
                    FilterChip(
                        selected = selectedFabric?.id == fab.id,
                        onClick = { selectedFabric = fab },
                        label = { Text("${fab.name} (${AlgerianMoneyFormatter.formatDzd(fab.salePricePerMeterDzd)}/م)") }
                    )
                }
            }
            MetersInputField(value = metersStr, onValueChange = { r, c -> metersStr = r; parsedCm = c })
            Text("السعر المحسوب: ${AlgerianMoneyFormatter.formatDzd(gross)}", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            DzdAmountField(value = discountStr, onValueChange = { discountStr = it }, label = "تخفيض صريح (اختياري — يُسجل باسمك)")
            if (discount > 0L) {
                OutlinedTextField(value = discountReason, onValueChange = { discountReason = it }, label = { Text("سبب التخفيض (إجباري)") }, modifier = Modifier.fillMaxWidth())
            }
            OutlinedTextField(value = customerName, onValueChange = { customerName = it }, label = { Text("اسم الزبون (اختياري)") }, modifier = Modifier.fillMaxWidth())
            Text("الصافي المطلوب نقداً: ${AlgerianMoneyFormatter.formatDzd(net)}", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.ExtraBold, color = MaterialTheme.colorScheme.primary)
            Button(
                enabled = !isSubmitting && selectedFabric != null && parsedCm != null && gross > 0L && (discount == 0L || discountReason.trim().length >= 3),
                onClick = {
                    onSubmit(
                        CreateFabricSaleRequest(
                            customerName = customerName.trim().ifEmpty { null },
                            items = listOf(FabricSaleItemRequest(selectedFabric!!.id, parsedCm!!.value)),
                            discountDzd = discount,
                            discountReason = discountReason.trim().takeIf { discount > 0L },
                            cashPaidDzd = net,
                            debtCreatedDzd = 0L
                        )
                    )
                },
                modifier = Modifier.fillMaxWidth().height(56.dp)
            ) { Text(if (isSubmitting) "جارٍ الحفظ..." else "تأكيد البيع وإدخال الصندوق") }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkerOrdersScreen(
    orders: List<WorkerOrderDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onMarkReady: (String) -> Unit,
    onAddDeposit: (String, Long) -> Unit,
    onDeliver: (String, DeliverOrderRequest) -> Unit,
    onCancel: (String, CancelOrderRequest) -> Unit
) {
    var deliverTarget by remember { mutableStateOf<WorkerOrderDto?>(null) }
    var cancelTarget by remember { mutableStateOf<WorkerOrderDto?>(null) }
    var depositTarget by remember { mutableStateOf<WorkerOrderDto?>(null) }
    var extraDepStr by remember { mutableStateOf("") }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("الطلبات المفتوحة والتسليم") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } }
            )
        }
    ) { pad ->
        LazyColumn(modifier = Modifier.padding(pad).padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(orders, key = { it.id }) { ord ->
                ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text("#${ord.orderNumber} — ${ord.customerName}", fontWeight = FontWeight.Bold)
                            AssistChip(onClick = {}, label = { Text(ord.status.name) })
                        }
                        Text("الإجمالي: ${AlgerianMoneyFormatter.formatDzd(ord.totalAmountDzd)} | العربون: ${AlgerianMoneyFormatter.formatDzd(ord.depositPaidDzd)} | المتبقي: ${AlgerianMoneyFormatter.formatDzd(ord.remainingBeforeDeliveryDzd)}")
                        if (ord.status == OrderStatus.IN_PROGRESS || ord.status == OrderStatus.READY_FOR_PICKUP) {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                if (ord.status == OrderStatus.IN_PROGRESS) {
                                    OutlinedButton(onClick = { onMarkReady(ord.id) }) { Text("جاهز") }
                                }
                                OutlinedButton(onClick = { depositTarget = ord; extraDepStr = "" }) { Text("+ عربون") }
                                Button(onClick = { deliverTarget = ord }) { Text("تسليم") }
                                TextButton(onClick = { cancelTarget = ord }) { Text("إلغاء", color = MyStoreColors.DangerRed) }
                            }
                        }
                    }
                }
            }
        }
    }

    deliverTarget?.let { ord ->
        DeliverySettlementDialog(
            order = ord,
            isSubmitting = isSubmitting,
            onDismiss = { deliverTarget = null },
            onConfirm = { req -> onDeliver(ord.id, req); deliverTarget = null }
        )
    }
    cancelTarget?.let { ord ->
        OrderCancellationDialog(
            order = ord,
            isSubmitting = isSubmitting,
            onDismiss = { cancelTarget = null },
            onConfirm = { req -> onCancel(ord.id, req); cancelTarget = null }
        )
    }
    depositTarget?.let { ord ->
        AlertDialog(
            onDismissRequest = { depositTarget = null },
            title = { Text("إضافة دفعة عربون للطلب #${ord.orderNumber}") },
            text = { DzdAmountField(value = extraDepStr, onValueChange = { extraDepStr = it }, label = "مبلغ الدفعة الإضافية") },
            confirmButton = {
                Button(
                    enabled = (extraDepStr.toLongOrNull() ?: 0L) > 0L,
                    onClick = { onAddDeposit(ord.id, extraDepStr.toLong()); depositTarget = null }
                ) { Text("تأكيد") }
            },
            dismissButton = { TextButton(onClick = { depositTarget = null }) { Text("إلغاء") } }
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ReadyMadeWorkerScreen(
    fabrics: List<WorkerFabricDto>,
    abayas: List<WorkerReadyMadeDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onProduce: (ProduceReadyMadeRequest) -> Unit,
    onSell: (String, SellReadyMadeRequest) -> Unit,
    onReturn: (String, ReadyMadeStatus, String) -> Unit
) {
    var showProduce by remember { mutableStateOf(false) }
    var sellTarget by remember { mutableStateOf<WorkerReadyMadeDto?>(null) }
    var returnTarget by remember { mutableStateOf<WorkerReadyMadeDto?>(null) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("العبايات الجاهزة") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } },
                actions = { TextButton(onClick = { showProduce = true }) { Text("+ تحويل من القماش") } }
            )
        }
    ) { pad ->
        LazyColumn(modifier = Modifier.padding(pad).padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(abayas, key = { it.id }) { ab ->
                ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                    Row(modifier = Modifier.padding(14.dp).fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(ab.title, fontWeight = FontWeight.Bold)
                            val lenText = ab.fabricLengthCm?.let { " (${formatCmAsMeters(it.toLong())})" }.orEmpty()
                            Text("${ab.fabricName}$lenText — ${ab.status.name}")
                        }
                        when (ab.status) {
                            ReadyMadeStatus.IN_STOCK -> Button(onClick = { sellTarget = ab }) { Text("بيع") }
                            ReadyMadeStatus.SOLD -> OutlinedButton(onClick = { returnTarget = ab }) { Text("إرجاع") }
                            ReadyMadeStatus.DAMAGED -> Text("تالفة", color = MyStoreColors.DangerRed)
                        }
                    }
                }
            }
        }
    }

    if (showProduce && fabrics.isNotEmpty()) {
        var title by remember { mutableStateOf("") }
        var fab by remember { mutableStateOf(fabrics.first()) }
        var metersStr by remember { mutableStateOf("3.0") }
        var cm by remember { mutableStateOf<Centimeters?>(Centimeters(300)) }
        var tailorCost by remember { mutableStateOf("2000") }
        AlertDialog(
            onDismissRequest = { showProduce = false },
            title = { Text("تحويل قماش إلى عباية جاهزة") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = title, onValueChange = { title = it }, label = { Text("اسم/موديل العباية *") })
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        fabrics.take(3).forEach { f ->
                            FilterChip(selected = fab.id == f.id, onClick = { fab = f }, label = { Text(f.name) })
                        }
                    }
                    MetersInputField(value = metersStr, onValueChange = { r, c -> metersStr = r; cm = c })
                    DzdAmountField(value = tailorCost, onValueChange = { tailorCost = it }, label = "تكلفة الخياطة (دج)")
                }
            },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && title.trim().length >= 2 && cm != null,
                    onClick = {
                        onProduce(ProduceReadyMadeRequest(fab.id, cm!!.value, tailorCost.toLongOrNull() ?: 0L, title.trim()))
                        showProduce = false
                    }
                ) { Text("تحويل للمخزون") }
            },
            dismissButton = { TextButton(onClick = { showProduce = false }) { Text("إلغاء") } }
        )
    }

    sellTarget?.let { ab ->
        var priceStr by remember { mutableStateOf((ab.suggestedSalePriceDzd ?: 6000L).toString()) }
        AlertDialog(
            onDismissRequest = { sellTarget = null },
            title = { Text("بيع العباية: ${ab.title}") },
            text = { DzdAmountField(value = priceStr, onValueChange = { priceStr = it }, label = "السعر المتفق عليه (نقداً)") },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && (priceStr.toLongOrNull() ?: 0L) > 0L,
                    onClick = {
                        val p = priceStr.toLong()
                        onSell(ab.id, SellReadyMadeRequest(agreedSalePriceDzd = p, cashPaidDzd = p))
                        sellTarget = null
                    }
                ) { Text("تأكيد البيع") }
            },
            dismissButton = { TextButton(onClick = { sellTarget = null }) { Text("إلغاء") } }
        )
    }

    returnTarget?.let { ab ->
        var reason by remember { mutableStateOf("") }
        var damaged by remember { mutableStateOf(false) }
        AlertDialog(
            onDismissRequest = { returnTarget = null },
            title = { Text("إرجاع العباية: ${ab.title}") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = reason, onValueChange = { reason = it }, label = { Text("سبب الإرجاع (إجباري)") })
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(checked = damaged, onCheckedChange = { damaged = it })
                        Text("القطعة تالفة لا تصلح لإعادة البيع")
                    }
                }
            },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && reason.trim().length >= 3,
                    onClick = {
                        onReturn(ab.id, if (damaged) ReadyMadeStatus.DAMAGED else ReadyMadeStatus.IN_STOCK, reason.trim())
                        returnTarget = null
                    }
                ) { Text("تأكيد الإرجاع") }
            },
            dismissButton = { TextButton(onClick = { returnTarget = null }) { Text("إلغاء") } }
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkerDebtsScreen(
    debts: List<CustomerDebtDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onRepay: (String, Long) -> Unit
) {
    var repayTarget by remember { mutableStateOf<CustomerDebtDto?>(null) }
    var paidStr by remember { mutableStateOf("") }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("الديون (الكريدي)") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } }
            )
        }
    ) { pad ->
        LazyColumn(modifier = Modifier.padding(pad).padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(debts.filter { it.status == DebtStatus.OPEN || it.status == DebtStatus.PARTIALLY_PAID }, key = { it.id }) { d ->
                ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                    Row(modifier = Modifier.padding(14.dp).fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(d.customerName, fontWeight = FontWeight.Bold)
                            Text("المتبقي: ${AlgerianMoneyFormatter.formatDzd(d.remainingAmountDzd)} من ${AlgerianMoneyFormatter.formatDzd(d.originalAmountDzd)}")
                        }
                        Button(onClick = { repayTarget = d; paidStr = d.remainingAmountDzd.toString() }) { Text("تسديد") }
                    }
                }
            }
        }
    }

    repayTarget?.let { d ->
        AlertDialog(
            onDismissRequest = { repayTarget = null },
            title = { Text("تسديد دين: ${d.customerName}") },
            text = { DzdAmountField(value = paidStr, onValueChange = { paidStr = it }, label = "المبلغ المقبوض") },
            confirmButton = {
                val p = paidStr.toLongOrNull() ?: 0L
                Button(
                    enabled = !isSubmitting && p in 1L..d.remainingAmountDzd,
                    onClick = { onRepay(d.id, p); repayTarget = null }
                ) { Text("تأكيد السداد") }
            },
            dismissButton = { TextButton(onClick = { repayTarget = null }) { Text("إلغاء") } }
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkerExpensesScreen(
    expenses: List<ExpenseDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onCreate: (CreateExpenseRequest) -> Unit
) {
    var category by remember { mutableStateOf(ExpenseCategory.SUPPLIES_THREAD_BUTTONS) }
    var amountStr by remember { mutableStateOf("") }
    var desc by remember { mutableStateOf("") }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("تسجيل مصروف يومي") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع") } }
            )
        }
    ) { pad ->
        Column(modifier = Modifier.padding(pad).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(
                    ExpenseCategory.SUPPLIES_THREAD_BUTTONS,
                    ExpenseCategory.TRANSPORT,
                    ExpenseCategory.MAINTENANCE,
                    ExpenseCategory.OTHER
                ).forEach { cat ->
                    FilterChip(selected = category == cat, onClick = { category = cat }, label = { Text(cat.labelAr) })
                }
            }
            DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "قيمة المصروف (دج) *")
            OutlinedTextField(value = desc, onValueChange = { desc = it }, label = { Text("البيان / السبب *") }, modifier = Modifier.fillMaxWidth())
            Button(
                enabled = !isSubmitting && (amountStr.toLongOrNull() ?: 0L) > 0L && desc.trim().length >= 3,
                onClick = {
                    onCreate(CreateExpenseRequest(category, amountStr.toLong(), desc.trim()))
                    amountStr = ""
                    desc = ""
                },
                modifier = Modifier.fillMaxWidth().height(54.dp)
            ) { Text(if (isSubmitting) "جارٍ الحفظ..." else "تسجيل المصروف من الصندوق") }

            HorizontalDivider(modifier = Modifier.padding(vertical = 8.dp))
            Text("مصاريفك المسجلة", fontWeight = FontWeight.Bold)
            LazyColumn(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                items(expenses, key = { it.id }) { e ->
                    ListItem(
                        headlineContent = { Text(e.description) },
                        supportingContent = { Text("${e.category.labelAr} — ${e.expenseDate}") },
                        trailingContent = { Text(AlgerianMoneyFormatter.formatDzd(e.amountDzd), fontWeight = FontWeight.Bold) }
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WorkerTailorAdvanceScreen(
    tailors: List<WorkerTailorDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onSubmit: (String, Long, String?) -> Unit
) {
    var selectedTailorId by remember(tailors) { mutableStateOf(tailors.firstOrNull()?.id.orEmpty()) }
    var amountStr by remember { mutableStateOf("") }
    var notes by remember { mutableStateOf("") }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("تسبيق / سلفة لخياط") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "رجوع")
                    }
                }
            )
        }
    ) { pad ->
        Column(
            modifier = Modifier
                .padding(pad)
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            if (tailors.isEmpty()) {
                ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "لم يتم تسجيل خياطين بعد من طرف المدير.",
                        modifier = Modifier.padding(16.dp)
                    )
                }
            } else {
                Text("اختر الخياط:", fontWeight = FontWeight.Bold)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    tailors.chunked(2).forEach { pair ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            pair.forEach { t ->
                                FilterChip(
                                    selected = selectedTailorId == t.id,
                                    onClick = { selectedTailorId = t.id },
                                    label = { Text(t.fullName, maxLines = 1) },
                                    modifier = Modifier.weight(1f)
                                )
                            }
                            if (pair.size == 1) Spacer(Modifier.weight(1f))
                        }
                    }
                }

                DzdAmountField(
                    value = amountStr,
                    onValueChange = { amountStr = it },
                    label = "مبلغ السلفة من الصندوق (دج) *"
                )
                OutlinedTextField(
                    value = notes,
                    onValueChange = { notes = it },
                    label = { Text("ملاحظة (اختياري — مثلاً: مواصلات / سلفة أسبوع)") },
                    modifier = Modifier.fillMaxWidth()
                )
                Button(
                    enabled = !isSubmitting && selectedTailorId.isNotBlank() && (amountStr.toLongOrNull() ?: 0L) > 0L,
                    onClick = { onSubmit(selectedTailorId, amountStr.toLong(), notes.trim().ifBlank { null }) },
                    modifier = Modifier.fillMaxWidth().height(54.dp)
                ) {
                    Text(if (isSubmitting) "جارٍ الحفظ..." else "تأكيد صرف السلفة من الصندوق")
                }
            }
        }
    }
}
