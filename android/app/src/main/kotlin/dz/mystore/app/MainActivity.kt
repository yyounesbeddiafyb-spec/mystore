package dz.mystore.app

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Login
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.local.MyStoreDatabase
import dz.mystore.core.data.remote.ApiResult
import dz.mystore.core.data.remote.LoginRequestDto
import dz.mystore.core.data.remote.MyStoreClient
import dz.mystore.core.data.remote.NetworkConnectivityObserver
import dz.mystore.core.data.security.SecureSessionStore
import dz.mystore.core.data.security.UserSession
import dz.mystore.core.model.AdminThemeStyle
import dz.mystore.core.model.UserRole
import dz.mystore.core.ui.components.ElfakherPrimaryButton
import dz.mystore.core.ui.components.OfflineBanner
import dz.mystore.core.ui.theme.MyStoreColors
import dz.mystore.core.ui.theme.MyStoreTheme
import dz.mystore.feature.admin.AdminRootScreen
import dz.mystore.feature.admin.AdminViewModel
import dz.mystore.feature.worker.WorkerRootScreen
import dz.mystore.feature.worker.WorkerViewModel
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        )

        val sessionStore = SecureSessionStore(applicationContext)
        val database = MyStoreDatabase.build(applicationContext)
        val client = MyStoreClient(sessionStore, database)
        val connectivity = NetworkConnectivityObserver(applicationContext)

        setContent {
            val scope = rememberCoroutineScope()
            val session by sessionStore.sessionFlow.collectAsState(initial = null)
            val adminTheme by sessionStore.adminThemeFlow.collectAsState(initial = AdminThemeStyle.PEARL_WHITE)
            val isOnline by connectivity.isOnlineFlow.collectAsState(initial = true)
            var invalidationBanner by remember { mutableStateOf<String?>(null) }
            var adminInOpsMode by rememberSaveable(session?.userId) { mutableStateOf(false) }

            val isAdminMode = session?.role == UserRole.ADMIN && !adminInOpsMode
            LaunchedEffect(isAdminMode, adminTheme) {
                val useLightBars = isAdminMode && adminTheme == AdminThemeStyle.PEARL_WHITE
                enableEdgeToEdge(
                    statusBarStyle = if (useLightBars) {
                        SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
                    } else {
                        SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                    },
                    navigationBarStyle = if (useLightBars) {
                        SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
                    } else {
                        SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                    }
                )
            }

            // Shared-Phone Security (ATK-09): enable FLAG_SECURE whenever an Admin is signed in
            // to block Android Recents screenshots of profits/cashbox!
            LaunchedEffect(session?.role) {
                if (session?.role == UserRole.ADMIN) {
                    window.setFlags(
                        WindowManager.LayoutParams.FLAG_SECURE,
                        WindowManager.LayoutParams.FLAG_SECURE
                    )
                } else {
                    window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
                }
            }

            LaunchedEffect(Unit) {
                client.sessionInvalidated.collect { msg ->
                    invalidationBanner = msg
                }
            }

            val current = session
            MyStoreTheme(
                isAdminGlassMode = isAdminMode,
                adminTheme = adminTheme
            ) {
                Surface(modifier = Modifier.fillMaxSize()) {
                    when {
                        current == null -> {
                            LoginScreen(
                                isOnline = isOnline,
                                client = client,
                                initialBanner = invalidationBanner,
                                onLoggedIn = { invalidationBanner = null }
                            )
                        }
                        current.role == UserRole.WORKER || adminInOpsMode -> {
                            val workerVm = remember(current.userId) { WorkerViewModel(client) }
                            WorkerRootScreen(
                                workerName = current.fullName,
                                isOnline = isOnline,
                                viewModel = workerVm,
                                logoResId = R.drawable.ic_elfakher_logo,
                                isAdminOperating = current.role == UserRole.ADMIN,
                                onSwitchToAdminDashboard = if (current.role == UserRole.ADMIN) {
                                    { adminInOpsMode = false }
                                } else null,
                                onLogout = { scope.launch { client.logoutAndWipe() } }
                            )
                        }
                        current.role == UserRole.ADMIN -> {
                            val adminVm = remember(current.userId) { AdminViewModel(client) }
                            AdminRootScreen(
                                adminName = current.fullName,
                                isOnline = isOnline,
                                viewModel = adminVm,
                                logoResId = R.drawable.ic_elfakher_logo,
                                adminTheme = adminTheme,
                                onSelectTheme = { style -> scope.launch { sessionStore.saveAdminTheme(style) } },
                                onSwitchToWorkerOps = { adminInOpsMode = true },
                                onLogout = { scope.launch { client.logoutAndWipe() } }
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun LoginScreen(
    isOnline: Boolean,
    client: MyStoreClient,
    initialBanner: String?,
    onLoggedIn: () -> Unit
) {
    val scope = rememberCoroutineScope()
    var serverUrl by remember { mutableStateOf("") }
    var showServerField by remember { mutableStateOf(true) }
    var username by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var passwordVisible by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf(initialBanner) }
    var isLoading by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        val saved = client.sessionStore.getSavedBaseUrl()
        serverUrl = saved
        if (saved.startsWith("http")) {
            showServerField = false
        }
    }

    val backdrop = Brush.verticalGradient(
        colors = listOf(
            Color(0xFF0A0F1E),
            MyStoreColors.Obsidian,
            Color(0xFF14242C)
        )
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(backdrop)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
        ) {
            OfflineBanner(isOnline = isOnline)
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 24.dp, vertical = 28.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                // Gold-ringed Elfakher Emblem
                Surface(
                    shape = CircleShape,
                    color = Color(0xFFEDEFF1),
                    border = BorderStroke(2.5.dp, MyStoreColors.ChampagneGold),
                    shadowElevation = 10.dp,
                    modifier = Modifier.size(116.dp)
                ) {
                    Image(
                        painter = painterResource(id = R.drawable.ic_elfakher_logo),
                        contentDescription = "شعار الفاخر",
                        modifier = Modifier
                            .fillMaxSize()
                            .clip(CircleShape)
                    )
                }
                Spacer(Modifier.height(14.dp))
                Text(
                    text = "الفاخر",
                    style = MaterialTheme.typography.headlineLarge,
                    fontWeight = FontWeight.Black,
                    color = Color.White
                )
                Text(
                    text = "ELFAKHER FABRICS • إدارة الأقمشة والعبايات",
                    style = MaterialTheme.typography.labelMedium,
                    color = MyStoreColors.ChampagneGold,
                    fontWeight = FontWeight.SemiBold
                )
                Spacer(Modifier.height(26.dp))

                // Floating Luxury Ivory Card
                Surface(
                    shape = RoundedCornerShape(28.dp),
                    color = MyStoreColors.IvoryCard,
                    border = BorderStroke(1.dp, MyStoreColors.WarmBorder),
                    shadowElevation = 12.dp,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(22.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Text(
                            text = "تسجيل الدخول",
                            style = MaterialTheme.typography.titleLarge,
                            fontWeight = FontWeight.ExtraBold,
                            color = MyStoreColors.SlateInk
                        )
                        Text(
                            text = "أدخل بيانات حسابك للوصول إلى النظام",
                            style = MaterialTheme.typography.bodySmall,
                            color = MyStoreColors.MutedInk
                        )

                        if (!errorMsg.isNullOrBlank()) {
                            Surface(
                                color = MyStoreColors.RoseSoft,
                                shape = RoundedCornerShape(12.dp),
                                border = BorderStroke(1.dp, MyStoreColors.DangerRed.copy(alpha = 0.25f))
                            ) {
                                Row(
                                    modifier = Modifier
                                        .padding(12.dp)
                                        .fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Icon(
                                        Icons.Default.ErrorOutline,
                                        contentDescription = null,
                                        tint = MyStoreColors.DangerRed,
                                        modifier = Modifier.size(18.dp)
                                    )
                                    Text(
                                        text = errorMsg.orEmpty(),
                                        color = MyStoreColors.DangerRed,
                                        style = MaterialTheme.typography.bodySmall,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                }
                            }
                        }

                        val fieldShape = RoundedCornerShape(14.dp)
                        val fieldColors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = MyStoreColors.InputFill,
                            unfocusedContainerColor = MyStoreColors.InputFill,
                            focusedBorderColor = MyStoreColors.AtelierEmerald,
                            unfocusedBorderColor = MyStoreColors.WarmBorder
                        )

                        if (showServerField) {
                            OutlinedTextField(
                                value = serverUrl,
                                onValueChange = { serverUrl = it },
                                label = { Text("رابط السيرفر (مثلاً: http://192.168.1.10:8080)") },
                                leadingIcon = {
                                    Icon(
                                        Icons.Default.Dns,
                                        contentDescription = null,
                                        tint = MyStoreColors.AtelierEmerald
                                    )
                                },
                                singleLine = true,
                                shape = fieldShape,
                                colors = fieldColors,
                                modifier = Modifier.fillMaxWidth()
                            )
                        } else {
                            Surface(
                                onClick = { showServerField = true },
                                color = MyStoreColors.EmeraldSoft,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Row(
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        modifier = Modifier.weight(1f)
                                    ) {
                                        Icon(
                                            Icons.Default.CheckCircle,
                                            contentDescription = null,
                                            tint = MyStoreColors.AtelierEmerald,
                                            modifier = Modifier.size(16.dp)
                                        )
                                        Text(
                                            text = serverUrl.removeSuffix("/"),
                                            style = MaterialTheme.typography.labelMedium,
                                            color = MyStoreColors.AtelierEmerald,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 1
                                        )
                                    }
                                    Text(
                                        text = "تعديل الرابط",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MyStoreColors.SlateInk,
                                        fontWeight = FontWeight.Bold
                                    )
                                }
                            }
                        }

                        OutlinedTextField(
                            value = username,
                            onValueChange = { username = it },
                            label = { Text("اسم المستخدم") },
                            leadingIcon = {
                                Icon(
                                    Icons.Default.Person,
                                    contentDescription = null,
                                    tint = MyStoreColors.AtelierEmerald
                                )
                            },
                            singleLine = true,
                            shape = fieldShape,
                            colors = fieldColors,
                            modifier = Modifier.fillMaxWidth()
                        )

                        OutlinedTextField(
                            value = password,
                            onValueChange = { password = it },
                            label = { Text("كلمة المرور") },
                            leadingIcon = {
                                Icon(
                                    Icons.Default.Lock,
                                    contentDescription = null,
                                    tint = MyStoreColors.AtelierEmerald
                                )
                            },
                            trailingIcon = {
                                IconButton(onClick = { passwordVisible = !passwordVisible }) {
                                    Icon(
                                        if (passwordVisible) Icons.Default.VisibilityOff else Icons.Default.Visibility,
                                        contentDescription = "إظهار/إخفاء كلمة المرور",
                                        tint = MyStoreColors.MutedInk
                                    )
                                }
                            },
                            visualTransformation = if (passwordVisible) VisualTransformation.None else PasswordVisualTransformation(),
                            singleLine = true,
                            shape = fieldShape,
                            colors = fieldColors,
                            modifier = Modifier.fillMaxWidth()
                        )

                        Spacer(Modifier.height(4.dp))

                        ElfakherPrimaryButton(
                            text = if (isLoading) "جارٍ التحقق..." else "دخول إلى الفاخر",
                            icon = Icons.AutoMirrored.Filled.Login,
                            isLoading = isLoading,
                            enabled = username.isNotBlank() && password.isNotBlank() && serverUrl.trim().startsWith("http"),
                            onClick = {
                                scope.launch {
                                    isLoading = true
                                    errorMsg = null
                                    val normalized = if (serverUrl.trim().endsWith("/")) serverUrl.trim() else "${serverUrl.trim()}/"
                                    client.sessionStore.saveBaseUrl(normalized)
                                    when (val res = client.executeRead {
                                        client.apiFor(normalized).login(LoginRequestDto(username.trim(), password))
                                    }) {
                                        is ApiResult.Success -> {
                                            // Wipe any previous user's cache before saving new session (ATK-09)
                                            client.database.wipeAllForSharedPhoneSafety()
                                            client.sessionStore.saveSession(
                                                UserSession(
                                                    userId = res.data.user.id,
                                                    username = res.data.user.username,
                                                    fullName = res.data.user.fullName,
                                                    role = res.data.user.role,
                                                    accessToken = res.data.accessToken,
                                                    refreshToken = res.data.refreshToken,
                                                    baseUrl = normalized
                                                )
                                            )
                                            onLoggedIn()
                                        }
                                        is ApiResult.Error -> errorMsg = res.message
                                        is ApiResult.NetworkRetryable -> errorMsg = res.message
                                    }
                                    isLoading = false
                                }
                            }
                        )
                    }
                }
            }
        }
    }
}
