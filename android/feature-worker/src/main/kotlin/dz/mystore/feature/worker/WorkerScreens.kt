package dz.mystore.feature.worker

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Logout
import androidx.compose.material.icons.automirrored.filled.ReceiptLong
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.*
import dz.mystore.core.ui.components.*
import dz.mystore.core.ui.theme.MyStoreColors

private data class QuickAction(
    val route: String,
    val label: String,
    val subtitle: String,
    val icon: ImageVector,
    val iconBg: Color,
    val iconTint: Color,
    val badgeCount: Int = 0
)

@Composable
fun WorkerRootScreen(
    workerName: String,
    isOnline: Boolean,
    viewModel: WorkerViewModel,
    logoResId: Int? = null,
    isAdminOperating: Boolean = false,
    onSwitchToAdminDashboard: (() -> Unit)? = null,
    onLogout: () -> Unit
) {
    val navController = rememberNavController()
    val uiState by viewModel.state.collectAsState()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MyStoreColors.WarmAlabaster)
    ) {
        OfflineBanner(isOnline = isOnline)

        if (uiState.bannerMessage != null) {
            Surface(
                color = if (uiState.isErrorBanner) MyStoreColors.DangerRed else MyStoreColors.AtelierEmerald,
                shadowElevation = 4.dp,
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier
                        .statusBarsPadding()
                        .padding(horizontal = 16.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = uiState.bannerMessage.orEmpty(),
                        color = Color.White,
                        style = MaterialTheme.typography.bodySmall,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f)
                    )
                    TextButton(onClick = { viewModel.clearBanner() }) {
                        Text("إغلاق", color = Color.White, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        NavHost(
            navController = navController,
            startDestination = "home",
            modifier = Modifier.weight(1f)
        ) {
            composable("home") {
                WorkerHomeScreen(
                    workerName = workerName,
                    uiState = uiState,
                    logoResId = logoResId,
                    isAdminOperating = isAdminOperating,
                    onSwitchToAdminDashboard = onSwitchToAdminDashboard,
                    onRefresh = { viewModel.refreshAll() },
                    onNavigate = { navController.navigate(it) },
                    onLogout = onLogout
                )
            }
            composable("unified_order") {
                UnifiedOrderScreen(
                    fabrics = uiState.fabrics,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onSubmit = { req -> viewModel.submitUnifiedOrder(req) { navController.popBackStack() } }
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
            composable("bricole") {
                BricoleScreen(
                    fabrics = uiState.fabrics,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onSubmit = { req -> viewModel.submitBricole(req) { navController.popBackStack() } }
                )
            }
            composable("orders") {
                WorkerOrdersScreen(
                    orders = uiState.orders,
                    isSubmitting = uiState.isSubmitting,
                    onBack = { navController.popBackStack() },
                    onMarkReady = { viewModel.markReadyForPickup(it) },
                    onMarkItemReady = { ordId, itemId, afterAlt ->
                        viewModel.markOrderItemReady(ordId, itemId, afterAlt)
                    },
                    onSendItemToAlteration = { ordId, itemId, reason ->
                        viewModel.sendItemToAlteration(ordId, itemId, reason) {}
                    },
                    onRedeliverItem = { ordId, itemId ->
                        viewModel.redeliverAlteredItem(ordId, itemId)
                    },
                    onAddDeposit = { id, amt -> viewModel.addDeposit(id, AddDepositRequest(amt)) {} },
                    onDeliverItems = { id, req -> viewModel.deliverOrderItems(id, req) {} },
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

@Composable
private fun WorkerHomeScreen(
    workerName: String,
    uiState: WorkerUiState,
    logoResId: Int?,
    isAdminOperating: Boolean,
    onSwitchToAdminDashboard: (() -> Unit)?,
    onRefresh: () -> Unit,
    onNavigate: (String) -> Unit,
    onLogout: () -> Unit
) {
    var showLogoutConfirm by remember { mutableStateOf(false) }

    val inProgressCount = remember(uiState.orders) {
        uiState.orders.count { it.status == OrderStatus.IN_PROGRESS || it.inAlterationItemsCount > 0 }
    }
    val readyCount = remember(uiState.orders) {
        uiState.orders.count {
            it.status == OrderStatus.READY_FOR_PICKUP || it.status == OrderStatus.PARTIALLY_DELIVERED
        }
    }
    val openDebtsCount = remember(uiState.debts) {
        uiState.debts.count { it.status == DebtStatus.OPEN || it.status == DebtStatus.PARTIALLY_PAID }
    }

    val actions = remember(inProgressCount, readyCount, openDebtsCount, uiState.readyMade) {
        val rmInStock = uiState.readyMade.count { it.status == ReadyMadeStatus.IN_STOCK }
        listOf(
            QuickAction(
                route = "orders",
                label = "الطلبات والتسليم",
                subtitle = "قطعة بقطعة، تعديل، وحجز",
                icon = Icons.Default.LocalShipping,
                iconBg = MyStoreColors.SapphireSoft,
                iconTint = MyStoreColors.Sapphire,
                badgeCount = uiState.orders.count {
                    it.status == OrderStatus.IN_PROGRESS ||
                        it.status == OrderStatus.READY_FOR_PICKUP ||
                        it.status == OrderStatus.PARTIALLY_DELIVERED ||
                        it.inAlterationItemsCount > 0
                }
            ),
            QuickAction(
                route = "fabric_sale",
                label = "بيع قماش فقط",
                subtitle = "بيع مباشر بالمتر",
                icon = Icons.Default.PointOfSale,
                iconBg = MyStoreColors.EmeraldSoft,
                iconTint = MyStoreColors.AtelierEmerald
            ),
            QuickAction(
                route = "bricole",
                label = "بريكول سريع",
                subtitle = "تصليح وتسليم فوري",
                icon = Icons.Default.Build,
                iconBg = MyStoreColors.ChampagneSoft,
                iconTint = Color(0xFF926916)
            ),
            QuickAction(
                route = "ready_made",
                label = "العبايات الجاهزة",
                subtitle = "بيع وإنتاج جاهز ($rmInStock)",
                icon = Icons.Default.Checkroom,
                iconBg = MyStoreColors.PlumSoft,
                iconTint = MyStoreColors.Plum
            ),
            QuickAction(
                route = "debts",
                label = "الديون (الكريدي)",
                subtitle = "تحصيل الذمم المفتوحة",
                icon = Icons.Default.AccountBalanceWallet,
                iconBg = MyStoreColors.AmberSoft,
                iconTint = MyStoreColors.WarningAmber,
                badgeCount = openDebtsCount
            ),
            QuickAction(
                route = "expenses",
                label = "مصروف يومي",
                subtitle = "خيط، لوازم، نقل",
                icon = Icons.AutoMirrored.Filled.ReceiptLong,
                iconBg = MyStoreColors.RoseSoft,
                iconTint = MyStoreColors.DangerRed
            ),
            QuickAction(
                route = "tailor_advance",
                label = "سلفة لخياط",
                subtitle = "تسبيق موثق من الصندوق",
                icon = Icons.Default.Payments,
                iconBg = MyStoreColors.ChampagneSoft,
                iconTint = MyStoreColors.ChampagneGold
            )
        )
    }

    LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        contentPadding = PaddingValues(bottom = 28.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        modifier = Modifier
            .fillMaxSize()
            .background(MyStoreColors.WarmAlabaster)
            .navigationBarsPadding()
    ) {
        // Curved Obsidian Hero Header (Full Width)
        item(span = { GridItemSpan(2) }) {
            Surface(
                shape = RoundedCornerShape(bottomStart = 28.dp, bottomEnd = 28.dp),
                color = Color.Transparent,
                shadowElevation = 8.dp,
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(
                            Brush.verticalGradient(
                                listOf(MyStoreColors.Obsidian, Color(0xFF162535))
                            )
                        )
                        .statusBarsPadding()
                        .padding(horizontal = 18.dp, vertical = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        if (logoResId != null) {
                            Surface(
                                shape = CircleShape,
                                color = Color(0xFFEDEFF1),
                                border = BorderStroke(1.5.dp, MyStoreColors.ChampagneGold),
                                modifier = Modifier.size(46.dp)
                            ) {
                                Image(
                                    painter = painterResource(id = logoResId),
                                    contentDescription = "الفاخر",
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .clip(CircleShape)
                                )
                            }
                        }
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "مرحباً، $workerName",
                                color = Color.White,
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.ExtraBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                text = "بوتيك الفاخر • نقطة الاستقبال والبيع",
                                color = MyStoreColors.ChampagneGold,
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        Surface(
                            onClick = onRefresh,
                            shape = CircleShape,
                            color = Color.White.copy(alpha = 0.12f),
                            modifier = Modifier.size(38.dp)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(Icons.Default.Refresh, "تحديث", tint = Color.White, modifier = Modifier.size(20.dp))
                            }
                        }
                        Surface(
                            onClick = { showLogoutConfirm = true },
                            shape = CircleShape,
                            color = MyStoreColors.DangerRed.copy(alpha = 0.22f),
                            modifier = Modifier.size(38.dp)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(
                                    Icons.AutoMirrored.Filled.Logout,
                                    "خروج",
                                    tint = Color(0xFFFCA5A5),
                                    modifier = Modifier.size(18.dp)
                                )
                            }
                        }
                    }

                    // Gold Banner when Admin is operating the shop counter as Worker
                    if (isAdminOperating && onSwitchToAdminDashboard != null) {
                        Surface(
                            shape = RoundedCornerShape(14.dp),
                            color = MyStoreColors.ChampagneGold.copy(alpha = 0.18f),
                            border = BorderStroke(1.dp, MyStoreColors.ChampagneGold.copy(alpha = 0.65f)),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    modifier = Modifier.weight(1f)
                                ) {
                                    Icon(
                                        Icons.Default.AdminPanelSettings,
                                        null,
                                        tint = MyStoreColors.ChampagneGold,
                                        modifier = Modifier.size(18.dp)
                                    )
                                    Text(
                                        "وضع المدير: تعمل الآن كعامل",
                                        color = Color.White,
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.Bold
                                    )
                                }
                                TextButton(
                                    onClick = onSwitchToAdminDashboard,
                                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp)
                                ) {
                                    Text(
                                        "لوحة المدير ◄",
                                        color = MyStoreColors.ChampagneGold,
                                        fontWeight = FontWeight.ExtraBold,
                                        style = MaterialTheme.typography.labelMedium
                                    )
                                }
                            }
                        }
                    }

                    // 3 Live Clickable Mini-Stats
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        HeaderStatPill("قيد التفصيل", inProgressCount, Color(0xFF93C5FD), Modifier.weight(1f)) {
                            onNavigate("orders")
                        }
                        HeaderStatPill("جاهز للتسليم", readyCount, Color(0xFF6EE7B7), Modifier.weight(1f)) {
                            onNavigate("orders")
                        }
                        HeaderStatPill("كريدي مفتوح", openDebtsCount, MyStoreColors.ChampagneGold, Modifier.weight(1f)) {
                            onNavigate("debts")
                        }
                    }

                    if (uiState.isLoading) {
                        LinearProgressIndicator(
                            color = MyStoreColors.ChampagneGold,
                            trackColor = Color.White.copy(alpha = 0.12f),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(4.dp))
                        )
                    }
                }
            }
        }

        // Featured Full-Width CTA Card: Unified Mixed Order
        item(span = { GridItemSpan(2) }) {
            Surface(
                onClick = { onNavigate("unified_order") },
                shape = RoundedCornerShape(22.dp),
                color = Color.Transparent,
                shadowElevation = 6.dp,
                modifier = Modifier
                    .padding(horizontal = 16.dp)
                    .padding(top = 6.dp)
                    .fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(
                            Brush.horizontalGradient(
                                listOf(MyStoreColors.AtelierEmerald, Color(0xFF0A473C))
                            )
                        )
                        .padding(horizontal = 18.dp, vertical = 18.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = MyStoreColors.ChampagneGold,
                        modifier = Modifier.size(54.dp)
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                Icons.Default.AddShoppingCart,
                                contentDescription = null,
                                tint = MyStoreColors.Obsidian,
                                modifier = Modifier.size(28.dp)
                            )
                        }
                    }
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(
                            text = "طلب زبون جديد (كوموند شامل)",
                            color = Color.White,
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Black
                        )
                        Text(
                            text = "قماش المحل • قماش الزبون • بريكول في طلب واحد",
                            color = Color.White.copy(alpha = 0.85f),
                            style = MaterialTheme.typography.bodySmall
                        )
                    }
                    Icon(
                        Icons.Default.ChevronLeft,
                        contentDescription = null,
                        tint = MyStoreColors.ChampagneGold,
                        modifier = Modifier.size(26.dp)
                    )
                }
            }
        }

        // Section Label
        item(span = { GridItemSpan(2) }) {
            Text(
                text = "العمليات اليومية",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.ExtraBold,
                color = MyStoreColors.MutedInk,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 2.dp)
            )
        }

        // Stylized 2-Column Action Grid
        items(actions, key = { it.route }) { act ->
            val startPad = if (actions.indexOf(act) % 2 == 0) 16.dp else 0.dp
            val endPad = if (actions.indexOf(act) % 2 == 1) 16.dp else 0.dp
            Surface(
                onClick = { onNavigate(act.route) },
                shape = RoundedCornerShape(20.dp),
                color = MyStoreColors.IvoryCard,
                border = BorderStroke(1.dp, MyStoreColors.WarmBorder),
                shadowElevation = 2.dp,
                modifier = Modifier
                    .padding(start = startPad, end = endPad)
                    .height(128.dp)
                    .fillMaxWidth()
            ) {
                Box(modifier = Modifier.fillMaxSize().padding(14.dp)) {
                    if (act.badgeCount > 0) {
                        ElfakherStatusBadge(
                            label = "${act.badgeCount}",
                            containerColor = act.iconTint,
                            contentColor = Color.White,
                            modifier = Modifier.align(Alignment.TopEnd)
                        )
                    }
                    Column(
                        modifier = Modifier.fillMaxSize(),
                        verticalArrangement = Arrangement.SpaceBetween
                    ) {
                        Surface(
                            shape = RoundedCornerShape(14.dp),
                            color = act.iconBg,
                            modifier = Modifier.size(46.dp)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(
                                    act.icon,
                                    contentDescription = null,
                                    tint = act.iconTint,
                                    modifier = Modifier.size(24.dp)
                                )
                            }
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = act.label,
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.ExtraBold,
                                color = MyStoreColors.SlateInk,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                text = act.subtitle,
                                style = MaterialTheme.typography.labelSmall,
                                color = MyStoreColors.MutedInk,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }
        }
    }

    if (showLogoutConfirm) {
        AlertDialog(
            onDismissRequest = { showLogoutConfirm = false },
            shape = RoundedCornerShape(22.dp),
            title = { Text("تسجيل الخروج", fontWeight = FontWeight.ExtraBold) },
            text = { Text("هل تريد إنهاء الجلسة وتسجيل الخروج من هذا الجهاز؟") },
            confirmButton = {
                Button(
                    colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.DangerRed),
                    onClick = { showLogoutConfirm = false; onLogout() }
                ) { Text("خروج", fontWeight = FontWeight.Bold) }
            },
            dismissButton = {
                TextButton(onClick = { showLogoutConfirm = false }) { Text("إلغاء") }
            }
        )
    }
}

@Composable
private fun HeaderStatPill(
    label: String,
    count: Int,
    accent: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(14.dp),
        color = Color.White.copy(alpha = 0.08f),
        border = BorderStroke(1.dp, Color.White.copy(alpha = 0.14f)),
        modifier = modifier
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(2.dp)
        ) {
            Text(
                text = "$count",
                color = accent,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Black
            )
            Text(
                text = label,
                color = Color.White.copy(alpha = 0.85f),
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1
            )
        }
    }
}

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
                title = "بريكول سريع / تعديلات",
                subtitle = "تصليح وتسليم فوري أو بالعربون",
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
            ElfakherSectionCard(
                title = "تفاصيل البريكول",
                icon = Icons.Default.Build,
                accentColor = MyStoreColors.ChampagneGold
            ) {
                OutlinedTextField(
                    value = customerName,
                    onValueChange = { customerName = it },
                    label = { Text("اسم الزبون *") },
                    singleLine = true,
                    shape = fieldShape,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = description,
                    onValueChange = { description = it },
                    label = { Text("وصف التعديل *") },
                    shape = fieldShape,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )
                DzdAmountField(
                    value = tailoringStr,
                    onValueChange = { tailoringStr = it },
                    label = "تكلفة العمل / الخياطة (دج)"
                )
            }

            ElfakherSectionCard(
                title = "قماش إضافي (اختياري)",
                icon = Icons.Default.Texture,
                accentColor = MyStoreColors.AtelierEmerald
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text("إضافة قطعة قماش من المحل", fontWeight = FontWeight.SemiBold)
                    Switch(checked = useFabric, onCheckedChange = { useFabric = it })
                }
                if (useFabric) {
                    FabricPickerStrip(
                        fabrics = fabrics,
                        selectedFabric = selectedFabric,
                        onSelect = { selectedFabric = it }
                    )
                    MetersInputField(
                        value = metersStr,
                        onValueChange = { r, c -> metersStr = r; parsedCm = c },
                        label = "الأمتار المطلوبة (مثلاً 0.5)"
                    )
                }
            }

            ElfakherSectionCard(
                title = "الدفع والتسليم",
                icon = Icons.Default.Payments,
                accentColor = MyStoreColors.Sapphire
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text("تسليم وقبض فوري الآن", fontWeight = FontWeight.SemiBold)
                    Switch(checked = immediate, onCheckedChange = { immediate = it })
                }
                if (!immediate) {
                    DzdAmountField(
                        value = depositStr,
                        onValueChange = { depositStr = it },
                        label = "العربون المقبوض (دج)"
                    )
                }
            }

            ElfakherPrimaryButton(
                text = if (isSubmitting) "جارٍ الحفظ..." else "تسجيل البريكول",
                icon = Icons.Default.CheckCircle,
                isLoading = isSubmitting,
                enabled = customerName.trim().length >= 2 && description.trim().length >= 2 &&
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
                }
            )
        }
    }
}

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
                title = "بيع قماش مباشر",
                subtitle = "حساب فوري بالمتر وخصم مباشر من المخزون",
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
            ElfakherSectionCard(
                title = "اختيار القماش والمقاس (${fabrics.size})",
                icon = Icons.Default.PointOfSale,
                accentColor = MyStoreColors.AtelierEmerald
            ) {
                FabricPickerStrip(
                    fabrics = fabrics,
                    selectedFabric = selectedFabric,
                    onSelect = { selectedFabric = it }
                )
                MetersInputField(
                    value = metersStr,
                    onValueChange = { r, c -> metersStr = r; parsedCm = c },
                    showQuickPresets = true
                )
            }

            ElfakherSectionCard(
                title = "الزبون والتخفيض (اختياري)",
                icon = Icons.Default.LocalOffer,
                accentColor = MyStoreColors.ChampagneGold
            ) {
                DzdAmountField(
                    value = discountStr,
                    onValueChange = { discountStr = it },
                    label = "تخفيض صريح (يُسجل باسمك)"
                )
                if (discount > 0L) {
                    OutlinedTextField(
                        value = discountReason,
                        onValueChange = { discountReason = it },
                        label = { Text("سبب التخفيض (إجباري)") },
                        shape = fieldShape,
                        colors = fieldColors,
                        modifier = Modifier.fillMaxWidth()
                    )
                }
                OutlinedTextField(
                    value = customerName,
                    onValueChange = { customerName = it },
                    label = { Text("اسم الزبون (اختياري)") },
                    singleLine = true,
                    shape = fieldShape,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )
            }

            Surface(
                shape = RoundedCornerShape(20.dp),
                color = MyStoreColors.Obsidian,
                border = BorderStroke(1.5.dp, MyStoreColors.ChampagneGold.copy(alpha = 0.55f)),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text("السعر قبل التخفيض", color = Color.White.copy(alpha = 0.78f))
                        Text(AlgerianMoneyFormatter.formatDzd(gross), color = Color.White, fontWeight = FontWeight.Bold)
                    }
                    if (discount > 0L) {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text("التخفيض", color = Color(0xFFFCA5A5))
                            Text("-${AlgerianMoneyFormatter.formatDzd(discount)}", color = Color(0xFFFCA5A5), fontWeight = FontWeight.Bold)
                        }
                    }
                    HorizontalDivider(color = Color.White.copy(alpha = 0.16f))
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("الصافي المطلوب نقداً", color = Color.White, fontWeight = FontWeight.Bold)
                        Text(
                            AlgerianMoneyFormatter.formatDzd(net),
                            style = MaterialTheme.typography.titleLarge,
                            color = MyStoreColors.ChampagneGold,
                            fontWeight = FontWeight.Black
                        )
                    }
                }
            }

            ElfakherPrimaryButton(
                text = if (isSubmitting) "جارٍ الحفظ..." else "تأكيد البيع وإدخال الصندوق",
                icon = Icons.Default.CheckCircle,
                isLoading = isSubmitting,
                enabled = selectedFabric != null && parsedCm != null && gross > 0L &&
                    (discount == 0L || discountReason.trim().length >= 3),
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
                }
            )
        }
    }
}

@Composable
private fun WorkerOrdersScreen(
    orders: List<WorkerOrderDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onMarkReady: (String) -> Unit,
    onMarkItemReady: (String, String, Boolean) -> Unit,
    onSendItemToAlteration: (String, String, String) -> Unit,
    onRedeliverItem: (String, String) -> Unit,
    onAddDeposit: (String, Long) -> Unit,
    onDeliverItems: (String, DeliverOrderItemsRequest) -> Unit,
    onCancel: (String, CancelOrderRequest) -> Unit
) {
    var searchQuery by remember { mutableStateOf("") }
    // null = ALL; OrderStatus = status filter; alterationOnly = true filters orders with items in alteration
    var statusFilter by remember { mutableStateOf<OrderStatus?>(null) }
    var alterationOnly by remember { mutableStateOf(false) }
    var deliverTarget by remember { mutableStateOf<WorkerOrderDto?>(null) }
    var cancelTarget by remember { mutableStateOf<WorkerOrderDto?>(null) }
    var depositTarget by remember { mutableStateOf<WorkerOrderDto?>(null) }
    var alterationTarget by remember { mutableStateOf<Pair<WorkerOrderDto, WorkerOrderItemDto>?>(null) }
    var extraDepStr by remember { mutableStateOf("") }

    val alterationOrdersCount = remember(orders) {
        orders.count { it.inAlterationItemsCount > 0 || it.items.any { i -> i.isDelivered && i.itemStatus == OrderItemStatus.READY } }
    }
    val partialOrdersCount = remember(orders) {
        orders.count { it.status == OrderStatus.PARTIALLY_DELIVERED }
    }

    val filtered = remember(orders, searchQuery, statusFilter, alterationOnly) {
        orders.filter { ord ->
            val matchStatus = when {
                alterationOnly -> ord.inAlterationItemsCount > 0 ||
                    ord.items.any { i -> i.isDelivered && i.itemStatus == OrderItemStatus.READY }
                statusFilter != null -> ord.status == statusFilter
                else -> true
            }
            val q = searchQuery.trim()
            val matchQuery = q.isEmpty() ||
                ord.customerName.contains(q, ignoreCase = true) ||
                (ord.customerPhone?.contains(q) == true) ||
                ord.orderNumber.toString().contains(q)
            matchStatus && matchQuery
        }
    }

    Scaffold(
        containerColor = MyStoreColors.WarmAlabaster,
        topBar = {
            ElfakherHeaderBar(
                title = "الطلبات والتسليم",
                subtitle = "${filtered.size} طلب معروض",
                onBack = onBack
            )
        }
    ) { pad ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(pad)
                .navigationBarsPadding()
        ) {
            // Search & Arabic Status Filter Bar
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedTextField(
                    value = searchQuery,
                    onValueChange = { searchQuery = it },
                    placeholder = { Text("ابحث باسم الزبون، الهاتف، أو رقم الطلب...") },
                    leadingIcon = { Icon(Icons.Default.Search, null, tint = MyStoreColors.AtelierEmerald) },
                    singleLine = true,
                    shape = RoundedCornerShape(14.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = MyStoreColors.IvoryCard,
                        unfocusedContainerColor = MyStoreColors.IvoryCard,
                        focusedBorderColor = MyStoreColors.AtelierEmerald,
                        unfocusedBorderColor = MyStoreColors.WarmBorder
                    ),
                    modifier = Modifier.fillMaxWidth()
                )
                LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    item {
                        FilterChip(
                            selected = statusFilter == null && !alterationOnly,
                            onClick = { statusFilter = null; alterationOnly = false },
                            label = { Text("الكل (${orders.size})") }
                        )
                    }
                    item {
                        FilterChip(
                            selected = statusFilter == OrderStatus.PARTIALLY_DELIVERED && !alterationOnly,
                            onClick = { statusFilter = OrderStatus.PARTIALLY_DELIVERED; alterationOnly = false },
                            label = {
                                Text(
                                    if (partialOrdersCount > 0) "محجوز / جزئي ($partialOrdersCount)"
                                    else "محجوز / جزئي"
                                )
                            }
                        )
                    }
                    item {
                        FilterChip(
                            selected = alterationOnly,
                            onClick = { alterationOnly = true; statusFilter = null },
                            label = {
                                Text(
                                    if (alterationOrdersCount > 0) "قيد التعديل ($alterationOrdersCount)"
                                    else "قيد التعديل"
                                )
                            }
                        )
                    }
                    items(
                        listOf(
                            OrderStatus.IN_PROGRESS,
                            OrderStatus.READY_FOR_PICKUP,
                            OrderStatus.DELIVERED,
                            OrderStatus.CANCELLED
                        )
                    ) { st ->
                        FilterChip(
                            selected = statusFilter == st && !alterationOnly,
                            onClick = { statusFilter = st; alterationOnly = false },
                            label = { Text(st.labelAr) }
                        )
                    }
                }
            }

            if (filtered.isEmpty()) {
                EmptyStateCard(
                    icon = Icons.Default.Inbox,
                    title = "لا توجد طلبات مطابقة",
                    subtitle = "اضغط على «طلب زبون جديد» من الرئيسية لإضافة طلب."
                )
            } else {
                LazyColumn(
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    items(filtered, key = { it.id }) { ord ->
                        val (stBg, stInk) = when (ord.status) {
                            OrderStatus.IN_PROGRESS -> MyStoreColors.SapphireSoft to MyStoreColors.Sapphire
                            OrderStatus.READY_FOR_PICKUP -> MyStoreColors.EmeraldSoft to MyStoreColors.AtelierEmerald
                            OrderStatus.PARTIALLY_DELIVERED -> MyStoreColors.ChampagneSoft to MyStoreColors.Obsidian
                            OrderStatus.DELIVERED -> Color(0xFFE2E8F0) to MyStoreColors.SlateInk
                            OrderStatus.CANCELLED -> MyStoreColors.RoseSoft to MyStoreColors.DangerRed
                        }

                        val isOpenOrder = ord.status == OrderStatus.IN_PROGRESS ||
                            ord.status == OrderStatus.READY_FOR_PICKUP ||
                            ord.status == OrderStatus.PARTIALLY_DELIVERED
                        val undeliveredCount = ord.items.count {
                            !it.isDelivered && it.itemStatus != OrderItemStatus.CANCELLED
                        }
                        val hasInProgressItems = ord.items.any {
                            it.itemStatus == OrderItemStatus.IN_PROGRESS
                        }
                        val hasDeliverableItems = ord.items.any {
                            !it.isDelivered &&
                                (it.itemStatus == OrderItemStatus.IN_PROGRESS || it.itemStatus == OrderItemStatus.READY)
                        }

                        ElfakherSectionCard {
                            // Header Row
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    Text(
                                        "#${ord.orderNumber} — ${ord.customerName}",
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.ExtraBold,
                                        color = MyStoreColors.SlateInk
                                    )
                                    val phonePart = ord.customerPhone?.takeIf { it.isNotBlank() }?.let { " • $it" }.orEmpty()
                                    Text(
                                        "${ord.orderType.labelAr}$phonePart",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MyStoreColors.MutedInk
                                    )
                                }
                                Column(
                                    horizontalAlignment = Alignment.End,
                                    verticalArrangement = Arrangement.spacedBy(4.dp)
                                ) {
                                    ElfakherStatusBadge(
                                        label = ord.status.labelAr,
                                        containerColor = stBg,
                                        contentColor = stInk
                                    )
                                    if (ord.items.size > 1 && isOpenOrder) {
                                        val progressLabel = when {
                                            ord.deliveredItemsCount > 0 ->
                                                "أُخذ ${ord.deliveredItemsCount}/${ord.items.size} • باقي $undeliveredCount"
                                            ord.readyItemsCount > 0 ->
                                                "جاهز ${ord.readyItemsCount}/${ord.items.size}"
                                            else -> null
                                        }
                                        progressLabel?.let {
                                            Text(
                                                it,
                                                style = MaterialTheme.typography.labelSmall,
                                                fontWeight = FontWeight.Bold,
                                                color = MyStoreColors.AtelierEmerald
                                            )
                                        }
                                    }
                                }
                            }

                            // Layaway Hold Banner when Partially Delivered
                            if (ord.status == OrderStatus.PARTIALLY_DELIVERED) {
                                Surface(
                                    color = MyStoreColors.ChampagneSoft,
                                    shape = RoundedCornerShape(12.dp),
                                    border = BorderStroke(1.dp, MyStoreColors.ChampagneGold.copy(alpha = 0.5f)),
                                    modifier = Modifier.fillMaxWidth()
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Text(
                                            text = ord.holdUntilDate?.let { "قطع محجوزة • الموعد: $it" }
                                                ?: "قطع محجوزة في المحل بانتظار التكملة",
                                            style = MaterialTheme.typography.labelSmall,
                                            fontWeight = FontWeight.ExtraBold,
                                            color = MyStoreColors.Obsidian
                                        )
                                        Text(
                                            text = "باقي $undeliveredCount قطعة",
                                            style = MaterialTheme.typography.labelSmall,
                                            fontWeight = FontWeight.Bold,
                                            color = MyStoreColors.AtelierEmerald
                                        )
                                    }
                                }
                            }

                            // Per-Item Interactive Cards (Ready per piece / Alteration / Redeliver)
                            if (ord.items.isNotEmpty()) {
                                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                    ord.items.forEach { item ->
                                        val (kb, ki) = itemKindColors(item.itemKind)
                                        val (itemStLabel, itemStBg, itemStInk) = when {
                                            item.itemStatus == OrderItemStatus.READY && item.isDelivered ->
                                                Triple("جاهزة بعد التعديل", MyStoreColors.SapphireSoft, MyStoreColors.Sapphire)
                                            item.itemStatus == OrderItemStatus.IN_ALTERATION ->
                                                Triple(
                                                    if (item.isDelivered) "تعديل (بعد الاستلام)" else "قيد التعديل",
                                                    MyStoreColors.AmberSoft,
                                                    MyStoreColors.WarningAmber
                                                )
                                            item.itemStatus == OrderItemStatus.READY ->
                                                Triple("جاهز", MyStoreColors.EmeraldSoft, MyStoreColors.AtelierEmerald)
                                            item.itemStatus == OrderItemStatus.DELIVERED ->
                                                Triple("مُسلّم", Color(0xFFE2E8F0), MyStoreColors.SlateInk)
                                            item.itemStatus == OrderItemStatus.CANCELLED ->
                                                Triple("ملغى", MyStoreColors.RoseSoft, MyStoreColors.DangerRed)
                                            else ->
                                                Triple("قيد التنفيذ", MyStoreColors.SapphireSoft, MyStoreColors.Sapphire)
                                        }

                                        Surface(
                                            color = MyStoreColors.InputFill,
                                            shape = RoundedCornerShape(12.dp),
                                            border = BorderStroke(
                                                1.dp,
                                                if (item.itemStatus == OrderItemStatus.IN_ALTERATION)
                                                    MyStoreColors.WarningAmber.copy(alpha = 0.45f)
                                                else MyStoreColors.WarmBorder
                                            ),
                                            modifier = Modifier.fillMaxWidth()
                                        ) {
                                            Column(
                                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                                                verticalArrangement = Arrangement.spacedBy(5.dp)
                                            ) {
                                                Row(
                                                    modifier = Modifier.fillMaxWidth(),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                                                ) {
                                                    ElfakherStatusBadge(item.itemKind.labelAr, kb, ki)
                                                    Text(
                                                        text = item.description,
                                                        style = MaterialTheme.typography.bodySmall,
                                                        fontWeight = FontWeight.Bold,
                                                        color = MyStoreColors.SlateInk,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis,
                                                        modifier = Modifier.weight(1f)
                                                    )
                                                    ElfakherStatusBadge(itemStLabel, itemStBg, itemStInk)
                                                }

                                                if (item.itemStatus == OrderItemStatus.IN_ALTERATION && !item.lastAlterationNote.isNullOrBlank()) {
                                                    Text(
                                                        text = "ملاحظة التعديل: ${item.lastAlterationNote}",
                                                        style = MaterialTheme.typography.labelSmall,
                                                        color = MyStoreColors.WarningAmber,
                                                        fontWeight = FontWeight.Bold
                                                    )
                                                }

                                                // Compact Per-Piece Action Row
                                                Row(
                                                    modifier = Modifier.fillMaxWidth(),
                                                    horizontalArrangement = Arrangement.SpaceBetween,
                                                    verticalAlignment = Alignment.CenterVertically
                                                ) {
                                                    val pieceTotal = item.fabricSaleTotalDzd + item.tailoringPriceDzd
                                                    Text(
                                                        text = AlgerianMoneyFormatter.formatDzd(pieceTotal),
                                                        style = MaterialTheme.typography.labelSmall,
                                                        fontWeight = FontWeight.ExtraBold,
                                                        color = MyStoreColors.MutedInk
                                                    )

                                                    when {
                                                        item.itemStatus == OrderItemStatus.IN_PROGRESS && ord.status != OrderStatus.CANCELLED -> {
                                                            FilledTonalButton(
                                                                enabled = !isSubmitting,
                                                                onClick = { onMarkItemReady(ord.id, item.id, false) },
                                                                shape = RoundedCornerShape(10.dp),
                                                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp),
                                                                modifier = Modifier.height(30.dp),
                                                                colors = ButtonDefaults.filledTonalButtonColors(
                                                                    containerColor = MyStoreColors.EmeraldSoft,
                                                                    contentColor = MyStoreColors.AtelierEmerald
                                                                )
                                                            ) {
                                                                Text("جاهز ✓", style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.ExtraBold)
                                                            }
                                                        }
                                                        item.itemStatus == OrderItemStatus.READY && !item.isDelivered -> {
                                                            OutlinedButton(
                                                                enabled = !isSubmitting,
                                                                onClick = { alterationTarget = ord to item },
                                                                shape = RoundedCornerShape(10.dp),
                                                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp),
                                                                modifier = Modifier.height(30.dp),
                                                                border = BorderStroke(1.dp, MyStoreColors.WarningAmber.copy(alpha = 0.55f))
                                                            ) {
                                                                Text("إرجاع للتعديل", style = MaterialTheme.typography.labelSmall, color = MyStoreColors.WarningAmber, fontWeight = FontWeight.Bold)
                                                            }
                                                        }
                                                        item.itemStatus == OrderItemStatus.IN_ALTERATION -> {
                                                            FilledTonalButton(
                                                                enabled = !isSubmitting,
                                                                onClick = { onMarkItemReady(ord.id, item.id, true) },
                                                                shape = RoundedCornerShape(10.dp),
                                                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp),
                                                                modifier = Modifier.height(30.dp),
                                                                colors = ButtonDefaults.filledTonalButtonColors(
                                                                    containerColor = MyStoreColors.EmeraldSoft,
                                                                    contentColor = MyStoreColors.AtelierEmerald
                                                                )
                                                            ) {
                                                                Text("انتهى التعديل ✓", style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.ExtraBold)
                                                            }
                                                        }
                                                        item.itemStatus == OrderItemStatus.READY && item.isDelivered -> {
                                                            Button(
                                                                enabled = !isSubmitting,
                                                                onClick = { onRedeliverItem(ord.id, item.id) },
                                                                shape = RoundedCornerShape(10.dp),
                                                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp),
                                                                modifier = Modifier.height(30.dp),
                                                                colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.Sapphire)
                                                            ) {
                                                                Text("إعادة التسليم ✓", style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.ExtraBold)
                                                            }
                                                        }
                                                        item.itemStatus == OrderItemStatus.DELIVERED -> {
                                                            TextButton(
                                                                enabled = !isSubmitting,
                                                                onClick = { alterationTarget = ord to item },
                                                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
                                                                modifier = Modifier.height(28.dp)
                                                            ) {
                                                                Text("رجعت للتعديل", style = MaterialTheme.typography.labelSmall, color = MyStoreColors.WarningAmber, fontWeight = FontWeight.Bold)
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Financial Summary Bar
                            Surface(
                                color = MyStoreColors.InputFill,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Row(
                                    modifier = Modifier.padding(10.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    MiniMoneyCol(
                                        if (ord.status == OrderStatus.PARTIALLY_DELIVERED) "الباقي بالمحل" else "الإجمالي",
                                        if (ord.status == OrderStatus.PARTIALLY_DELIVERED) ord.remainingItemsTotalDzd else ord.totalAmountDzd,
                                        MyStoreColors.SlateInk
                                    )
                                    MiniMoneyCol(
                                        if (ord.status == OrderStatus.PARTIALLY_DELIVERED) "عربون متبقي" else "العربون",
                                        if (isOpenOrder) ord.unappliedDepositDzd else ord.depositPaidDzd,
                                        MyStoreColors.AtelierEmerald
                                    )
                                    MiniMoneyCol(
                                        "المتبقي للدفع",
                                        ord.remainingBeforeDeliveryDzd,
                                        if (ord.remainingBeforeDeliveryDzd > 0L) MyStoreColors.WarningAmber else MyStoreColors.AtelierEmerald
                                    )
                                }
                            }

                            // Order-Level Actions Bar
                            if (isOpenOrder) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    if (hasInProgressItems) {
                                        OutlinedButton(
                                            enabled = !isSubmitting,
                                            onClick = { onMarkReady(ord.id) },
                                            shape = RoundedCornerShape(12.dp),
                                            contentPadding = PaddingValues(horizontal = 9.dp, vertical = 6.dp)
                                        ) { Text("تجهيز الكل", style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold) }
                                    }
                                    OutlinedButton(
                                        enabled = !isSubmitting,
                                        onClick = { depositTarget = ord; extraDepStr = "" },
                                        shape = RoundedCornerShape(12.dp),
                                        contentPadding = PaddingValues(horizontal = 9.dp, vertical = 6.dp)
                                    ) { Text("+ دفعة", style = MaterialTheme.typography.labelMedium) }
                                    Button(
                                        enabled = !isSubmitting && hasDeliverableItems,
                                        onClick = { deliverTarget = ord },
                                        shape = RoundedCornerShape(12.dp),
                                        colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald),
                                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                                    ) {
                                        Text(
                                            if (undeliveredCount > 1) "تسليم / جزئي" else "تسليم",
                                            style = MaterialTheme.typography.labelMedium,
                                            fontWeight = FontWeight.Bold
                                        )
                                    }
                                    Spacer(Modifier.weight(1f))
                                    TextButton(
                                        enabled = !isSubmitting,
                                        onClick = { cancelTarget = ord },
                                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 4.dp)
                                    ) {
                                        Text(
                                            if (ord.status == OrderStatus.PARTIALLY_DELIVERED) "إلغاء الباقي" else "إلغاء",
                                            color = MyStoreColors.DangerRed,
                                            style = MaterialTheme.typography.labelMedium,
                                            fontWeight = FontWeight.Bold
                                        )
                                    }
                                }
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
            onConfirm = { req -> onDeliverItems(ord.id, req); deliverTarget = null }
        )
    }
    alterationTarget?.let { (ord, item) ->
        ItemAlterationDialog(
            orderNumber = ord.orderNumber,
            item = item,
            isSubmitting = isSubmitting,
            onDismiss = { alterationTarget = null },
            onConfirm = { reason ->
                onSendItemToAlteration(ord.id, item.id, reason)
                alterationTarget = null
            }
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
            shape = RoundedCornerShape(22.dp),
            containerColor = MyStoreColors.IvoryCard,
            title = { Text("إضافة دفعة عربون — طلب #${ord.orderNumber}", fontWeight = FontWeight.ExtraBold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "المتبقي على القطع الموجودة في المحل: ${AlgerianMoneyFormatter.formatDzd(ord.remainingBeforeDeliveryDzd)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MyStoreColors.MutedInk
                    )
                    DzdAmountField(
                        value = extraDepStr,
                        onValueChange = { extraDepStr = it },
                        label = "مبلغ الدفعة الإضافية"
                    )
                }
            },
            confirmButton = {
                Button(
                    enabled = (extraDepStr.toLongOrNull() ?: 0L) > 0L && !isSubmitting,
                    colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald),
                    onClick = { onAddDeposit(ord.id, extraDepStr.toLong()); depositTarget = null }
                ) { Text("تأكيد", fontWeight = FontWeight.Bold) }
            },
            dismissButton = { TextButton(onClick = { depositTarget = null }) { Text("إلغاء") } }
        )
    }
}

@Composable
private fun MiniMoneyCol(label: String, amount: Long, color: Color) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(label, style = MaterialTheme.typography.labelSmall, color = MyStoreColors.MutedInk)
        Text(
            AlgerianMoneyFormatter.formatDzd(amount),
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.ExtraBold,
            color = color
        )
    }
}

@Composable
private fun EmptyStateCard(icon: ImageVector, title: String, subtitle: String) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(24.dp),
        contentAlignment = Alignment.Center
    ) {
        ElfakherSectionCard {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Surface(
                    shape = CircleShape,
                    color = MyStoreColors.ChampagneSoft,
                    modifier = Modifier.size(58.dp)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(icon, null, tint = MyStoreColors.ChampagneGold, modifier = Modifier.size(28.dp))
                    }
                }
                Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.ExtraBold, color = MyStoreColors.SlateInk)
                Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MyStoreColors.MutedInk)
            }
        }
    }
}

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
        containerColor = MyStoreColors.WarmAlabaster,
        topBar = {
            ElfakherHeaderBar(
                title = "العبايات الجاهزة",
                subtitle = "${abayas.count { it.status == ReadyMadeStatus.IN_STOCK }} متوفرة للبيع",
                onBack = onBack,
                actions = {
                    Surface(
                        onClick = { showProduce = true },
                        shape = RoundedCornerShape(12.dp),
                        color = MyStoreColors.ChampagneGold
                    ) {
                        Text(
                            "+ تحويل من القماش",
                            color = MyStoreColors.Obsidian,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.ExtraBold,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp)
                        )
                    }
                }
            )
        }
    ) { pad ->
        if (abayas.isEmpty()) {
            Box(Modifier.padding(pad)) {
                EmptyStateCard(
                    icon = Icons.Default.Checkroom,
                    title = "لا توجد عبايات جاهزة حالياً",
                    subtitle = "يمكنك تحويل قماش إلى عباية جاهزة أو إدخال الجرد الافتتاحي من لوحة المدير."
                )
            }
        } else {
            LazyColumn(
                modifier = Modifier
                    .padding(pad)
                    .navigationBarsPadding(),
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                items(abayas, key = { it.id }) { ab ->
                    val (bg, ink) = when (ab.status) {
                        ReadyMadeStatus.IN_STOCK -> MyStoreColors.EmeraldSoft to MyStoreColors.AtelierEmerald
                        ReadyMadeStatus.SOLD -> Color(0xFFE2E8F0) to MyStoreColors.SlateInk
                        ReadyMadeStatus.DAMAGED -> MyStoreColors.RoseSoft to MyStoreColors.DangerRed
                    }
                    ElfakherSectionCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    Text(ab.title, fontWeight = FontWeight.ExtraBold, color = MyStoreColors.SlateInk)
                                    ElfakherStatusBadge(ab.status.labelAr, bg, ink)
                                }
                                val lenText = ab.fabricLengthCm?.let { " (${formatCmAsMeters(it.toLong())})" }.orEmpty()
                                Text("${ab.fabricName}$lenText", style = MaterialTheme.typography.bodySmall, color = MyStoreColors.MutedInk)
                                ab.suggestedSalePriceDzd?.let {
                                    Text(
                                        "السعر المقترح: ${AlgerianMoneyFormatter.formatDzd(it)}",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MyStoreColors.AtelierEmerald,
                                        fontWeight = FontWeight.Bold
                                    )
                                }
                            }
                            when (ab.status) {
                                ReadyMadeStatus.IN_STOCK -> Button(
                                    onClick = { sellTarget = ab },
                                    shape = RoundedCornerShape(12.dp),
                                    colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald)
                                ) { Text("بيع", fontWeight = FontWeight.Bold) }
                                ReadyMadeStatus.SOLD -> OutlinedButton(
                                    onClick = { returnTarget = ab },
                                    shape = RoundedCornerShape(12.dp)
                                ) { Text("إرجاع") }
                                ReadyMadeStatus.DAMAGED -> {}
                            }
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
            shape = RoundedCornerShape(22.dp),
            title = { Text("تحويل قماش إلى عباية جاهزة", fontWeight = FontWeight.ExtraBold) },
            text = {
                Column(
                    modifier = Modifier.verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    OutlinedTextField(
                        value = title,
                        onValueChange = { title = it },
                        label = { Text("اسم/موديل العباية *") },
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    )
                    FabricPickerStrip(fabrics = fabrics, selectedFabric = fab, onSelect = { fab = it })
                    MetersInputField(value = metersStr, onValueChange = { r, c -> metersStr = r; cm = c }, showQuickPresets = true)
                    DzdAmountField(value = tailorCost, onValueChange = { tailorCost = it }, label = "تكلفة الخياطة (دج)")
                }
            },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && title.trim().length >= 2 && cm != null,
                    colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald),
                    onClick = {
                        onProduce(ProduceReadyMadeRequest(fab.id, cm!!.value, tailorCost.toLongOrNull() ?: 0L, title.trim()))
                        showProduce = false
                    }
                ) { Text("تحويل للمخزون", fontWeight = FontWeight.Bold) }
            },
            dismissButton = { TextButton(onClick = { showProduce = false }) { Text("إلغاء") } }
        )
    }

    sellTarget?.let { ab ->
        var priceStr by remember { mutableStateOf((ab.suggestedSalePriceDzd ?: 6000L).toString()) }
        AlertDialog(
            onDismissRequest = { sellTarget = null },
            shape = RoundedCornerShape(22.dp),
            title = { Text("بيع العباية: ${ab.title}", fontWeight = FontWeight.ExtraBold) },
            text = { DzdAmountField(value = priceStr, onValueChange = { priceStr = it }, label = "السعر المتفق عليه (نقداً)") },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && (priceStr.toLongOrNull() ?: 0L) > 0L,
                    colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald),
                    onClick = {
                        val p = priceStr.toLong()
                        onSell(ab.id, SellReadyMadeRequest(agreedSalePriceDzd = p, cashPaidDzd = p))
                        sellTarget = null
                    }
                ) { Text("تأكيد البيع", fontWeight = FontWeight.Bold) }
            },
            dismissButton = { TextButton(onClick = { sellTarget = null }) { Text("إلغاء") } }
        )
    }

    returnTarget?.let { ab ->
        var reason by remember { mutableStateOf("") }
        var damaged by remember { mutableStateOf(false) }
        AlertDialog(
            onDismissRequest = { returnTarget = null },
            shape = RoundedCornerShape(22.dp),
            title = { Text("إرجاع العباية: ${ab.title}", fontWeight = FontWeight.ExtraBold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = reason,
                        onValueChange = { reason = it },
                        label = { Text("سبب الإرجاع (إجباري)") },
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(checked = damaged, onCheckedChange = { damaged = it })
                        Text("القطعة تالفة لا تصلح لإعادة البيع")
                    }
                }
            },
            confirmButton = {
                Button(
                    enabled = !isSubmitting && reason.trim().length >= 3,
                    colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.DangerRed),
                    onClick = {
                        onReturn(ab.id, if (damaged) ReadyMadeStatus.DAMAGED else ReadyMadeStatus.IN_STOCK, reason.trim())
                        returnTarget = null
                    }
                ) { Text("تأكيد الإرجاع", fontWeight = FontWeight.Bold) }
            },
            dismissButton = { TextButton(onClick = { returnTarget = null }) { Text("إلغاء") } }
        )
    }
}

@Composable
private fun WorkerDebtsScreen(
    debts: List<CustomerDebtDto>,
    isSubmitting: Boolean,
    onBack: () -> Unit,
    onRepay: (String, Long) -> Unit
) {
    var repayTarget by remember { mutableStateOf<CustomerDebtDto?>(null) }
    var paidStr by remember { mutableStateOf("") }
    val openDebts = remember(debts) {
        debts.filter { it.status == DebtStatus.OPEN || it.status == DebtStatus.PARTIALLY_PAID }
    }

    Scaffold(
        containerColor = MyStoreColors.WarmAlabaster,
        topBar = {
            ElfakherHeaderBar(
                title = "الديون (الكريدي)",
                subtitle = "${openDebts.size} دين مفتوح",
                onBack = onBack
            )
        }
    ) { pad ->
        if (openDebts.isEmpty()) {
            Box(Modifier.padding(pad)) {
                EmptyStateCard(
                    icon = Icons.Default.Verified,
                    title = "لا توجد ديون مفتوحة حالياً",
                    subtitle = "كل حسابات الزبائن مسدّدة بالكامل."
                )
            }
        } else {
            LazyColumn(
                modifier = Modifier
                    .padding(pad)
                    .navigationBarsPadding(),
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                items(openDebts, key = { it.id }) { d ->
                    ElfakherSectionCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    Text(d.customerName, fontWeight = FontWeight.ExtraBold, color = MyStoreColors.SlateInk)
                                    ElfakherStatusBadge(d.status.labelAr, MyStoreColors.AmberSoft, MyStoreColors.WarningAmber)
                                }
                                Text(
                                    "المتبقي: ${AlgerianMoneyFormatter.formatDzd(d.remainingAmountDzd)} من ${AlgerianMoneyFormatter.formatDzd(d.originalAmountDzd)}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MyStoreColors.MutedInk
                                )
                            }
                            Button(
                                onClick = { repayTarget = d; paidStr = d.remainingAmountDzd.toString() },
                                shape = RoundedCornerShape(12.dp),
                                colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald)
                            ) { Text("تسديد", fontWeight = FontWeight.Bold) }
                        }
                    }
                }
            }
        }
    }

    repayTarget?.let { d ->
        AlertDialog(
            onDismissRequest = { repayTarget = null },
            shape = RoundedCornerShape(22.dp),
            title = { Text("تسديد دين: ${d.customerName}", fontWeight = FontWeight.ExtraBold) },
            text = { DzdAmountField(value = paidStr, onValueChange = { paidStr = it }, label = "المبلغ المقبوض") },
            confirmButton = {
                val p = paidStr.toLongOrNull() ?: 0L
                Button(
                    enabled = !isSubmitting && p in 1L..d.remainingAmountDzd,
                    colors = ButtonDefaults.buttonColors(containerColor = MyStoreColors.AtelierEmerald),
                    onClick = { onRepay(d.id, p); repayTarget = null }
                ) { Text("تأكيد السداد", fontWeight = FontWeight.Bold) }
            },
            dismissButton = { TextButton(onClick = { repayTarget = null }) { Text("إلغاء") } }
        )
    }
}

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
        containerColor = MyStoreColors.WarmAlabaster,
        topBar = {
            ElfakherHeaderBar(
                title = "مصروف يومي",
                subtitle = "يُخصم من الصندوق ويُسجل باسمك",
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
            ElfakherSectionCard(
                title = "تسجيل مصروف جديد",
                icon = Icons.AutoMirrored.Filled.ReceiptLong,
                accentColor = MyStoreColors.DangerRed
            ) {
                LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    items(
                        listOf(
                            ExpenseCategory.SUPPLIES_THREAD_BUTTONS,
                            ExpenseCategory.TRANSPORT,
                            ExpenseCategory.MAINTENANCE,
                            ExpenseCategory.OTHER
                        )
                    ) { cat ->
                        FilterChip(
                            selected = category == cat,
                            onClick = { category = cat },
                            label = { Text(cat.labelAr) }
                        )
                    }
                }
                DzdAmountField(value = amountStr, onValueChange = { amountStr = it }, label = "قيمة المصروف (دج) *")
                OutlinedTextField(
                    value = desc,
                    onValueChange = { desc = it },
                    label = { Text("البيان / السبب *") },
                    shape = RoundedCornerShape(14.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = MyStoreColors.InputFill,
                        unfocusedContainerColor = MyStoreColors.InputFill,
                        focusedBorderColor = MyStoreColors.AtelierEmerald,
                        unfocusedBorderColor = MyStoreColors.WarmBorder
                    ),
                    modifier = Modifier.fillMaxWidth()
                )
                ElfakherPrimaryButton(
                    text = if (isSubmitting) "جارٍ الحفظ..." else "تسجيل المصروف من الصندوق",
                    icon = Icons.Default.CheckCircle,
                    isLoading = isSubmitting,
                    containerColor = MyStoreColors.Obsidian,
                    contentColor = MyStoreColors.ChampagneGold,
                    enabled = (amountStr.toLongOrNull() ?: 0L) > 0L && desc.trim().length >= 3,
                    onClick = {
                        onCreate(CreateExpenseRequest(category, amountStr.toLong(), desc.trim()))
                        amountStr = ""
                        desc = ""
                    }
                )
            }

            ElfakherSectionCard(
                title = "المصاريف المسجلة (${expenses.size})",
                icon = Icons.Default.History,
                accentColor = MyStoreColors.MutedInk
            ) {
                if (expenses.isEmpty()) {
                    Text("لا توجد مصاريف مسجلة بعد.", style = MaterialTheme.typography.bodySmall, color = MyStoreColors.MutedInk)
                } else {
                    expenses.forEach { e ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 4.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(e.description, fontWeight = FontWeight.Bold, color = MyStoreColors.SlateInk)
                                Text("${e.category.labelAr} • ${e.expenseDate}", style = MaterialTheme.typography.labelSmall, color = MyStoreColors.MutedInk)
                            }
                            Text(
                                AlgerianMoneyFormatter.formatDzd(e.amountDzd),
                                fontWeight = FontWeight.ExtraBold,
                                color = MyStoreColors.DangerRed
                            )
                        }
                        HorizontalDivider(color = MyStoreColors.WarmBorder.copy(alpha = 0.6f))
                    }
                }
            }
        }
    }
}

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
        containerColor = MyStoreColors.WarmAlabaster,
        topBar = {
            ElfakherHeaderBar(
                title = "تسبيق / سلفة لخياط",
                subtitle = "تُخصم تلقائياً عند محاسبة الخياط",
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
            if (tailors.isEmpty()) {
                EmptyStateCard(
                    icon = Icons.Default.PeopleOutline,
                    title = "لا يوجد خياطون مسجلون بعد",
                    subtitle = "اطلب من المدير إضافة الخياطين من قسم الورشة."
                )
            } else {
                ElfakherSectionCard(
                    title = "اختر الخياط",
                    icon = Icons.Default.Person,
                    accentColor = MyStoreColors.ChampagneGold
                ) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        tailors.chunked(2).forEach { pair ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                pair.forEach { t ->
                                    val sel = selectedTailorId == t.id
                                    Surface(
                                        shape = RoundedCornerShape(14.dp),
                                        color = if (sel) MyStoreColors.EmeraldSoft else MyStoreColors.InputFill,
                                        border = BorderStroke(
                                            if (sel) 2.dp else 1.dp,
                                            if (sel) MyStoreColors.AtelierEmerald else MyStoreColors.WarmBorder
                                        ),
                                        modifier = Modifier
                                            .weight(1f)
                                            .height(50.dp)
                                            .clickable { selectedTailorId = t.id }
                                    ) {
                                        Row(
                                            modifier = Modifier.padding(horizontal = 10.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.Center
                                        ) {
                                            if (sel) {
                                                Icon(
                                                    Icons.Default.CheckCircle,
                                                    null,
                                                    tint = MyStoreColors.AtelierEmerald,
                                                    modifier = Modifier.size(16.dp)
                                                )
                                                Spacer(Modifier.width(4.dp))
                                            }
                                            Text(
                                                t.fullName,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                                fontWeight = FontWeight.Bold,
                                                color = MyStoreColors.SlateInk
                                            )
                                        }
                                    }
                                }
                                if (pair.size == 1) Spacer(Modifier.weight(1f))
                            }
                        }
                    }
                }

                ElfakherSectionCard(
                    title = "مبلغ السلفة والملاحظة",
                    icon = Icons.Default.Payments,
                    accentColor = MyStoreColors.AtelierEmerald
                ) {
                    DzdAmountField(
                        value = amountStr,
                        onValueChange = { amountStr = it },
                        label = "مبلغ السلفة من الصندوق (دج) *"
                    )
                    OutlinedTextField(
                        value = notes,
                        onValueChange = { notes = it },
                        label = { Text("ملاحظة (اختياري — مواصلات / سلفة أسبوع)") },
                        shape = RoundedCornerShape(14.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = MyStoreColors.InputFill,
                            unfocusedContainerColor = MyStoreColors.InputFill,
                            focusedBorderColor = MyStoreColors.AtelierEmerald,
                            unfocusedBorderColor = MyStoreColors.WarmBorder
                        ),
                        modifier = Modifier.fillMaxWidth()
                    )
                }

                ElfakherPrimaryButton(
                    text = if (isSubmitting) "جارٍ الحفظ..." else "تأكيد صرف السلفة من الصندوق",
                    icon = Icons.Default.CheckCircle,
                    isLoading = isSubmitting,
                    enabled = selectedTailorId.isNotBlank() && (amountStr.toLongOrNull() ?: 0L) > 0L,
                    onClick = {
                        onSubmit(selectedTailorId, amountStr.toLong(), notes.trim().ifBlank { null })
                    }
                )
            }
        }
    }
}
