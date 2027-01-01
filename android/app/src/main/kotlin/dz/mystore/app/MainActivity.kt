package dz.mystore.app

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import dz.mystore.core.data.local.MyStoreDatabase
import dz.mystore.core.data.remote.ApiResult
import dz.mystore.core.data.remote.LoginRequestDto
import dz.mystore.core.data.remote.MyStoreClient
import dz.mystore.core.data.remote.NetworkConnectivityObserver
import dz.mystore.core.data.security.SecureSessionStore
import dz.mystore.core.data.security.UserSession
import dz.mystore.core.model.UserRole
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

        val sessionStore = SecureSessionStore(applicationContext)
        val database = MyStoreDatabase.build(applicationContext)
        val client = MyStoreClient(sessionStore, database)
        val connectivity = NetworkConnectivityObserver(applicationContext)

        setContent {
            val scope = rememberCoroutineScope()
            val session by sessionStore.sessionFlow.collectAsState(initial = null)
            val isOnline by connectivity.isOnlineFlow.collectAsState(initial = true)
            var invalidationBanner by remember { mutableStateOf<String?>(null) }
            var adminInOpsMode by remember(session?.userId) { mutableStateOf(false) }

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
            MyStoreTheme(isAdminGlassMode = current?.role == UserRole.ADMIN && !adminInOpsMode) {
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
                                workerName = if (adminInOpsMode) "${current.fullName} (العمليات)" else current.fullName,
                                isOnline = isOnline,
                                viewModel = workerVm,
                                onLogout = {
                                    if (adminInOpsMode) {
                                        adminInOpsMode = false
                                    } else {
                                        scope.launch { client.logoutAndWipe() }
                                    }
                                }
                            )
                        }
                        current.role == UserRole.ADMIN -> {
                            val adminVm = remember(current.userId) { AdminViewModel(client) }
                            AdminRootScreen(
                                adminName = current.fullName,
                                isOnline = isOnline,
                                viewModel = adminVm,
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
    var username by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var errorMsg by remember { mutableStateOf(initialBanner) }
    var isLoading by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        serverUrl = client.sessionStore.getSavedBaseUrl()
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OfflineBanner(isOnline = isOnline)
        Column(
            modifier = Modifier.fillMaxSize().padding(24.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            androidx.compose.foundation.Image(
                painter = androidx.compose.ui.res.painterResource(id = R.drawable.ic_elfakher_logo),
                contentDescription = "شعار الفاخر",
                modifier = Modifier.size(124.dp)
            )
            Spacer(Modifier.height(12.dp))
            Text(
                text = "الفاخر",
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.ExtraBold,
                color = MaterialTheme.colorScheme.primary
            )
            Text(
                text = "إدارة الأقمشة والعبايات وورشة الخياطة",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(20.dp))

            if (!errorMsg.isNullOrBlank()) {
                Surface(color = MyStoreColors.DangerRed.copy(alpha = 0.12f), shape = MaterialTheme.shapes.medium) {
                    Text(
                        text = errorMsg.orEmpty(),
                        color = MyStoreColors.DangerRed,
                        modifier = Modifier.padding(12.dp).fillMaxWidth()
                    )
                }
                Spacer(Modifier.height(12.dp))
            }

            OutlinedTextField(
                value = serverUrl,
                onValueChange = { serverUrl = it },
                label = { Text("رابط السيرفر (مثلاً: http://192.168.1.10:8080)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = username,
                onValueChange = { username = it },
                label = { Text("اسم المستخدم") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = password,
                onValueChange = { password = it },
                label = { Text("كلمة المرور") },
                visualTransformation = PasswordVisualTransformation(),
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )
            Spacer(Modifier.height(20.dp))
            Button(
                enabled = !isLoading && username.isNotBlank() && password.isNotBlank() && serverUrl.startsWith("http"),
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
                },
                modifier = Modifier.fillMaxWidth().height(56.dp)
            ) {
                Text(if (isLoading) "جارٍ التحقق..." else "تسجيل الدخول", fontWeight = FontWeight.Bold)
            }
        }
    }
}
