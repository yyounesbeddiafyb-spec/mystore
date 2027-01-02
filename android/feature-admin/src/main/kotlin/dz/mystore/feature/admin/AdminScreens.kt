package dz.mystore.feature.admin

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.*
import dz.mystore.core.ui.components.DzdAmountField
import dz.mystore.core.ui.components.MetersInputField
import dz.mystore.core.ui.components.OfflineBanner
import dz.mystore.core.ui.theme.MyStoreColors
import kotlin.math.abs

private data class AdminNavItem(
    val label: String,
    val headerTitle: String,
    val icon: ImageVector
)

private val ADMIN_NAV_ITEMS = listOf(
    AdminNavItem("الأرباح", "لوحة الأرباح", Icons.Rounded.Insights),
    AdminNavItem("المخزون", "مخزون الأقمشة", Icons.Rounded.Inventory2),
    AdminNavItem("الورشة", "ورشة الخياطة والجاهز", Icons.Rounded.ContentCut),
    AdminNavItem("الصندوق", "الصندوق والسيولة", Icons.Rounded.AccountBalanceWallet),
    AdminNavItem("الإدارة", "الإعدادات والفريق", Icons.Rounded.AdminPanelSettings)
)

@Composable
fun AdminRootScreen(
    adminName: String,
    isOnline: Boolean,
    viewModel: AdminViewModel,
    onSwitchToWorkerOps: () -> Unit,
    onLogout: () -> Unit,
    logoResId: Int? = null
) {
    val state by viewModel.state.collectAsState()
    var activeTab by remember { mutableIntStateOf(0) }
    val currentNav = ADMIN_NAV_ITEMS[activeTab]

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MyStoreColors.AdminCanvas)
    ) {
        // Subtle ambient Champagne Gold executive glow behind header
        Canvas(modifier = Modifier.fillMaxWidth().height(260.dp)) {
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        MyStoreColors.AdminGold.copy(alpha = 0.14f),
                        Color.Transparent
                    ),
                    center = Offset(size.width * 0.85f, 0f),
                    radius = size.width * 0.72f
                ),
                center = Offset(size.width * 0.85f, 0f),
                radius = size.width * 0.72f
            )
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        MyStoreColors.AdminEmerald.copy(alpha = 0.08f),
                        Color.Transparent
                    ),
                    center = Offset(size.width * 0.1f, size.height * 0.2f),
                    radius = size.width * 0.55f
                ),
                center = Offset(size.width * 0.1f, size.height * 0.2f),
                radius = size.width * 0.55f
            )
        }

        Scaffold(
            containerColor = Color.Transparent,
            topBar = {
                AdminExecutiveHeader(
                    title = currentNav.headerTitle,
                    adminName = adminName,
                    logoResId = logoResId,
                    isRefreshing = state.isLoading,
                    onSwitchToWorkerOps = onSwitchToWorkerOps,
                    onRefresh = { viewModel.refreshAll() },
                    onLogout = onLogout
                )
            },
            bottomBar = {
                AdminFloatingDock(
                    activeTab = activeTab,
                    workshopBadge = state.unallocatedWork.size,
                    onSelectTab = { activeTab = it }
                )
            }
        ) { pad ->
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(pad)
            ) {
                OfflineBanner(isOnline = isOnline)

                AnimatedVisibility(
                    visible = state.bannerMessage != null,
                    enter = fadeIn(),
                    exit = fadeOut()
                ) {
                    val accent = if (state.isError) MyStoreColors.AdminRose else MyStoreColors.AdminEmerald
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = if (state.isError) Color(0xFF2B1119) else Color(0xFF0D261F),
                        border = BorderStroke(1.dp, accent.copy(alpha = 0.45f)),
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 6.dp)
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Icon(
                                imageVector = if (state.isError) Icons.Rounded.ErrorOutline else Icons.Rounded.CheckCircle,
                                contentDescription = null,
                                tint = accent,
                                modifier = Modifier.size(20.dp)
                            )
                            Text(
                                text = state.bannerMessage.orEmpty(),
                                color = MyStoreColors.AdminTextPrimary,
                                style = MaterialTheme.typography.bodySmall,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.weight(1f)
                            )
                            IconButton(
                                onClick = { viewModel.clearBanner() },
                                modifier = Modifier.size(28.dp)
                            ) {
                                Icon(
                                    Icons.Rounded.Close,
                                    contentDescription = "إغلاق",
                                    tint = MyStoreColors.AdminTextSecondary,
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                        }
                    }
                }

                if (state.isLoading) {
                    LinearProgressIndicator(
                        color = MyStoreColors.AdminGold,
                        trackColor = MyStoreColors.AdminSurfaceSubtle,
                        modifier = Modifier.fillMaxWidth().height(2.dp)
                    )
                }

                Box(modifier = Modifier.fillMaxSize()) {
                    when (activeTab) {
                        0 -> AdminDashboardTab(
                            state = state,
                            onSelectPeriod = { p, f, t -> viewModel.selectPeriod(p, f, t) }
                        )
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
                        3 -> AdminCashboxTab(
                            cashboxBalance = state.dashboard?.cashboxBalanceDzd ?: 0L,
                            tailors = state.tailors,
                            isSubmitting = state.isSubmitting,
                            onReconcile = { c, n -> viewModel.reconcileCashbox(c, n) },
                            onOpeningCashbox = { a, n -> viewModel.setOpeningCashbox(a, n) },
                            onOwnerDraw = { a, r -> viewModel.ownerDraw(a, r) },
                            onOwnerInject = { a, r -> viewModel.ownerInjection(a, r) },
                            onPayoutTailor = { a, n, tid -> viewModel.payoutTailor(a, n, tid) }
                        )
                        4 -> AdminManagementTab(
                            settings = state.settings,
                            users = state.users,
                            auditLogs = state.auditLogs,
                            isSubmitting = state.isSubmitting,
                            onUpdateCut = { m, f, b, mc, me, ma ->
                                viewModel.updateTailoringCut(m, f, b, mc, me, ma)
                            },
                            onCreateUser = { u, fn, pw, role -> viewModel.createUser(u, fn, pw, role) },
                            onToggleUser = { id, act -> viewModel.toggleUserStatus(id, act) }
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun AdminExecutiveHeader(
    title: String,
    adminName: String,
    logoResId: Int?,
    isRefreshing: Boolean,
    onSwitchToWorkerOps: () -> Unit,
    onRefresh: () -> Unit,
    onLogout: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            // Gold-ringed Elfakher brand mark
            Surface(
                shape = CircleShape,
                color = MyStoreColors.AdminSurfaceElevated,
                border = BorderStroke(1.5.dp, MyStoreColors.AdminGold.copy(alpha = 0.72f)),
                modifier = Modifier.size(44.dp)
            ) {
                Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(4.dp)) {
                    if (logoResId != null) {
                        Image(
                            painter = painterResource(id = logoResId),
                            contentDescription = "الفاخر",
                            modifier = Modifier.fillMaxSize().clip(CircleShape)
                        )
                    } else {
                        Icon(
                            Icons.Rounded.Diamond,
                            contentDescription = "الفاخر",
                            tint = MyStoreColors.AdminGold,
                            modifier = Modifier.size(22.dp)
                        )
                    }
                }
            }

            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    color = MyStoreColors.AdminTextPrimary,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Black,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = "المدير • $adminName",
                    color = MyStoreColors.AdminGold,
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            // Single sleek gold pill button to switch to Worker/POS ops mode
            Surface(
                shape = RoundedCornerShape(50),
                color = MyStoreColors.AdminGoldSoft,
                border = BorderStroke(1.dp, MyStoreColors.AdminGold.copy(alpha = 0.55f)),
                modifier = Modifier
                    .clip(RoundedCornerShape(50))
                    .clickable(onClick = onSwitchToWorkerOps)
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Icon(
                        Icons.Rounded.Storefront,
                        contentDescription = null,
                        tint = MyStoreColors.AdminGold,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(
                        text = "البيع",
                        color = MyStoreColors.AdminGold,
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.ExtraBold
                    )
                }
            }

            Surface(
                shape = CircleShape,
                color = MyStoreColors.AdminSurfaceElevated,
                border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
                modifier = Modifier
                    .size(38.dp)
                    .clip(CircleShape)
                    .clickable(enabled = !isRefreshing, onClick = onRefresh)
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        Icons.Rounded.Refresh,
                        contentDescription = "تحديث",
                        tint = MyStoreColors.AdminTextPrimary,
                        modifier = Modifier.size(19.dp)
                    )
                }
            }

            Surface(
                shape = CircleShape,
                color = MyStoreColors.AdminRoseSoft,
                border = BorderStroke(1.dp, MyStoreColors.AdminRose.copy(alpha = 0.32f)),
                modifier = Modifier
                    .size(38.dp)
                    .clip(CircleShape)
                    .clickable(onClick = onLogout)
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        Icons.AutoMirrored.Rounded.Logout,
                        contentDescription = "خروج",
                        tint = MyStoreColors.AdminRose,
                        modifier = Modifier.size(18.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun AdminFloatingDock(
    activeTab: Int,
    workshopBadge: Int,
    onSelectTab: (Int) -> Unit
) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = 14.dp, vertical = 10.dp)
    ) {
        Surface(
            shape = RoundedCornerShape(26.dp),
            color = MyStoreColors.AdminSurface,
            border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
            shadowElevation = 14.dp,
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 6.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                ADMIN_NAV_ITEMS.forEachIndexed { idx, item ->
                    val selected = idx == activeTab
                    val tint = if (selected) MyStoreColors.AdminGold else MyStoreColors.AdminTextSecondary
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(18.dp))
                            .background(if (selected) MyStoreColors.AdminGoldSoft else Color.Transparent)
                            .clickable { onSelectTab(idx) }
                            .padding(vertical = 8.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(3.dp)
                        ) {
                            Box {
                                Icon(
                                    imageVector = item.icon,
                                    contentDescription = item.label,
                                    tint = tint,
                                    modifier = Modifier.size(22.dp)
                                )
                                if (idx == 2 && workshopBadge > 0) {
                                    Surface(
                                        shape = CircleShape,
                                        color = MyStoreColors.AdminGold,
                                        modifier = Modifier
                                            .align(Alignment.TopEnd)
                                            .offset(x = 8.dp, y = (-5).dp)
                                            .defaultMinSize(minWidth = 17.dp, minHeight = 17.dp)
                                    ) {
                                        Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 4.dp)) {
                                            Text(
                                                text = if (workshopBadge > 99) "99+" else "$workshopBadge",
                                                color = Color(0xFF171104),
                                                style = MaterialTheme.typography.labelSmall,
                                                fontWeight = FontWeight.Black
                                            )
                                        }
                                    }
                                }
                            }
                            Text(
                                text = item.label,
                                color = tint,
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = if (selected) FontWeight.ExtraBold else FontWeight.Medium,
                                maxLines = 1,
                                softWrap = false
                            )
                        }
                    }
                }
            }
        }
    }
}

// ============================================================================
// Tab 0: Executive Dashboard & Profit Analytics
// ============================================================================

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
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        // Modern pill period selector
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            listOf(
                Triple("daily", "يومي", Icons.Rounded.Today),
                Triple("weekly", "أسبوعي", Icons.Rounded.DateRange),
                Triple("monthly", "شهري", Icons.Rounded.CalendarMonth),
                Triple("yearly", "سنوي", Icons.AutoMirrored.Rounded.EventNote),
                Triple("custom", "مخصص", Icons.Rounded.Tune)
            ).forEach { (code, label, icon) ->
                AdminPillButton(
                    label = label,
                    icon = icon,
                    selected = state.selectedPeriod == code,
                    onClick = { onSelectPeriod(code, null, null) }
                )
            }
        }

        if (state.selectedPeriod == "custom") {
            AdminLuxuryCard(accentColor = MyStoreColors.AdminGold) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = customFrom,
                        onValueChange = { customFrom = it },
                        label = { Text("من YYYY-MM-DD") },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.weight(1f)
                    )
                    OutlinedTextField(
                        value = customTo,
                        onValueChange = { customTo = it },
                        label = { Text("إلى YYYY-MM-DD") },
                        singleLine = true,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.weight(1f)
                    )
                }
                AdminPrimaryButton(
                    text = "تطبيق الفترة",
                    icon = Icons.Rounded.Check,
                    onClick = { onSelectPeriod("custom", customFrom.trim(), customTo.trim()) },
                    modifier = Modifier.fillMaxWidth()
                )
            }
        }

        if (dash == null) {
            AdminEmptyState(
                icon = Icons.Rounded.Insights,
                title = "جارٍ تحميل المؤشرات المالية",
                subtitle = "يتم حساب الأرباح الحقيقية وموازنة الصندوق والمخزون..."
            )
            return
        }

        // HERO: True Accrual Net Profit
        val profitable = dash.periodTrueNetProfitDzd >= 0L
        val profitAccent = if (profitable) MyStoreColors.AdminEmerald else MyStoreColors.AdminRose
        AdminHeroCard(accentColor = profitAccent) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                AdminStatusPill(
                    label = if (profitable) "المحل رابح فعلياً" else "تنبيه: خسارة صافية",
                    color = profitAccent,
                    icon = if (profitable) Icons.AutoMirrored.Rounded.TrendingUp else Icons.AutoMirrored.Rounded.TrendingDown
                )
                Text(
                    text = "${dash.fromDate} ← ${dash.toDate}",
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.labelSmall
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = "الفائدة الصافية الحقيقية",
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.bodySmall,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    text = AlgerianMoneyFormatter.formatDzd(dash.periodTrueNetProfitDzd),
                    color = profitAccent,
                    style = MaterialTheme.typography.headlineLarge,
                    fontWeight = FontWeight.Black
                )
                Text(
                    text = "≈ ${AlgerianMoneyFormatter.formatCentimeHint(abs(dash.periodTrueNetProfitDzd))}",
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.labelSmall
                )
            }

            HorizontalDivider(color = MyStoreColors.AdminHairline)

            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                HeroStatMini(
                    label = "صافي المبيعات",
                    value = AlgerianMoneyFormatter.formatDzd(dash.periodNetRevenueDzd),
                    color = MyStoreColors.AdminTextPrimary,
                    modifier = Modifier.weight(1f)
                )
                HeroStatMini(
                    label = "التكاليف والخسائر",
                    value = AlgerianMoneyFormatter.formatDzd(dash.periodCogsAndLossesDzd),
                    color = MyStoreColors.AdminGold,
                    modifier = Modifier.weight(1f)
                )
                HeroStatMini(
                    label = "المصاريف",
                    value = AlgerianMoneyFormatter.formatDzd(dash.periodOperatingExpensesDzd),
                    color = MyStoreColors.AdminRose,
                    modifier = Modifier.weight(1f)
                )
            }

            val balanced = dash.balanceSheetDiscrepancyDzd == 0L
            AdminStatusPill(
                label = if (balanced) "الميزانية متطابقة 100% (0 دج فارق)" else "فارق محاسبي: ${dash.balanceSheetDiscrepancyDzd} دج",
                color = if (balanced) MyStoreColors.AdminEmerald else MyStoreColors.AdminRose,
                icon = if (balanced) Icons.Rounded.Verified else Icons.Rounded.WarningAmber
            )
        }

        // Section 1: Cash Liquidity
        AdminSectionHeader(
            title = "السيولة والتدفق النقدي",
            icon = Icons.Rounded.AccountBalanceWallet,
            accent = MyStoreColors.AdminSky
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            AdminKpiCard(
                title = "رصيد الصندوق (لاكاس)",
                value = AlgerianMoneyFormatter.formatDzd(dash.cashboxBalanceDzd),
                subtitle = "≈ ${AlgerianMoneyFormatter.formatCentimeHint(dash.cashboxBalanceDzd)}",
                icon = Icons.Rounded.Savings,
                accent = MyStoreColors.AdminSky,
                modifier = Modifier.weight(1f)
            )
            AdminKpiCard(
                title = "داخل الفترة",
                value = "+${AlgerianMoneyFormatter.formatDzd(dash.periodCashInDzd)}",
                subtitle = "خارج: -${AlgerianMoneyFormatter.formatDzd(dash.periodCashOutDzd)}",
                icon = Icons.Rounded.SwapVert,
                accent = MyStoreColors.AdminEmerald,
                modifier = Modifier.weight(1f)
            )
        }

        // Section 2: Assets & Inventory
        AdminSectionHeader(
            title = "الأصول والمخزون",
            icon = Icons.Rounded.Inventory2,
            accent = MyStoreColors.AdminGold
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            AdminKpiCard(
                title = "مخزون القماش",
                value = AlgerianMoneyFormatter.formatDzd(dash.fabricInventoryValueDzd),
                subtitle = "متبقٍ: ${formatCmAsMeters(dash.fabricRemainingCm)}",
                icon = Icons.Rounded.Layers,
                accent = MyStoreColors.AdminEmerald,
                modifier = Modifier.weight(1f)
            )
            AdminKpiCard(
                title = "العبايات الجاهزة",
                value = AlgerianMoneyFormatter.formatDzd(dash.readyMadeInventoryValueDzd),
                subtitle = "${dash.readyMadeInStockCount} قطعة متوفرة",
                icon = Icons.Rounded.Checkroom,
                accent = MyStoreColors.AdminGold,
                modifier = Modifier.weight(1f)
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            AdminKpiCard(
                title = "قماش قيد التفصيل",
                value = AlgerianMoneyFormatter.formatDzd(dash.wipFabricValueDzd),
                subtitle = "مستهلك الفترة: ${formatCmAsMeters(dash.periodFabricConsumedCm)}",
                icon = Icons.Rounded.ContentCut,
                accent = MyStoreColors.AdminSky,
                modifier = Modifier.weight(1f)
            )
            AdminKpiCard(
                title = "بالورشة (دفعات الجاهز)",
                value = AlgerianMoneyFormatter.formatDzd(dash.wipReadyMadeFabricValueDzd),
                subtitle = "حساب قيد الإنتاج",
                icon = Icons.Rounded.PrecisionManufacturing,
                accent = MyStoreColors.AdminViolet,
                modifier = Modifier.weight(1f)
            )
        }

        // Section 3: Debts & Liabilities
        AdminSectionHeader(
            title = "الذمم والالتزامات",
            icon = Icons.Rounded.Balance,
            accent = MyStoreColors.AdminRose
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            AdminKpiCard(
                title = "ديون الزبائن (كريدي)",
                value = AlgerianMoneyFormatter.formatDzd(dash.openCustomerDebtsDzd),
                icon = Icons.Rounded.CreditScore,
                accent = MyStoreColors.AdminRose,
                modifier = Modifier.weight(1f)
            )
            AdminKpiCard(
                title = "العربونات المفتوحة",
                value = AlgerianMoneyFormatter.formatDzd(dash.openDepositsLiabilityDzd),
                icon = Icons.Rounded.BookmarkAdded,
                accent = MyStoreColors.AdminGold,
                modifier = Modifier.weight(1f)
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            AdminKpiCard(
                title = "مستحقات الخياطة",
                value = AlgerianMoneyFormatter.formatDzd(dash.tailorPayableLiabilityDzd),
                icon = Icons.Rounded.Engineering,
                accent = MyStoreColors.AdminSky,
                modifier = Modifier.weight(1f)
            )
            AdminKpiCard(
                title = "سحوبات المدراء",
                value = AlgerianMoneyFormatter.formatDzd(dash.periodOwnerDrawsDzd),
                subtitle = "لا تؤثر على الربح",
                icon = Icons.Rounded.NorthEast,
                accent = MyStoreColors.AdminViolet,
                modifier = Modifier.weight(1f)
            )
        }

        // Daily Trend Chart
        if (dash.dailyTrend.isNotEmpty()) {
            AdminLuxuryCard(accentColor = MyStoreColors.AdminSky) {
                AdminSectionHeader(
                    title = "حركة الصندوق والأرباح اليومية",
                    subtitle = "آخر ${dash.dailyTrend.takeLast(10).size} أيام",
                    icon = Icons.Rounded.BarChart,
                    accent = MyStoreColors.AdminSky
                )
                DailyTrendChart(
                    points = dash.dailyTrend,
                    modifier = Modifier.fillMaxWidth().height(170.dp)
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally)
                ) {
                    ChartLegendDot("داخل", MyStoreColors.AdminEmerald)
                    ChartLegendDot("خارج", MyStoreColors.AdminRose)
                    ChartLegendDot("صافي الربح", MyStoreColors.AdminGold)
                }
            }
        }

        // Concessions by Worker (Margin Guard)
        AdminLuxuryCard(accentColor = MyStoreColors.AdminRose) {
            AdminSectionHeader(
                title = "التخفيضات حسب كل عامل",
                subtitle = "إجمالي الفترة: ${AlgerianMoneyFormatter.formatDzd(dash.periodConcessionsDzd)}",
                icon = Icons.Rounded.Discount,
                accent = MyStoreColors.AdminRose
            )
            if (dash.concessionsByWorker.isEmpty()) {
                Text(
                    "ممتاز — لا توجد تخفيضات أو تنازلات مسجلة خلال هذه الفترة.",
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.bodySmall
                )
            } else {
                dash.concessionsByWorker.forEachIndexed { idx, w ->
                    if (idx > 0) HorizontalDivider(color = MyStoreColors.AdminHairline)
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        AdminAvatarBadge(name = w.fullName, accent = MyStoreColors.AdminRose, size = 38.dp)
                        Column(modifier = Modifier.weight(1f)) {
                            Text(w.fullName, color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
                            Text(
                                "${w.concessionCount} عملية تخفيض",
                                color = MyStoreColors.AdminTextSecondary,
                                style = MaterialTheme.typography.labelSmall
                            )
                        }
                        AdminStatusPill(
                            label = AlgerianMoneyFormatter.formatDzd(w.totalConcessionDzd),
                            color = MyStoreColors.AdminRose
                        )
                    }
                }
            }
        }

        Spacer(Modifier.height(12.dp))
    }
}

@Composable
private fun HeroStatMini(label: String, value: String, color: Color, modifier: Modifier = Modifier) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(label, color = MyStoreColors.AdminTextMuted, style = MaterialTheme.typography.labelSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(value, color = color, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.ExtraBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun ChartLegendDot(label: String, color: Color) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(modifier = Modifier.size(9.dp).clip(CircleShape).background(color))
        Text(label, color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun DailyTrendChart(points: List<DailyTrendPointDto>, modifier: Modifier = Modifier) {
    val visible = points.takeLast(10)
    val maxVal = visible.maxOf { maxOf(it.cashInDzd, it.cashOutDzd, abs(it.netProfitDzd), 1L) }

    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Canvas(modifier = Modifier.fillMaxWidth().weight(1f)) {
            val gridLines = 4
            for (i in 0..gridLines) {
                val y = size.height * (i.toFloat() / gridLines.toFloat())
                drawLine(
                    color = Color(0xFF1F2B40),
                    start = Offset(0f, y),
                    end = Offset(size.width, y),
                    strokeWidth = 1.5f
                )
            }
            val groupWidth = size.width / visible.size.coerceAtLeast(1)
            val barWidth = (groupWidth * 0.21f).coerceAtMost(22f)
            val gap = 4f
            visible.forEachIndexed { idx, p ->
                val clusterWidth = barWidth * 3f + gap * 2f
                val baseX = idx * groupWidth + (groupWidth - clusterWidth) / 2f
                val hIn = ((p.cashInDzd.toFloat() / maxVal.toFloat()) * size.height).coerceAtLeast(if (p.cashInDzd > 0) 6f else 0f)
                val hOut = ((p.cashOutDzd.toFloat() / maxVal.toFloat()) * size.height).coerceAtLeast(if (p.cashOutDzd > 0) 6f else 0f)
                val hProf = ((abs(p.netProfitDzd).toFloat() / maxVal.toFloat()) * size.height).coerceAtLeast(if (p.netProfitDzd != 0L) 6f else 0f)

                drawRoundRect(
                    color = MyStoreColors.AdminEmerald,
                    topLeft = Offset(baseX, size.height - hIn),
                    size = Size(barWidth, hIn),
                    cornerRadius = CornerRadius(6f, 6f)
                )
                drawRoundRect(
                    color = MyStoreColors.AdminRose,
                    topLeft = Offset(baseX + barWidth + gap, size.height - hOut),
                    size = Size(barWidth, hOut),
                    cornerRadius = CornerRadius(6f, 6f)
                )
                drawRoundRect(
                    color = MyStoreColors.AdminGold,
                    topLeft = Offset(baseX + (barWidth + gap) * 2f, size.height - hProf),
                    size = Size(barWidth, hProf),
                    cornerRadius = CornerRadius(6f, 6f)
                )
            }
        }
        Row(modifier = Modifier.fillMaxWidth()) {
            visible.forEach { p ->
                Text(
                    text = p.date.takeLast(5),
                    color = MyStoreColors.AdminTextMuted,
                    style = MaterialTheme.typography.labelSmall,
                    maxLines = 1,
                    modifier = Modifier.weight(1f),
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center
                )
            }
        }
    }
}

// ============================================================================
// Tab 1: Fabrics Inventory & Day-0 Opening Stock
// ============================================================================

@Composable
private fun AdminFabricsTab(
    fabrics: List<AdminFabricDto>,
    isSubmitting: Boolean,
    onCreate: (CreateFabricAdminRequest) -> Unit,
    onCreateOpeningReadyMade: (CreateOpeningReadyMadeRequest) -> Unit,
    onRestock: (String, RestockFabricAdminRequest) -> Unit,
    onUpdateSalePrice: (String, Long, String) -> Unit
) {
    var search by remember { mutableStateOf("") }
    var stockFilter by remember { mutableIntStateOf(0) } // 0=all, 1=low, 2=in stock
    var showCreate by remember { mutableStateOf(false) }
    var showOpeningRm by remember { mutableStateOf(false) }
    var restockTarget by remember { mutableStateOf<AdminFabricDto?>(null) }
    var priceTarget by remember { mutableStateOf<AdminFabricDto?>(null) }

    val totalValueDzd = remember(fabrics) { fabrics.sumOf { it.inventoryValueDzd } }
    val totalCm = remember(fabrics) { fabrics.sumOf { it.availableCm } }
    val lowStockCount = remember(fabrics) { fabrics.count { it.isLowStock } }

    val filtered = remember(fabrics, search, stockFilter) {
        val q = search.trim()
        fabrics.filter { fab ->
            val matchQuery = q.isEmpty() || fab.name.contains(q, ignoreCase = true) ||
                (fab.color?.contains(q, ignoreCase = true) == true)
            val matchFilter = when (stockFilter) {
                1 -> fab.isLowStock
                2 -> fab.availableCm > 0L
                else -> true
            }
            matchQuery && matchFilter
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        AdminHeroCard(accentColor = MyStoreColors.AdminEmerald) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("قيمة مخزون الأقمشة", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.labelMedium)
                    Text(
                        AlgerianMoneyFormatter.formatDzd(totalValueDzd),
                        color = MyStoreColors.AdminTextPrimary,
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Black
                    )
                    Text(
                        "${formatCmAsMeters(totalCm)} • ${fabrics.size} نوع مسجل",
                        color = MyStoreColors.AdminEmerald,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                }
                if (lowStockCount > 0) {
                    AdminStatusPill(
                        label = "$lowStockCount منخفض",
                        color = MyStoreColors.AdminRose,
                        icon = Icons.Rounded.WarningAmber
                    )
                } else {
                    AdminIconBadge(icon = Icons.Rounded.Layers, tint = MyStoreColors.AdminEmerald, size = 46.dp, iconSize = 24.dp)
                }
            }
        }

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            AdminPrimaryButton(
                text = "قماش جديد",
                icon = Icons.Rounded.Add,
                onClick = { showCreate = true },
                modifier = Modifier.weight(1f)
            )
            AdminSecondaryButton(
                text = "جاهز افتتاحي",
                icon = Icons.Rounded.Checkroom,
                accent = MyStoreColors.AdminEmerald,
                onClick = { showOpeningRm = true },
                modifier = Modifier.weight(1f)
            )
        }

        AdminSearchBar(
            query = search,
            onQueryChange = { search = it },
            placeholder = "ابحث باسم القماش أو اللون..."
        )

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AdminPillButton("الكل (${fabrics.size})", stockFilter == 0, { stockFilter = 0 })
            AdminPillButton("مخزون منخفض ($lowStockCount)", stockFilter == 1, { stockFilter = 1 }, icon = Icons.Rounded.WarningAmber, accent = MyStoreColors.AdminRose)
            AdminPillButton("متوفر", stockFilter == 2, { stockFilter = 2 }, accent = MyStoreColors.AdminEmerald)
        }

        if (filtered.isEmpty()) {
            AdminEmptyState(
                icon = Icons.Rounded.Inventory2,
                title = "لا توجد أقمشة مطابقة",
                subtitle = if (fabrics.isEmpty()) "ابدأ بإضافة أول نوع قماش مع سعر الشراء والبيع والكمية الافتتاحية." else "جرّب مسح نص البحث أو تغيير الفلتر.",
                actionLabel = if (fabrics.isEmpty()) "إضافة قماش جديد" else null,
                onAction = if (fabrics.isEmpty()) ({ showCreate = true }) else null
            )
        } else {
            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                contentPadding = PaddingValues(bottom = 16.dp)
            ) {
                items(filtered, key = { it.id }) { fab ->
                    val marginPerMeter = fab.salePricePerMeterDzd - fab.purchasePricePerMeterDzd
                    val accent = if (fab.isLowStock) MyStoreColors.AdminRose else MyStoreColors.AdminEmerald
                    AdminLuxuryCard(accentColor = accent) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            AdminIconBadge(icon = Icons.Rounded.Layers, tint = accent, size = 42.dp, iconSize = 21.dp)
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    fab.name,
                                    color = MyStoreColors.AdminTextPrimary,
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.ExtraBold
                                )
                                Text(
                                    listOfNotNull(
                                        fab.color?.takeIf { it.isNotBlank() },
                                        "المتوفر: ${formatCmAsMeters(fab.availableCm)}"
                                    ).joinToString(" • "),
                                    color = MyStoreColors.AdminTextSecondary,
                                    style = MaterialTheme.typography.bodySmall
                                )
                            }
                            if (fab.isLowStock) {
                                AdminStatusPill("منخفض", MyStoreColors.AdminRose, icon = Icons.Rounded.WarningAmber)
                            } else if (!fab.isActive) {
                                AdminStatusPill("معطّل", MyStoreColors.AdminTextMuted)
                            } else {
                                AdminStatusPill(
                                    AlgerianMoneyFormatter.formatDzd(fab.inventoryValueDzd),
                                    MyStoreColors.AdminEmerald
                                )
                            }
                        }

                        // 3-column pricing bar
                        Surface(
                            shape = RoundedCornerShape(14.dp),
                            color = MyStoreColors.AdminSurfaceSubtle,
                            border = BorderStroke(1.dp, MyStoreColors.AdminHairline),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                HeroStatMini("شراء (MWAC)", "${AlgerianMoneyFormatter.formatDzd(fab.purchasePricePerMeterDzd)}/م", MyStoreColors.AdminSky, Modifier.weight(1f))
                                HeroStatMini("سعر البيع", "${AlgerianMoneyFormatter.formatDzd(fab.salePricePerMeterDzd)}/م", MyStoreColors.AdminGold, Modifier.weight(1f))
                                HeroStatMini(
                                    "هامش المتر",
                                    "${if (marginPerMeter >= 0) "+" else ""}${AlgerianMoneyFormatter.formatDzd(marginPerMeter)}",
                                    if (marginPerMeter >= 0) MyStoreColors.AdminEmerald else MyStoreColors.AdminRose,
                                    Modifier.weight(1f)
                                )
                            }
                        }

                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            AdminSecondaryButton(
                                text = "تموين جديد",
                                icon = Icons.Rounded.AddBox,
                                accent = MyStoreColors.AdminEmerald,
                                onClick = { restockTarget = fab },
                                modifier = Modifier.weight(1f)
                            )
                            AdminSecondaryButton(
                                text = "تعديل السعر",
                                icon = Icons.Rounded.Sell,
                                accent = MyStoreColors.AdminGold,
                                onClick = { priceTarget = fab },
                                modifier = Modifier.weight(1f)
                            )
                        }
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
        val qty = qtyStr.toIntOrNull() ?: 0
        AdminModalDialog(
            title = "جرد أول يوم: عبايات جاهزة",
            subtitle = "لا يخصم قماشاً ولا يُسجل ديناً على الخياطين",
            icon = Icons.Rounded.Checkroom,
            iconTint = MyStoreColors.AdminEmerald,
            confirmColor = MyStoreColors.AdminEmerald,
            confirmTextColor = Color(0xFF041D15),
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

    if (showCreate) {
        var name by remember { mutableStateOf("") }
        var color by remember { mutableStateOf("") }
        var buyStr by remember { mutableStateOf("") }
        var sellStr by remember { mutableStateOf("") }
        var initMeters by remember { mutableStateOf("0") }
        AdminModalDialog(
            title = "إضافة نوع قماش جديد",
            subtitle = "يمكنك إدخال الرصيد الافتتاحي بالأمتار مباشرة",
            icon = Icons.Rounded.Layers,
            confirmText = "حفظ القماش",
            confirmEnabled = !isSubmitting && name.trim().length >= 2 && buyStr.toLongOrNull() != null && sellStr.toLongOrNull() != null,
            onDismiss = { showCreate = false },
            onConfirm = {
                val cm = DzdMath.parseMetersToCm(initMeters)?.value?.toLong() ?: 0L
                onCreate(
                    CreateFabricAdminRequest(
                        name = name.trim(),
                        color = color.trim().ifBlank { null },
                        purchasePricePerMeterDzd = buyStr.toLong(),
                        salePricePerMeterDzd = sellStr.toLong(),
                        initialAvailableCm = cm,
                        payFromCashbox = false
                    )
                )
                showCreate = false
            }
        ) {
            OutlinedTextField(value = name, onValueChange = { name = it }, label = { Text("اسم القماش *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = color, onValueChange = { color = it }, label = { Text("اللون (اختياري)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
            DzdAmountField(value = buyStr, onValueChange = { buyStr = it }, label = "سعر الشراء للمتر (دج) *")
            DzdAmountField(value = sellStr, onValueChange = { sellStr = it }, label = "سعر البيع للمتر (دج) *")
            OutlinedTextField(value = initMeters, onValueChange = { initMeters = it }, label = { Text("الرصيد الافتتاحي بالأمتار (مثال: 40)") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        }
    }

    restockTarget?.let { fab ->
        var metersStr by remember { mutableStateOf("20") }
        var cm by remember { mutableStateOf<Centimeters?>(Centimeters(2000)) }
        var costStr by remember { mutableStateOf("") }
        AdminModalDialog(
            title = "تموين قماش: ${fab.name}",
            subtitle = "يُحدّث متوسط التكلفة المرجح (MWAC) ويُخصم من الصندوق",
            icon = Icons.Rounded.AddBox,
            iconTint = MyStoreColors.AdminEmerald,
            confirmColor = MyStoreColors.AdminEmerald,
            confirmTextColor = Color(0xFF041D15),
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

// ============================================================================
// Tab 3: Cashbox Vault & Quick Financial Actions
// ============================================================================

@Composable
private fun AdminCashboxTab(
    cashboxBalance: Long,
    tailors: List<TailorBalanceDto>,
    isSubmitting: Boolean,
    onReconcile: (Long, String?) -> Unit,
    onOpeningCashbox: (Long, String?) -> Unit,
    onOwnerDraw: (Long, String) -> Unit,
    onOwnerInject: (Long, String) -> Unit,
    onPayoutTailor: (Long, String?, String?) -> Unit
) {
    var activeDialog by remember { mutableStateOf<String?>(null) } // "reconcile", "draw", "inject", "payout", "opening"
    var preselectedTailorId by remember { mutableStateOf<String?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        // Vault Hero Card
        AdminHeroCard(accentColor = MyStoreColors.AdminSky) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                AdminStatusPill(
                    label = "الخزينة الرئيسية (لاكاس)",
                    color = MyStoreColors.AdminSky,
                    icon = Icons.Rounded.AccountBalance
                )
                AdminIconBadge(icon = Icons.Rounded.Savings, tint = MyStoreColors.AdminGold, size = 44.dp, iconSize = 22.dp)
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("الرصيد الدفتري الحالي", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.bodySmall)
                Text(
                    AlgerianMoneyFormatter.formatDzd(cashboxBalance),
                    color = MyStoreColors.AdminTextPrimary,
                    style = MaterialTheme.typography.headlineLarge,
                    fontWeight = FontWeight.Black
                )
                Text(
                    "≈ ${AlgerianMoneyFormatter.formatCentimeHint(cashboxBalance)}",
                    color = MyStoreColors.AdminSky,
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold
                )
            }
            if (cashboxBalance == 0L) {
                AdminPrimaryButton(
                    text = "إدخال رصيد الصندوق الافتتاحي",
                    icon = Icons.Rounded.AddCard,
                    onClick = { activeDialog = "opening" },
                    modifier = Modifier.fillMaxWidth()
                )
            }
        }

        AdminSectionHeader(
            title = "عمليات الصندوق السريعة",
            subtitle = "اختر العملية لفتح نافذتها المخصصة",
            icon = Icons.Rounded.Bolt,
            accent = MyStoreColors.AdminGold
        )

        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            AdminQuickActionTile(
                title = "جرد يومي",
                subtitle = "مطابقة المبلغ الفعلي",
                icon = Icons.AutoMirrored.Rounded.FactCheck,
                accent = MyStoreColors.AdminSky,
                onClick = { activeDialog = "reconcile" },
                modifier = Modifier.weight(1f)
            )
            AdminQuickActionTile(
                title = "سحب شخصي",
                subtitle = "لا يؤثر على الربح",
                icon = Icons.Rounded.NorthEast,
                accent = MyStoreColors.AdminGold,
                onClick = { activeDialog = "draw" },
                modifier = Modifier.weight(1f)
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.fillMaxWidth()) {
            AdminQuickActionTile(
                title = "ضخ رأس مال",
                subtitle = "إيداع بالصندوق",
                icon = Icons.Rounded.SouthWest,
                accent = MyStoreColors.AdminEmerald,
                onClick = { activeDialog = "inject" },
                modifier = Modifier.weight(1f)
            )
            AdminQuickActionTile(
                title = "صرف خياطة",
                subtitle = "تسوية مستحقات خياط",
                icon = Icons.Rounded.Payments,
                accent = MyStoreColors.AdminViolet,
                onClick = {
                    preselectedTailorId = tailors.firstOrNull { it.currentPayableDzd > 0L }?.tailorId
                    activeDialog = "payout"
                },
                modifier = Modifier.weight(1f)
            )
        }

        // Tailor Balances Card
        AdminSectionHeader(
            title = "أرصدة ومستحقات الخياطة",
            icon = Icons.Rounded.Engineering,
            accent = MyStoreColors.AdminEmerald
        )
        AdminLuxuryCard(accentColor = MyStoreColors.AdminEmerald) {
            if (tailors.isEmpty()) {
                Text(
                    "لا توجد مستحقات مسجلة حالياً.",
                    color = MyStoreColors.AdminTextSecondary,
                    style = MaterialTheme.typography.bodySmall
                )
            } else {
                tailors.forEachIndexed { idx, t ->
                    if (idx > 0) HorizontalDivider(color = MyStoreColors.AdminHairline)
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        AdminAvatarBadge(
                            name = t.fullName,
                            accent = if (t.currentPayableDzd > 0L) MyStoreColors.AdminEmerald else MyStoreColors.AdminTextSecondary,
                            size = 40.dp
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(t.fullName, color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.Bold)
                            Text(
                                "المتبقي له: ${AlgerianMoneyFormatter.formatDzd(t.currentPayableDzd)}",
                                color = if (t.currentPayableDzd > 0L) MyStoreColors.AdminEmerald else MyStoreColors.AdminTextSecondary,
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        if (t.currentPayableDzd > 0L) {
                            AdminSecondaryButton(
                                text = "صرف",
                                icon = Icons.Rounded.Payments,
                                accent = MyStoreColors.AdminEmerald,
                                onClick = {
                                    preselectedTailorId = t.tailorId
                                    activeDialog = "payout"
                                }
                            )
                        }
                    }
                }
            }
        }

        Spacer(Modifier.height(12.dp))
    }

    // Dialog: Daily Reconciliation with live variance preview
    if (activeDialog == "reconcile") {
        var countedStr by remember { mutableStateOf(cashboxBalance.toString()) }
        var notes by remember { mutableStateOf("") }
        val counted = countedStr.toLongOrNull()
        val variance = counted?.let { it - cashboxBalance }
        val needsNote = variance != null && variance != 0L && notes.trim().length < 2
        AdminModalDialog(
            title = "جرد الصندوق اليومي",
            subtitle = "الرصيد الدفتري المتوقع: ${AlgerianMoneyFormatter.formatDzd(cashboxBalance)}",
            icon = Icons.AutoMirrored.Rounded.FactCheck,
            iconTint = MyStoreColors.AdminSky,
            confirmText = "اعتماد الجرد",
            confirmColor = MyStoreColors.AdminSky,
            confirmTextColor = Color(0xFF071A30),
            confirmEnabled = !isSubmitting && counted != null && !needsNote,
            onDismiss = { activeDialog = null },
            onConfirm = {
                onReconcile(counted!!, notes.trim().ifBlank { null })
                activeDialog = null
            }
        ) {
            DzdAmountField(value = countedStr, onValueChange = { countedStr = it }, label = "المبلغ النقدي الفعلي المجرود (دج)")
            if (variance != null) {
                val (label, col, ic) = when {
                    variance == 0L -> Triple("متطابق تماماً (0 دج فرق)", MyStoreColors.AdminEmerald, Icons.Rounded.Verified)
                    variance > 0L -> Triple("فائض: +${AlgerianMoneyFormatter.formatDzd(variance)}", MyStoreColors.AdminGold, Icons.AutoMirrored.Rounded.TrendingUp)
                    else -> Triple("عجز: -${AlgerianMoneyFormatter.formatDzd(-variance)}", MyStoreColors.AdminRose, Icons.Rounded.WarningAmber)
                }
                AdminStatusPill(label = label, color = col, icon = ic)
            }
            OutlinedTextField(
                value = notes,
                onValueChange = { notes = it },
                label = { Text(if (variance != null && variance != 0L) "ملاحظة التبرير (إجبارية) *" else "ملاحظة (اختيارية)") },
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth()
            )
        }
    }

    // Dialog: Owner Draw
    if (activeDialog == "draw") {
        var amt by remember { mutableStateOf("") }
        var reason by remember { mutableStateOf("") }
        AdminModalDialog(
            title = "سحب شخصي للمدير",
            subtitle = "يُنقص الصندوق فقط ولا يغيّر حساب الفائدة التشغيلية",
            icon = Icons.Rounded.NorthEast,
            confirmText = "تأكيد السحب",
            confirmEnabled = !isSubmitting && (amt.toLongOrNull() ?: 0L) > 0L && reason.trim().length >= 3,
            onDismiss = { activeDialog = null },
            onConfirm = {
                onOwnerDraw(amt.toLong(), reason.trim())
                activeDialog = null
            }
        ) {
            DzdAmountField(value = amt, onValueChange = { amt = it }, label = "مبلغ السحب (دج) *")
            OutlinedTextField(value = reason, onValueChange = { reason = it }, label = { Text("سبب السحب (إجباري) *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        }
    }

    // Dialog: Owner Capital Injection
    if (activeDialog == "inject") {
        var amt by remember { mutableStateOf("") }
        var reason by remember { mutableStateOf("") }
        AdminModalDialog(
            title = "ضخ رأس مال في الصندوق",
            subtitle = "يزيد السيولة دون تضخيم أرباح المبيعات",
            icon = Icons.Rounded.SouthWest,
            iconTint = MyStoreColors.AdminEmerald,
            confirmColor = MyStoreColors.AdminEmerald,
            confirmTextColor = Color(0xFF041D15),
            confirmText = "تأكيد الإيداع",
            confirmEnabled = !isSubmitting && (amt.toLongOrNull() ?: 0L) > 0L && reason.trim().length >= 3,
            onDismiss = { activeDialog = null },
            onConfirm = {
                onOwnerInject(amt.toLong(), reason.trim())
                activeDialog = null
            }
        ) {
            DzdAmountField(value = amt, onValueChange = { amt = it }, label = "المبلغ المودع (دج) *")
            OutlinedTextField(value = reason, onValueChange = { reason = it }, label = { Text("المصدر / السبب (إجباري) *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        }
    }

    // Dialog: Tailor Payout
    if (activeDialog == "payout") {
        var selectedTid by remember { mutableStateOf(preselectedTailorId) }
        val chosen = tailors.find { it.tailorId == selectedTid }
        var amt by remember { mutableStateOf(chosen?.currentPayableDzd?.takeIf { it > 0L }?.toString().orEmpty()) }
        var notes by remember { mutableStateOf("صرف مستحقات خياطة") }
        AdminModalDialog(
            title = "صرف مستحقات خياطة",
            subtitle = chosen?.let { "${it.fullName} • المتبقي له ${AlgerianMoneyFormatter.formatDzd(it.currentPayableDzd)}" } ?: "اختر الحساب ثم أدخل المبلغ",
            icon = Icons.Rounded.Payments,
            iconTint = MyStoreColors.AdminViolet,
            confirmColor = MyStoreColors.AdminViolet,
            confirmTextColor = Color(0xFF150E2C),
            confirmText = "تأكيد الصرف",
            confirmEnabled = !isSubmitting && (amt.toLongOrNull() ?: 0L) > 0L,
            onDismiss = { activeDialog = null },
            onConfirm = {
                onPayoutTailor(amt.toLong(), notes.trim().ifBlank { null }, selectedTid)
                activeDialog = null
            }
        ) {
            if (tailors.isNotEmpty()) {
                Text("اختر الحساب / الخياط:", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.labelMedium)
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    tailors.forEach { t ->
                        AdminPillButton(
                            label = "${t.fullName} (${AlgerianMoneyFormatter.formatDzd(t.currentPayableDzd)})",
                            selected = selectedTid == t.tailorId,
                            accent = MyStoreColors.AdminViolet,
                            onClick = {
                                selectedTid = t.tailorId
                                if (t.currentPayableDzd > 0L) amt = t.currentPayableDzd.toString()
                            }
                        )
                    }
                }
            }
            DzdAmountField(value = amt, onValueChange = { amt = it }, label = "المبلغ المصروف من الصندوق (دج) *")
            OutlinedTextField(value = notes, onValueChange = { notes = it }, label = { Text("ملاحظة") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        }
    }

    // Dialog: Opening Cashbox
    if (activeDialog == "opening") {
        var openAmt by remember { mutableStateOf("") }
        var openNote by remember { mutableStateOf("رصيد افتتاحي للصندوق") }
        AdminModalDialog(
            title = "رصيد الصندوق الافتتاحي",
            subtitle = "مخصص لأول يوم تشغيل فقط",
            icon = Icons.Rounded.Savings,
            confirmText = "اعتماد الرصيد",
            confirmEnabled = !isSubmitting && (openAmt.toLongOrNull() ?: 0L) > 0L,
            onDismiss = { activeDialog = null },
            onConfirm = {
                onOpeningCashbox(openAmt.toLong(), openNote.trim().ifBlank { null })
                activeDialog = null
            }
        ) {
            DzdAmountField(value = openAmt, onValueChange = { openAmt = it }, label = "المبلغ الموجود حالياً في لاكاس (دج)")
            OutlinedTextField(value = openNote, onValueChange = { openNote = it }, label = { Text("ملاحظة") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
        }
    }
}

// ============================================================================
// Tab 4: Management (Settings / Team / Audit Timeline)
// ============================================================================

@Composable
private fun AdminManagementTab(
    settings: ShopSettingsDto?,
    users: List<AdminUserDto>,
    auditLogs: List<AuditLogDto>,
    isSubmitting: Boolean,
    onUpdateCut: (TailoringShareMode, Long?, Int?, Int?, Long?, Long?) -> Unit,
    onCreateUser: (String, String, String, UserRole) -> Unit,
    onToggleUser: (String, Boolean) -> Unit
) {
    var subTab by remember { mutableIntStateOf(0) }
    var showCreateUser by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        AdminSegmentedBar(
            items = listOf(
                AdminSegmentedItem("الإعدادات", Icons.Rounded.Tune),
                AdminSegmentedItem("الفريق", Icons.Rounded.Groups, badgeCount = users.size),
                AdminSegmentedItem("التدقيق", Icons.Rounded.History)
            ),
            selectedIndex = subTab,
            onSelect = { subTab = it }
        )

        when (subTab) {
            0 -> {
                var cutMode by remember(settings) { mutableStateOf(settings?.tailoringOnlyShareMode ?: TailoringShareMode.FIXED_DZD) }
                var fixedStr by remember(settings) { mutableStateOf((settings?.tailoringOnlyShareFixedDzd ?: 1000L).toString()) }
                var pctStr by remember(settings) { mutableStateOf(((settings?.tailoringOnlyShareBps ?: 2000) / 100).toString()) }
                var maxConcessionPct by remember(settings) { mutableStateOf(settings?.maxWorkerConcessionBps?.let { (it / 100).toString() }.orEmpty()) }
                var maxExpenseStr by remember(settings) { mutableStateOf(settings?.maxWorkerExpenseDzd?.toString().orEmpty()) }
                var maxAdvanceStr by remember(settings) { mutableStateOf(settings?.maxWorkerTailorAdvanceDzd?.toString().orEmpty()) }

                Column(
                    modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    AdminLuxuryCard(accentColor = MyStoreColors.AdminGold) {
                        AdminSectionHeader(
                            title = "حصة المحل المخفية (خياطة فقط)",
                            subtitle = "تُقتطع تلقائياً دون أن يراها العامل",
                            icon = Icons.Rounded.VisibilityOff,
                            accent = MyStoreColors.AdminGold
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            AdminPillButton(
                                label = "مبلغ ثابت (دج)",
                                selected = cutMode == TailoringShareMode.FIXED_DZD,
                                onClick = { cutMode = TailoringShareMode.FIXED_DZD },
                                icon = Icons.Rounded.AttachMoney,
                                modifier = Modifier.weight(1f)
                            )
                            AdminPillButton(
                                label = "نسبة مئوية (%)",
                                selected = cutMode == TailoringShareMode.PERCENTAGE_BPS,
                                onClick = { cutMode = TailoringShareMode.PERCENTAGE_BPS },
                                icon = Icons.Rounded.Percent,
                                modifier = Modifier.weight(1f)
                            )
                        }
                        if (cutMode == TailoringShareMode.FIXED_DZD) {
                            DzdAmountField(value = fixedStr, onValueChange = { fixedStr = it }, label = "حصة المحل الثابتة (مثال: 1000 دج)")
                        } else {
                            OutlinedTextField(
                                value = pctStr,
                                onValueChange = { pctStr = it.filter(Char::isDigit).take(3) },
                                label = { Text("النسبة المئوية % (مثال: 20)") },
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.fillMaxWidth()
                            )
                        }
                    }

                    AdminLuxuryCard(accentColor = MyStoreColors.AdminSky) {
                        AdminSectionHeader(
                            title = "سقوف حماية العامل",
                            subtitle = "اترك الخانة فارغة إذا لم ترد تحديد سقف",
                            icon = Icons.Rounded.Shield,
                            accent = MyStoreColors.AdminSky
                        )
                        OutlinedTextField(
                            value = maxConcessionPct,
                            onValueChange = { maxConcessionPct = it.filter(Char::isDigit).take(3) },
                            label = { Text("أقصى نسبة تخفيض للعامل (%)") },
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth()
                        )
                        DzdAmountField(value = maxExpenseStr, onValueChange = { maxExpenseStr = it }, label = "أقصى مصروف يومي للعامل (دج)")
                        DzdAmountField(value = maxAdvanceStr, onValueChange = { maxAdvanceStr = it }, label = "أقصى سلفة خياط يعطيها العامل (دج)")
                    }

                    AdminPrimaryButton(
                        text = "حفظ الإعدادات",
                        icon = Icons.Rounded.Save,
                        enabled = !isSubmitting,
                        onClick = {
                            val bps = ((pctStr.toIntOrNull() ?: 20) * 100).coerceIn(0, 10000)
                            val conBps = maxConcessionPct.toIntOrNull()?.let { (it * 100).coerceIn(0, 10000) }
                            val maxExp = maxExpenseStr.toLongOrNull()?.takeIf { it > 0L }
                            val maxAdv = maxAdvanceStr.toLongOrNull()?.takeIf { it > 0L }
                            onUpdateCut(cutMode, fixedStr.toLongOrNull(), bps, conBps, maxExp, maxAdv)
                        },
                        modifier = Modifier.fillMaxWidth()
                    )
                    Spacer(Modifier.height(12.dp))
                }
            }

            1 -> {
                AdminPrimaryButton(
                    text = "إضافة مستخدم جديد",
                    icon = Icons.Rounded.PersonAdd,
                    onClick = { showCreateUser = true },
                    modifier = Modifier.fillMaxWidth()
                )
                if (users.isEmpty()) {
                    AdminEmptyState(
                        icon = Icons.Rounded.Groups,
                        title = "لا توجد حسابات إضافية",
                        subtitle = "أضف حسابات العمال أو مدراء آخرين لإدارة المحل."
                    )
                } else {
                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                        contentPadding = PaddingValues(bottom = 16.dp)
                    ) {
                        items(users, key = { it.id }) { u ->
                            val roleAccent = if (u.role == UserRole.ADMIN) MyStoreColors.AdminGold else MyStoreColors.AdminSky
                            AdminLuxuryCard(accentColor = if (u.isActive) roleAccent else MyStoreColors.AdminRose) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                                ) {
                                    AdminAvatarBadge(name = u.fullName, accent = roleAccent, size = 44.dp)
                                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                        Text(u.fullName, color = MyStoreColors.AdminTextPrimary, fontWeight = FontWeight.ExtraBold)
                                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                                            Text("@${u.username}", color = MyStoreColors.AdminTextSecondary, style = MaterialTheme.typography.labelSmall)
                                            AdminStatusPill(formatUserRoleAr(u.role), roleAccent)
                                            AdminStatusPill(
                                                if (u.isActive) "نشط" else "موقوف",
                                                if (u.isActive) MyStoreColors.AdminEmerald else MyStoreColors.AdminRose
                                            )
                                        }
                                    }
                                    AdminSecondaryButton(
                                        text = if (u.isActive) "إيقاف" else "تفعيل",
                                        icon = if (u.isActive) Icons.Rounded.Block else Icons.Rounded.CheckCircle,
                                        accent = if (u.isActive) MyStoreColors.AdminRose else MyStoreColors.AdminEmerald,
                                        onClick = { onToggleUser(u.id, !u.isActive) }
                                    )
                                }
                            }
                        }
                    }
                }
            }

            2 -> {
                if (auditLogs.isEmpty()) {
                    AdminEmptyState(
                        icon = Icons.Rounded.History,
                        title = "لا توجد أحداث مسجلة بعد",
                        subtitle = "كل عملية مالية أو إدارية تُسجّل هنا باسم الفاعل والوقت بدقة."
                    )
                } else {
                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                        contentPadding = PaddingValues(bottom = 16.dp)
                    ) {
                        items(auditLogs.take(40), key = { it.id }) { log ->
                            val meta = formatAuditActionAr(log.action)
                            AdminLuxuryCard(
                                accentColor = meta.color,
                                contentPadding = PaddingValues(12.dp)
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                                ) {
                                    AdminIconBadge(icon = meta.icon, tint = meta.color, size = 38.dp, iconSize = 19.dp)
                                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                        Text(
                                            meta.labelAr,
                                            color = MyStoreColors.AdminTextPrimary,
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.Bold
                                        )
                                        Text(
                                            buildList {
                                                add(log.actorName ?: "النظام")
                                                log.reason?.takeIf { it.isNotBlank() }?.let { add(it) }
                                            }.joinToString(" • "),
                                            color = MyStoreColors.AdminTextSecondary,
                                            style = MaterialTheme.typography.labelSmall,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    Text(
                                        log.createdAt.take(10),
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
    }

    if (showCreateUser) {
        var newUsername by remember { mutableStateOf("") }
        var newFullName by remember { mutableStateOf("") }
        var newPassword by remember { mutableStateOf("") }
        var showPwd by remember { mutableStateOf(false) }
        var newRole by remember { mutableStateOf(UserRole.WORKER) }
        AdminModalDialog(
            title = "إضافة مستخدم جديد",
            subtitle = "اختر صلاحية الحساب (عامل أو مدير)",
            icon = Icons.Rounded.PersonAdd,
            confirmText = "إنشاء الحساب",
            confirmEnabled = !isSubmitting && newUsername.trim().length >= 3 && newFullName.trim().length >= 2 && newPassword.length >= 8,
            onDismiss = { showCreateUser = false },
            onConfirm = {
                onCreateUser(newUsername.trim(), newFullName.trim(), newPassword, newRole)
                showCreateUser = false
            }
        ) {
            OutlinedTextField(value = newUsername, onValueChange = { newUsername = it }, label = { Text("اسم المستخدم *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
            OutlinedTextField(value = newFullName, onValueChange = { newFullName = it }, label = { Text("الاسم الكامل *") }, shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth())
            OutlinedTextField(
                value = newPassword,
                onValueChange = { newPassword = it },
                label = { Text("كلمة المرور (8 أحرف فأكثر) *") },
                visualTransformation = if (showPwd) VisualTransformation.None else PasswordVisualTransformation(),
                trailingIcon = {
                    IconButton(onClick = { showPwd = !showPwd }) {
                        Icon(if (showPwd) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility, contentDescription = null)
                    }
                },
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth()
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                AdminPillButton(
                    label = "عامل",
                    selected = newRole == UserRole.WORKER,
                    onClick = { newRole = UserRole.WORKER },
                    icon = Icons.Rounded.Badge,
                    accent = MyStoreColors.AdminSky,
                    modifier = Modifier.weight(1f)
                )
                AdminPillButton(
                    label = "مدير",
                    selected = newRole == UserRole.ADMIN,
                    onClick = { newRole = UserRole.ADMIN },
                    icon = Icons.Rounded.AdminPanelSettings,
                    accent = MyStoreColors.AdminGold,
                    modifier = Modifier.weight(1f)
                )
            }
        }
    }
}
