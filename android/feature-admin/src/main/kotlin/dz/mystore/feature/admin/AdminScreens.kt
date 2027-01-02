package dz.mystore.feature.admin

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Logout
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.*
import dz.mystore.core.ui.components.AdminGlassCard
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.components.MetersInputField
import dz.mystore.core.ui.components.OfflineBanner
import dz.mystore.core.ui.theme.MyStoreColors

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AdminRootScreen(
    adminName: String,
    isOnline: Boolean,
    viewModel: AdminViewModel,
    onSwitchToWorkerOps: () -> Unit,
    onLogout: () -> Unit
) {
    val state by viewModel.state.collectAsState()
    var activeTab by remember { mutableIntStateOf(0) }

    val glassBackdrop = Brush.verticalGradient(
        colors = listOf(MyStoreColors.AdminBgTop, MyStoreColors.AdminBgBottom, Color(0xFF0F172A))
    )

    Scaffold(
        containerColor = Color.Transparent,
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
                title = {
                    Column {
                        Text("لوحة تحكم المدير", fontWeight = FontWeight.ExtraBold, color = Color.White)
                        Text(adminName, style = MaterialTheme.typography.bodySmall, color = MyStoreColors.CyanAccent)
                    }
                },
                actions = {
                    TextButton(onClick = onSwitchToWorkerOps) {
                        Text("واجهة العمليات", color = MyStoreColors.GoldAccent)
                    }
                    IconButton(onClick = { viewModel.refreshAll() }) {
                        Icon(Icons.Default.Refresh, "تحديث", tint = Color.White)
                    }
                    IconButton(onClick = onLogout) {
                        Icon(Icons.AutoMirrored.Filled.Logout, "خروج", tint = MyStoreColors.RoseGlow)
                    }
                }
            )
        },
        bottomBar = {
            NavigationBar(containerColor = Color(0xFF0F172A)) {
                NavigationBarItem(
                    selected = activeTab == 0,
                    onClick = { activeTab = 0 },
                    icon = { Icon(Icons.Default.Dashboard, null) },
                    label = { Text("الأرباح") }
                )
                NavigationBarItem(
                    selected = activeTab == 1,
                    onClick = { activeTab = 1 },
                    icon = { Icon(Icons.Default.Inventory2, null) },
                    label = { Text("المخزون") }
                )
                NavigationBarItem(
                    selected = activeTab == 2,
                    onClick = { activeTab = 2 },
                    icon = {
                        BadgedBox(
                            badge = {
                                if (state.unallocatedWork.isNotEmpty()) {
                                    Badge { Text("${state.unallocatedWork.size}") }
                                }
                            }
                        ) {
                            Icon(Icons.Default.ContentCut, null)
                        }
                    },
                    label = { Text("الورشة") }
                )
                NavigationBarItem(
                    selected = activeTab == 3,
                    onClick = { activeTab = 3 },
                    icon = { Icon(Icons.Default.AccountBalance, null) },
                    label = { Text("الصندوق") }
                )
                NavigationBarItem(
                    selected = activeTab == 4,
                    onClick = { activeTab = 4 },
                    icon = { Icon(Icons.Default.ManageAccounts, null) },
                    label = { Text("الإدارة") }
                )
            }
        }
    ) { pad ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(glassBackdrop)
                .padding(pad)
        ) {
            Column(modifier = Modifier.fillMaxSize()) {
                OfflineBanner(isOnline = isOnline)
                Surface(
                    onClick = onSwitchToWorkerOps,
                    color = MyStoreColors.ChampagneGold.copy(alpha = 0.16f),
                    border = androidx.compose.foundation.BorderStroke(
                        1.dp,
                        MyStoreColors.ChampagneGold.copy(alpha = 0.55f)
                    ),
                    shape = androidx.compose.foundation.shape.RoundedCornerShape(14.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 6.dp)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.weight(1f)
                        ) {
                            Icon(
                                Icons.Default.Storefront,
                                contentDescription = null,
                                tint = MyStoreColors.GoldAccent,
                                modifier = Modifier.size(20.dp)
                            )
                            Text(
                                "وضع البيع والعمال — افتح واجهة العامل للاستقبال والطلبات",
                                color = Color.White,
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.Bold
                            )
                        }
                        Text(
                            "دخول ◄",
                            color = MyStoreColors.GoldAccent,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.ExtraBold
                        )
                    }
                }
                if (state.bannerMessage != null) {
                    Surface(
                        color = if (state.isError) MyStoreColors.RoseGlow else MyStoreColors.EmeraldGlow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(state.bannerMessage.orEmpty(), color = Color.White, modifier = Modifier.weight(1f))
                            TextButton(onClick = { viewModel.clearBanner() }) { Text("إغلاق", color = Color.White) }
                        }
                    }
                }
                if (state.isLoading) LinearProgressIndicator(modifier = Modifier.fillMaxWidth())

                when (activeTab) {
                    0 -> AdminDashboardTab(state = state, onSelectPeriod = { p, f, t -> viewModel.selectPeriod(p, f, t) })
                    1 -> AdminFabricsTab(
                        fabrics = state.fabrics,
                        isSubmitting = state.isSubmitting,
                        onCreate = { viewModel.createFabric(it) },
                        onCreateOpeningReadyMade = { viewModel.createOpeningReadyMade(it) },
                        onRestock = { id, r -> viewModel.restockFabric(id, r) },
                        onUpdateSalePrice = { id, p, reason -> viewModel.updateFabricSalePrice(id, p, reason) }
                    )
                    2 -> AdminAtelierTab(
                        state = state,
                        onCreateTailor = { viewModel.createTailor(it) },
                        onAllocateWork = { viewModel.allocateTailorWork(it) },
                        onBulkAllocateWork = { viewModel.bulkAllocateTailorWork(it) },
                        onOpenBatch = { viewModel.openReadyMadeBatch(it) },
                        onAddFabricToBatch = { id, r -> viewModel.addFabricToBatch(id, r) },
                        onReceiveFromBatch = { id, r -> viewModel.receiveFromBatch(id, r) },
                        onCloseBatch = { id, r -> viewModel.closeReadyMadeBatch(id, r) },
                        onProduceSingleReadyMade = { viewModel.produceSingleReadyMade(it) },
                        onOpenStatement = { viewModel.loadTailorStatement(it) },
                        onDismissStatement = { viewModel.clearTailorStatement() },
                        onGiveAdvance = { tid, amt, note -> viewModel.giveTailorAdvance(tid, amt, note) },
                        onAccrueSalary = { tid, m, ov, note -> viewModel.accrueMonthlySalary(tid, m, ov, note) },
                        onSettleTailor = { tid, amt, note -> viewModel.payoutTailor(amt, note, tid) }
                    )
                    3 -> AdminCashboxAndTailorsTab(
                        cashboxBalance = state.dashboard?.cashboxBalanceDzd ?: 0L,
                        tailors = state.tailors,
                        isSubmitting = state.isSubmitting,
                        onReconcile = { c, n -> viewModel.reconcileCashbox(c, n) },
                        onOpeningCashbox = { a, n -> viewModel.setOpeningCashbox(a, n) },
                        onOwnerDraw = { a, r -> viewModel.ownerDraw(a, r) },
                        onOwnerInject = { a, r -> viewModel.ownerInjection(a, r) },
                        onPayoutTailor = { a, n -> viewModel.payoutTailor(a, n) }
                    )
                    4 -> AdminSettingsUsersAuditTab(
                        settings = state.settings,
                        users = state.users,
                        auditLogs = state.auditLogs,
                        isSubmitting = state.isSubmitting,
                        onUpdateCut = { m, f, b, mc, me -> viewModel.updateTailoringCut(m, f, b, mc, me) },
                        onCreateUser = { u, fn, pw, role -> viewModel.createUser(u, fn, pw, role) },
                        onToggleUser = { id, act -> viewModel.toggleUserStatus(id, act) }
                    )
                }
            }
        }
    }
}

@Composable
private fun AdminDashboardTab(
    state: AdminUiState,
    onSelectPeriod: (String, String?, String?) -> Unit
) {
    val dash = state.dashboard
    var customFrom by remember { mutableStateOf(state.customFrom) }
    var customTo by remember { mutableStateOf(state.customTo) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Flexible Date Filters (Daily / Weekly / Monthly / Yearly / Custom)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            listOf(
                "daily" to "يومي",
                "weekly" to "أسبوعي",
                "monthly" to "شهري",
                "yearly" to "سنوي",
                "custom" to "فترة مخصصة"
            ).forEach { (code, label) ->
                FilterChip(
                    selected = state.selectedPeriod == code,
                    onClick = { onSelectPeriod(code, null, null) },
                    label = { Text(label) }
                )
            }
        }

        if (state.selectedPeriod == "custom") {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = customFrom,
                    onValueChange = { customFrom = it },
                    label = { Text("من YYYY-MM-DD") },
                    modifier = Modifier.weight(1f),
                    singleLine = true
                )
                OutlinedTextField(
                    value = customTo,
                    onValueChange = { customTo = it },
                    label = { Text("إلى YYYY-MM-DD") },
                    modifier = Modifier.weight(1f),
                    singleLine = true
                )
                Button(onClick = { onSelectPeriod("custom", customFrom.trim(), customTo.trim()) }) {
                    Text("تطبيق")
                }
            }
        }

        if (dash == null) {
            AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
                Text("جارٍ تحميل المؤشرات المالية الحقيقية...", color = Color.White)
            }
            return
        }

        // HERO CARD: True Accrual Net Profit (Is the shop truly profitable?)
        val profitable = dash.periodTrueNetProfitDzd >= 0L
        AdminGlassCard(
            modifier = Modifier.fillMaxWidth(),
            accentColor = if (profitable) MyStoreColors.EmeraldGlow else MyStoreColors.RoseGlow
        ) {
            Text(
                text = "الفائدة الصافية الحقيقية (${dash.fromDate} ➔ ${dash.toDate})",
                style = MaterialTheme.typography.labelLarge,
                color = Color(0xFFCBD5E1)
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = AlgerianMoneyFormatter.formatDzd(dash.periodTrueNetProfitDzd),
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.ExtraBold,
                color = if (profitable) MyStoreColors.EmeraldGlow else MyStoreColors.RoseGlow
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = if (profitable) "المحل يحقق ربحاً تشغيلياً حقيقياً بعد خصم التكاليف والمصاريف والتخفيضات"
                else "تنبيه: المحل في خسارة صافية خلال هذه الفترة",
                style = MaterialTheme.typography.bodySmall,
                color = Color(0xFFE2E8F0)
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = "توازن الميزانية: ${if (dash.balanceSheetDiscrepancyDzd == 0L) "متطابقة 100% (0 دج فارق) ✅" else "فارق ${dash.balanceSheetDiscrepancyDzd} دج ⚠️"}",
                style = MaterialTheme.typography.labelSmall,
                color = MyStoreColors.CyanAccent
            )
        }

        // KPI Grid — Cashbox, In/Out, Inventory, Ready-Made, Deposits, Debts, Tailors, Owner Draws
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiGlassTile("رصيد الصندوق (لاكاس)", AlgerianMoneyFormatter.formatDzd(dash.cashboxBalanceDzd), MyStoreColors.CyanAccent, Modifier.weight(1f))
            KpiGlassTile("الداخل / الخارج", "+${AlgerianMoneyFormatter.formatDzd(dash.periodCashInDzd)}\n-${AlgerianMoneyFormatter.formatDzd(dash.periodCashOutDzd)}", MyStoreColors.GoldAccent, Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiGlassTile("القماش المتبقي", "${formatCmAsMeters(dash.fabricRemainingCm)}\n${AlgerianMoneyFormatter.formatDzd(dash.fabricInventoryValueDzd)}", MyStoreColors.EmeraldGlow, Modifier.weight(1f))
            KpiGlassTile("القماش المستهلك", formatCmAsMeters(dash.periodFabricConsumedCm), MyStoreColors.CyanAccent, Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiGlassTile("العبايات الجاهزة", "${dash.readyMadeInStockCount} قطعة\n${AlgerianMoneyFormatter.formatDzd(dash.readyMadeInventoryValueDzd)}", MyStoreColors.GoldAccent, Modifier.weight(1f))
            KpiGlassTile("العربونات المفتوحة", AlgerianMoneyFormatter.formatDzd(dash.openDepositsLiabilityDzd), MyStoreColors.WarningAmber, Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiGlassTile("مجموع الكريدي (الديون)", AlgerianMoneyFormatter.formatDzd(dash.openCustomerDebtsDzd), MyStoreColors.RoseGlow, Modifier.weight(1f))
            KpiGlassTile("مستحقات الخياطة", AlgerianMoneyFormatter.formatDzd(dash.tailorPayableLiabilityDzd), MyStoreColors.CyanAccent, Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiGlassTile("سحوبات المدراء (لا تؤثر على الربح)", AlgerianMoneyFormatter.formatDzd(dash.periodOwnerDrawsDzd), MyStoreColors.GoldAccent, Modifier.weight(1f))
            KpiGlassTile("المصاريف التشغيلية", AlgerianMoneyFormatter.formatDzd(dash.periodOperatingExpensesDzd), MyStoreColors.RoseGlow, Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            KpiGlassTile("قماش قيد التفصيل", AlgerianMoneyFormatter.formatDzd(dash.wipFabricValueDzd), MyStoreColors.CyanAccent, Modifier.weight(1f))
            KpiGlassTile("قماش بالورشة (الجاهز)", AlgerianMoneyFormatter.formatDzd(dash.wipReadyMadeFabricValueDzd), MyStoreColors.GoldAccent, Modifier.weight(1f))
        }

        // Native 60 FPS Glassmorphism Bar Chart
        if (dash.dailyTrend.isNotEmpty()) {
            AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
                Text("حركة الصندوق والأرباح اليومية", fontWeight = FontWeight.Bold, color = Color.White)
                Spacer(Modifier.height(10.dp))
                DailyTrendGlassChart(points = dash.dailyTrend, modifier = Modifier.fillMaxWidth().height(150.dp))
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text("■ داخل", color = MyStoreColors.EmeraldGlow, style = MaterialTheme.typography.labelSmall)
                    Text("■ خارج", color = MyStoreColors.RoseGlow, style = MaterialTheme.typography.labelSmall)
                    Text("■ صافي الربح", color = MyStoreColors.CyanAccent, style = MaterialTheme.typography.labelSmall)
                }
            }
        }

        // Concessions by Worker (Fraud & Margin Protection)
        AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = MyStoreColors.RoseGlow) {
            Text("التخفيضات الممنوحة حسب كل عامل", fontWeight = FontWeight.Bold, color = Color.White)
            Spacer(Modifier.height(8.dp))
            if (dash.concessionsByWorker.isEmpty()) {
                Text("لا توجد تخفيضات مسجلة خلال هذه الفترة", color = Color(0xFF94A3B8))
            } else {
                dash.concessionsByWorker.forEach { w ->
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text("${w.fullName} (${w.concessionCount} عملية)", color = Color.White)
                        Text(
                            AlgerianMoneyFormatter.formatDzd(w.totalConcessionDzd),
                            color = MyStoreColors.RoseGlow,
                            fontWeight = FontWeight.Bold
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun KpiGlassTile(title: String, value: String, accent: Color, modifier: Modifier = Modifier) {
    AdminGlassCard(modifier = modifier, accentColor = accent) {
        Text(title, style = MaterialTheme.typography.labelMedium, color = Color(0xFFCBD5E1))
        Spacer(Modifier.height(6.dp))
        Text(value, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold, color = accent)
    }
}

@Composable
private fun DailyTrendGlassChart(points: List<DailyTrendPointDto>, modifier: Modifier = Modifier) {
    val visible = points.takeLast(10)
    val maxVal = visible.maxOf { maxOf(it.cashInDzd, it.cashOutDzd, kotlin.math.abs(it.netProfitDzd), 1L) }

    Canvas(modifier = modifier) {
        val groupWidth = size.width / visible.size.coerceAtLeast(1)
        val barWidth = (groupWidth * 0.22f).coerceAtMost(24f)
        visible.forEachIndexed { idx, p ->
            val baseX = idx * groupWidth + groupWidth * 0.15f
            val hIn = (p.cashInDzd.toFloat() / maxVal.toFloat()) * size.height
            val hOut = (p.cashOutDzd.toFloat() / maxVal.toFloat()) * size.height
            val hProf = (kotlin.math.abs(p.netProfitDzd).toFloat() / maxVal.toFloat()) * size.height

            drawRoundRect(
                color = MyStoreColors.EmeraldGlow,
                topLeft = Offset(baseX, size.height - hIn),
                size = Size(barWidth, hIn),
                cornerRadius = CornerRadius(6f, 6f)
            )
            drawRoundRect(
                color = MyStoreColors.RoseGlow,
                topLeft = Offset(baseX + barWidth + 4f, size.height - hOut),
                size = Size(barWidth, hOut),
                cornerRadius = CornerRadius(6f, 6f)
            )
            drawRoundRect(
                color = MyStoreColors.CyanAccent,
                topLeft = Offset(baseX + (barWidth + 4f) * 2f, size.height - hProf),
                size = Size(barWidth, hProf),
                cornerRadius = CornerRadius(6f, 6f)
            )
        }
    }
}

@Composable
private fun AdminFabricsTab(
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onCreate: (CreateFabricAdminRequest) -> Unit,
    onCreateOpeningReadyMade: (CreateOpeningReadyMadeRequest) -> Unit,
    onRestock: (String, RestockFabricAdminRequest) -> Unit,
    onUpdateSalePrice: (String, Long, String) -> Unit
) {
    var showCreate by remember { mutableStateOf(false) }
    var showOpeningRm by remember { mutableStateOf(false) }
    var restockTarget by remember { mutableStateOf<AdminFabricDto?>(null) }
    var priceTarget by remember { mutableStateOf<AdminFabricDto?>(null) }

    Column(modifier = Modifier.fillMaxSize().padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { showCreate = true }, modifier = Modifier.weight(1f).height(50.dp)) {
                Text("+ قماش جديد", fontWeight = FontWeight.Bold)
            }
            FilledTonalButton(onClick = { showOpeningRm = true }, modifier = Modifier.weight(1f).height(50.dp)) {
                Text("+ جاهز افتتاحي", fontWeight = FontWeight.Bold)
            }
        }
        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(fabrics, key = { it.id }) { fab ->
                AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
                    Text("${fab.name} ${fab.color?.let { "($it)" } ?: ""}", fontWeight = FontWeight.Bold, color = Color.White)
                    Text(
                        "شراء (MWAC): ${AlgerianMoneyFormatter.formatDzd(fab.purchasePricePerMeterDzd)}/م | بيع: ${AlgerianMoneyFormatter.formatDzd(fab.salePricePerMeterDzd)}/م",
                        color = MyStoreColors.CyanAccent,
                        style = MaterialTheme.typography.bodySmall
                    )
                    Text(
                        "المتوفر: ${formatCmAsMeters(fab.availableCm)} | القيمة الدفترية: ${AlgerianMoneyFormatter.formatDzd(fab.inventoryValueDzd)}",
                        color = Color(0xFFE2E8F0),
                        style = MaterialTheme.typography.bodySmall
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 8.dp)) {
                        OutlinedButton(onClick = { restockTarget = fab }) { Text("تموين") }
                        OutlinedButton(onClick = { priceTarget = fab }) { Text("تعديل سعر البيع") }
                    }
                }
            }
        }
    }

    if (showOpeningRm) {
        var title by remember { mutableStateOf("") }
        var costStr by remember { mutableStateOf("") }
        var qtyStr by remember { mutableStateOf("1") }
        var sellStr by remember { mutableStateOf("") }
        var sizeStr by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showOpeningRm = false },
            title = { Text("جرد أول يوم: عبايات جاهزة موجودة مسبقاً") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "لا يخصم قماشاً ولا يسجل ديناً على الخياطين — يُضاف مباشرة لمخزون الجاهز.",
                        style = MaterialTheme.typography.bodySmall
                    )
                    OutlinedTextField(value = title, onValueChange = { title = it }, label = { Text("اسم / موديل العباية *") })
                    DzdAmountField(value = costStr, onValueChange = { costStr = it }, label = "التكلفة الحقيقية للقطعة (دج) *")
                    OutlinedTextField(value = qtyStr, onValueChange = { qtyStr = it.filter(Char::isDigit) }, label = { Text("عدد القطع (الكمية) *") })
                    DzdAmountField(value = sellStr, onValueChange = { sellStr = it }, label = "سعر البيع المقترح (اختياري)")
                    OutlinedTextField(value = sizeStr, onValueChange = { sizeStr = it }, label = { Text("المقاس (اختياري)") })
                }
            },
            confirmButton = {
                val qty = qtyStr.toIntOrNull() ?: 0
                Button(
                    enabled = !isSubmitting && title.trim().length >= 2 && (costStr.toLongOrNull() ?: 0L) > 0L && qty in 1..200,
                    onClick = {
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
                ) { Text("حفظ الجرد") }
            },
            dismissButton = { TextButton(onClick = { showOpeningRm = false }) { Text("إلغاء") } }
        )
    }

    if (showCreate) {
        var name by remember { mutableStateOf("") }
        var buyStr by remember { mutableStateOf("") }
        var sellStr by remember { mutableStateOf("") }
        var initMeters by remember { mutableStateOf("0") }
        AlertDialog(
            onDismissRequest = { showCreate = false },
            title = { Text("إضافة قماش جديد (جرد أول يوم)") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = name, onValueChange = { name = it }, label = { Text("اسم القماش *") })
                    DzdAmountField(value = buyStr, onValueChange = { buyStr = it }, label = "سعر الشراء للمتر (دج)")
                    DzdAmountField(value = sellStr, onValueChange = { sellStr = it }, label = "سعر البيع للمتر (دج)")
                    OutlinedTextField(value = initMeters, onValueChange = { initMeters = it }, label = { Text("الرصيد الافتتاحي بالأمتار") })
                }
            },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && name.trim().length >= 2 && (buyStr.toLongOrNull() != null) && (sellStr.toLongOrNull() != null),
                    onClick = {
                        val cm = DzdMath.parseMetersToCm(initMeters)?.value?.toLong() ?: 0L
                        onCreate(CreateFabricAdminRequest(name.trim(), null, buyStr.toLong(), sellStr.toLong(), cm, false))
                        showCreate = false
                    }
                ) { Text("حفظ") }
            },
            dismissButton = { TextButton(onClick = { showCreate = false }) { Text("إلغاء") } }
        )
    }

    restockTarget?.let { fab ->
        var metersStr by remember { mutableStateOf("20") }
        var cm by remember { mutableStateOf<Centimeters?>(Centimeters(2000)) }
        var costStr by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { restockTarget = null },
            title = { Text("تموين قماش: ${fab.name}") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    MetersInputField(value = metersStr, onValueChange = { r, c -> metersStr = r; cm = c }, label = "الكمية المشتراة بالأمتار")
                    DzdAmountField(value = costStr, onValueChange = { costStr = it }, label = "التكلفة الإجمالية المدفوعة من الصندوق")
                }
            },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && cm != null && (costStr.toLongOrNull() ?: 0L) > 0L,
                    onClick = {
                        onRestock(fab.id, RestockFabricAdminRequest(cm!!.value, costStr.toLong()))
                        restockTarget = null
                    }
                ) { Text("تأكيد التموين") }
            },
            dismissButton = { TextButton(onClick = { restockTarget = null }) { Text("إلغاء") } }
        )
    }

    priceTarget?.let { fab ->
        var newSell by remember { mutableStateOf(fab.salePricePerMeterDzd.toString()) }
        var reason by remember { mutableStateOf("تحديث سعر السوق") }
        AlertDialog(
            onDismissRequest = { priceTarget = null },
            title = { Text("تعديل سعر بيع: ${fab.name}") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    DzdAmountField(value = newSell, onValueChange = { newSell = it }, label = "سعر البيع الجديد للمتر")
                    OutlinedTextField(value = reason, onValueChange = { reason = it }, label = { Text("السبب") })
                }
            },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && (newSell.toLongOrNull() ?: 0L) > 0L,
                    onClick = { onUpdateSalePrice(fab.id, newSell.toLong(), reason); priceTarget = null }
                ) { Text("حفظ") }
            },
            dismissButton = { TextButton(onClick = { priceTarget = null }) { Text("إلغاء") } }
        )
    }
}

@Composable
private fun AdminCashboxAndTailorsTab(
    cashboxBalance: Long,
    tailors: List<TailorBalanceDto>,
    isSubmitting: Boolean,
    onReconcile: (Long, String?) -> Unit,
    onOpeningCashbox: (Long, String?) -> Unit,
    onOwnerDraw: (Long, String) -> Unit,
    onOwnerInject: (Long, String) -> Unit,
    onPayoutTailor: (Long, String?) -> Unit
) {
    var countedStr by remember(cashboxBalance) { mutableStateOf(cashboxBalance.toString()) }
    var recNotes by remember { mutableStateOf("") }
    var drawAmt by remember { mutableStateOf("") }
    var drawReason by remember { mutableStateOf("") }
    var payoutAmt by remember { mutableStateOf("") }
    var showOpeningCash by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        if (cashboxBalance == 0L) {
            FilledTonalButton(onClick = { showOpeningCash = true }, modifier = Modifier.fillMaxWidth()) {
                Text("إدخال رصيد الصندوق الافتتاحي (أول يوم تشغيل)")
            }
        }
        AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = MyStoreColors.CyanAccent) {
            Text("جرد الصندوق اليومي (لاكاس)", fontWeight = FontWeight.Bold, color = Color.White)
            Text("الرصيد الدفتري المتوقع: ${AlgerianMoneyFormatter.formatDzd(cashboxBalance)}", color = MyStoreColors.CyanAccent)
            Spacer(Modifier.height(8.dp))
            DzdAmountField(value = countedStr, onValueChange = { countedStr = it }, label = "المبلغ النقدي الفعلي المجرود")
            OutlinedTextField(value = recNotes, onValueChange = { recNotes = it }, label = { Text("ملاحظة (إجبارية عند العجز أو الفائض)") }, modifier = Modifier.fillMaxWidth())
            Spacer(Modifier.height(8.dp))
            Button(
                enabled = !isSubmitting && countedStr.toLongOrNull() != null,
                onClick = { onReconcile(countedStr.toLong(), recNotes) },
                modifier = Modifier.fillMaxWidth()
            ) { Text("اعتماد الجرد اليومي") }
        }

        AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = MyStoreColors.GoldAccent) {
            Text("سحب شخصي / ضخ رأس مال للمدير", fontWeight = FontWeight.Bold, color = Color.White)
            Spacer(Modifier.height(8.dp))
            DzdAmountField(value = drawAmt, onValueChange = { drawAmt = it }, label = "المبلغ (دج)")
            OutlinedTextField(value = drawReason, onValueChange = { drawReason = it }, label = { Text("السبب (إجباري)") }, modifier = Modifier.fillMaxWidth())
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(
                    enabled = !isSubmitting && (drawAmt.toLongOrNull() ?: 0L) > 0L && drawReason.trim().length >= 3,
                    onClick = { onOwnerDraw(drawAmt.toLong(), drawReason.trim()); drawAmt = ""; drawReason = "" },
                    modifier = Modifier.weight(1f)
                ) { Text("سحب شخصي") }
                OutlinedButton(
                    enabled = !isSubmitting && (drawAmt.toLongOrNull() ?: 0L) > 0L && drawReason.trim().length >= 3,
                    onClick = { onOwnerInject(drawAmt.toLong(), drawReason.trim()); drawAmt = ""; drawReason = "" },
                    modifier = Modifier.weight(1f)
                ) { Text("ضخ رأس مال") }
            }
        }
        if (showOpeningCash) {
            var openAmt by remember { mutableStateOf("") }
            var openNote by remember { mutableStateOf("رصيد افتتاحي للصندوق") }
            AlertDialog(
                onDismissRequest = { showOpeningCash = false },
                title = { Text("رصيد الصندوق الافتتاحي") },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        DzdAmountField(value = openAmt, onValueChange = { openAmt = it }, label = "المبلغ الموجود حالياً في لاكاس (دج)")
                        OutlinedTextField(value = openNote, onValueChange = { openNote = it }, label = { Text("ملاحظة") })
                    }
                },
                confirmButton = {
                    Button(
                        enabled = !isSubmitting && (openAmt.toLongOrNull() ?: 0L) > 0L,
                        onClick = {
                            onOpeningCashbox(openAmt.toLong(), openNote.trim())
                            showOpeningCash = false
                        }
                    ) { Text("اعتماد") }
                },
                dismissButton = { TextButton(onClick = { showOpeningCash = false }) { Text("إلغاء") } }
            )
        }

        AdminGlassCard(modifier = Modifier.fillMaxWidth(), accentColor = MyStoreColors.EmeraldGlow) {
            Text("مستحقات الخياطة وصرفها", fontWeight = FontWeight.Bold, color = Color.White)
            tailors.forEach { t ->
                Text("${t.fullName}: المتبقي ${AlgerianMoneyFormatter.formatDzd(t.currentPayableDzd)}", color = MyStoreColors.EmeraldGlow)
            }
            Spacer(Modifier.height(8.dp))
            DzdAmountField(value = payoutAmt, onValueChange = { payoutAmt = it }, label = "مبلغ الصرف للخياطة من الصندوق")
            Spacer(Modifier.height(8.dp))
            Button(
                enabled = !isSubmitting && (payoutAmt.toLongOrNull() ?: 0L) > 0L,
                onClick = { onPayoutTailor(payoutAmt.toLong(), "صرف مستحقات خياطة"); payoutAmt = "" },
                modifier = Modifier.fillMaxWidth()
            ) { Text("صرف المستحقات") }
        }
    }
}

@Composable
private fun AdminSettingsUsersAuditTab(
    settings: ShopSettingsDto?,
    users: List<AdminUserDto>,
    auditLogs: List<AuditLogDto>,
    isSubmitting: Boolean,
    onUpdateCut: (TailoringShareMode, Long?, Int?, Int?, Long?) -> Unit,
    onCreateUser: (String, String, String, UserRole) -> Unit,
    onToggleUser: (String, Boolean) -> Unit
) {
    var cutMode by remember(settings) { mutableStateOf(settings?.tailoringOnlyShareMode ?: TailoringShareMode.FIXED_DZD) }
    var fixedStr by remember(settings) { mutableStateOf((settings?.tailoringOnlyShareFixedDzd ?: 1000L).toString()) }
    var pctStr by remember(settings) { mutableStateOf(((settings?.tailoringOnlyShareBps ?: 2000) / 100).toString()) }

    var newUsername by remember { mutableStateOf("") }
    var newFullName by remember { mutableStateOf("") }
    var newPassword by remember { mutableStateOf("") }
    var newRole by remember { mutableStateOf(UserRole.WORKER) }

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
            Text("إعدادات حصة المحل المخفية (الحالة 3 — خياطة فقط)", fontWeight = FontWeight.Bold, color = Color.White)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(vertical = 8.dp)) {
                FilterChip(selected = cutMode == TailoringShareMode.FIXED_DZD, onClick = { cutMode = TailoringShareMode.FIXED_DZD }, label = { Text("مبلغ ثابت (دج)") })
                FilterChip(selected = cutMode == TailoringShareMode.PERCENTAGE_BPS, onClick = { cutMode = TailoringShareMode.PERCENTAGE_BPS }, label = { Text("نسبة مئوية (%)") })
            }
            if (cutMode == TailoringShareMode.FIXED_DZD) {
                DzdAmountField(value = fixedStr, onValueChange = { fixedStr = it }, label = "حصة المحل الثابتة (مثلاً 1000 دج)")
            } else {
                OutlinedTextField(value = pctStr, onValueChange = { pctStr = it.filter { c -> c.isDigit() } }, label = { Text("النسبة المئوية % (مثلاً 20)") }, modifier = Modifier.fillMaxWidth())
            }
            Spacer(Modifier.height(8.dp))
            Button(
                enabled = !isSubmitting,
                onClick = {
                    val bps = ((pctStr.toIntOrNull() ?: 20) * 100).coerceIn(0, 10000)
                    onUpdateCut(cutMode, fixedStr.toLongOrNull(), bps, settings?.maxWorkerConcessionBps, settings?.maxWorkerExpenseDzd)
                },
                modifier = Modifier.fillMaxWidth()
            ) { Text("حفظ إعدادات الحالة 3") }
        }

        AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
            Text("إدارة حسابات العمال والمدراء", fontWeight = FontWeight.Bold, color = Color.White)
            users.forEach { u ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column {
                        Text("${u.fullName} (@${u.username})", color = Color.White, fontWeight = FontWeight.SemiBold)
                        Text("${u.role.name} — ${if (u.isActive) "نشط" else "موقوف"}", color = Color(0xFF94A3B8), style = MaterialTheme.typography.bodySmall)
                    }
                    OutlinedButton(onClick = { onToggleUser(u.id, !u.isActive) }) {
                        Text(if (u.isActive) "إيقاف فوري" else "تفعيل")
                    }
                }
            }
            HorizontalDivider(modifier = Modifier.padding(vertical = 8.dp))
            Text("إضافة حساب جديد", color = MyStoreColors.CyanAccent, fontWeight = FontWeight.Bold)
            OutlinedTextField(value = newUsername, onValueChange = { newUsername = it }, label = { Text("اسم المستخدم") }, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = newFullName, onValueChange = { newFullName = it }, label = { Text("الاسم الكامل") }, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = newPassword, onValueChange = { newPassword = it }, label = { Text("كلمة المرور (8 أحرف فأكثر)") }, modifier = Modifier.fillMaxWidth())
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(vertical = 6.dp)) {
                FilterChip(selected = newRole == UserRole.WORKER, onClick = { newRole = UserRole.WORKER }, label = { Text("عامل") })
                FilterChip(selected = newRole == UserRole.ADMIN, onClick = { newRole = UserRole.ADMIN }, label = { Text("مدير") })
            }
            Button(
                enabled = !isSubmitting && newUsername.trim().length >= 3 && newFullName.trim().length >= 2 && newPassword.length >= 8,
                onClick = {
                    onCreateUser(newUsername.trim(), newFullName.trim(), newPassword, newRole)
                    newUsername = ""; newFullName = ""; newPassword = ""
                },
                modifier = Modifier.fillMaxWidth()
            ) { Text("إنشاء الحساب") }
        }

        AdminGlassCard(modifier = Modifier.fillMaxWidth()) {
            Text("سجل التدقيق الشامل (Audit Trail)", fontWeight = FontWeight.Bold, color = Color.White)
            Spacer(Modifier.height(6.dp))
            auditLogs.take(20).forEach { log ->
                Text(
                    "• ${log.action} (${log.entityType}) — ${log.actorName ?: "النظام"}${log.reason?.let { " | $it" } ?: ""}",
                    color = Color(0xFFE2E8F0),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(vertical = 2.dp)
                )
            }
        }
    }
}
