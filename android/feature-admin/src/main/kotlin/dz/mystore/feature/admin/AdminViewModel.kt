package dz.mystore.feature.admin

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.TailoringShareMode
import dz.mystore.core.model.UserRole
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * STRICT SHARED-PHONE SECURITY (ATK-09):
 * All Admin financial data lives **In-Memory Only** inside this StateFlow — NEVER written to Room SQLite!
 */
data class AdminUiState(
    val isLoading: Boolean = false,
    val isSubmitting: Boolean = false,
    val selectedPeriod: String = "monthly",
    val customFrom: String = "",
    val customTo: String = "",
    val dashboard: AdminDashboardReportDto? = null,
    val fabrics: List<AdminFabricDto> = emptyList(),
    val tailors: List<TailorBalanceDto> = emptyList(),
    val settings: ShopSettingsDto? = null,
    val users: List<AdminUserDto> = emptyList(),
    val auditLogs: List<AuditLogDto> = emptyList(),
    val bannerMessage: String? = null,
    val isError: Boolean = false
)

class AdminViewModel(private val client: MyStoreClient) : ViewModel() {

    private val _state = MutableStateFlow(AdminUiState())
    val state: StateFlow<AdminUiState> = _state.asStateFlow()

    init {
        refreshAll()
    }

    fun clearBanner() = _state.update { it.copy(bannerMessage = null) }

    fun selectPeriod(period: String, from: String? = null, to: String? = null) {
        _state.update {
            it.copy(
                selectedPeriod = period,
                customFrom = from ?: it.customFrom,
                customTo = to ?: it.customTo
            )
        }
        loadDashboard()
    }

    fun loadDashboard() {
        val s = _state.value
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true) }
            val res = client.executeRead { api ->
                api.getAdminDashboard(
                    period = s.selectedPeriod,
                    from = if (s.selectedPeriod == "custom") s.customFrom.ifBlank { null } else null,
                    to = if (s.selectedPeriod == "custom") s.customTo.ifBlank { null } else null
                )
            }
            when (res) {
                is ApiResult.Success -> _state.update { it.copy(dashboard = res.data, isLoading = false) }
                is ApiResult.Error -> _state.update { it.copy(isLoading = false, bannerMessage = res.message, isError = true) }
                is ApiResult.NetworkRetryable -> _state.update { it.copy(isLoading = false, bannerMessage = res.message, isError = true) }
            }
        }
    }

    fun refreshAll() {
        loadDashboard()
        viewModelScope.launch {
            when (val f = client.executeRead { it.listAdminFabrics() }) {
                is ApiResult.Success -> _state.update { it.copy(fabrics = f.data) }
                else -> {}
            }
            when (val t = client.executeRead { it.getTailorBalances() }) {
                is ApiResult.Success -> _state.update { it.copy(tailors = t.data) }
                else -> {}
            }
            when (val st = client.executeRead { it.getShopSettings() }) {
                is ApiResult.Success -> _state.update { it.copy(settings = st.data) }
                else -> {}
            }
            when (val u = client.executeRead { it.listAdminUsers() }) {
                is ApiResult.Success -> _state.update { it.copy(users = u.data) }
                else -> {}
            }
            when (val a = client.executeRead { it.listAuditLogs(100) }) {
                is ApiResult.Success -> _state.update { it.copy(auditLogs = a.data) }
                else -> {}
            }
        }
    }

    fun createFabric(req: CreateFabricAdminRequest) = runMutation("تمت إضافة نوع القماش بنجاح") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/fabrics", req) { api, key ->
            api.createAdminFabric(key, req)
        }
    }

    fun restockFabric(fabricId: String, req: RestockFabricAdminRequest) = runMutation("تم تموين القماش وتحديث المتوسط المرجح") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/fabrics/$fabricId/restock", req) { api, key ->
            api.restockAdminFabric(fabricId, key, req)
        }
    }

    fun updateFabricSalePrice(fabricId: String, newSalePrice: Long, reason: String) {
        val req = UpdateFabricAdminRequest(salePricePerMeterDzd = newSalePrice, reason = reason)
        runMutation("تم تحديث سعر البيع (دون المساس بالطلبات القديمة)") {
            client.executeIdempotentMutation("PATCH", "/api/v1/admin/fabrics/$fabricId", req) { api, key ->
                api.updateAdminFabric(fabricId, key, req)
            }
        }
    }

    fun reconcileCashbox(countedDzd: Long, notes: String?) {
        val req = CashboxReconciliationAdminRequest(countedDzd, notes?.takeIf { it.isNotBlank() })
        runMutation("تم حفظ جرد الصندوق اليومي بنجاح") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/cashbox/reconciliations", req) { api, key ->
                api.createCashboxReconciliation(key, req)
            }
        }
    }

    fun ownerDraw(amountDzd: Long, reason: String) {
        val req = OwnerEquityAdminRequest(amountDzd, reason)
        runMutation("تم تسجيل السحب الشخصي للمدير دون التأثير على الربح التشغيلي") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/owner-draws", req) { api, key ->
                api.createOwnerDraw(key, req)
            }
        }
    }

    fun ownerInjection(amountDzd: Long, reason: String) {
        val req = OwnerEquityAdminRequest(amountDzd, reason)
        runMutation("تم تسجيل ضخ رأس المال في الصندوق") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/owner-injections", req) { api, key ->
                api.createOwnerInjection(key, req)
            }
        }
    }

    fun payoutTailor(amountDzd: Long, notes: String?) {
        val req = TailorPayoutAdminRequest(amountDzd, notes?.takeIf { it.isNotBlank() })
        runMutation("تم صرف مستحقات الخياطة بنجاح") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/tailors/payouts", req) { api, key ->
                api.createTailorPayout(key, req)
            }
        }
    }

    fun updateTailoringCut(mode: TailoringShareMode, fixedDzd: Long?, bps: Int?, maxConcessionBps: Int?, maxExpenseDzd: Long?) {
        val req = UpdateTailoringCutRequest(
            mode = mode,
            fixedDzd = fixedDzd,
            percentageBps = bps,
            maxWorkerConcessionBps = maxConcessionBps,
            maxWorkerExpenseDzd = maxExpenseDzd
        )
        runMutation("تم تحديث إعدادات حصة المحل للطلبات القادمة") {
            client.executeIdempotentMutation("PUT", "/api/v1/admin/settings/tailoring-cut", req) { api, key ->
                api.updateTailoringCut(key, req)
            }
        }
    }

    fun createUser(username: String, fullName: String, password: String, role: UserRole) {
        val req = CreateUserAdminRequest(username, fullName, password, role)
        runMutation("تم إنشاء الحساب بنجاح") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/users", req) { api, key ->
                api.createAdminUser(key, req)
            }
        }
    }

    fun toggleUserStatus(userId: String, active: Boolean) {
        val req = UpdateUserStatusAdminRequest(isActive = active, reason = if (active) "تفعيل" else "إيقاف فوري")
        runMutation(if (active) "تم تفعيل الحساب" else "تم إيقاف الحساب وإبطال جلساته فوراً") {
            client.executeIdempotentMutation("PATCH", "/api/v1/admin/users/$userId/status", req) { api, key ->
                api.updateAdminUserStatus(userId, key, req)
            }
        }
    }

    private fun <T> runMutation(successMsg: String, block: suspend () -> ApiResult<T>) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            when (val res = block()) {
                is ApiResult.Success -> {
                    _state.update { it.copy(isSubmitting = false, bannerMessage = successMsg, isError = false) }
                    refreshAll()
                }
                is ApiResult.Error -> _state.update { it.copy(isSubmitting = false, bannerMessage = res.message, isError = true) }
                is ApiResult.NetworkRetryable -> _state.update { it.copy(isSubmitting = false, bannerMessage = res.message, isError = true) }
            }
        }
    }
}
