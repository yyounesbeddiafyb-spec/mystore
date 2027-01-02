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
    val adminTailors: List<AdminTailorSummaryDto> = emptyList(),
    val unallocatedWork: List<UnallocatedTailorWorkDto> = emptyList(),
    val readyMadeBatches: List<AdminReadyMadeBatchDto> = emptyList(),
    val atelierSummary: AtelierSummaryDto? = null,
    val selectedTailorStatement: TailorStatementDto? = null,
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

    fun clearTailorStatement() = _state.update { it.copy(selectedTailorStatement = null) }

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
            when (val at = client.executeRead { it.listAdminTailors() }) {
                is ApiResult.Success -> _state.update { it.copy(adminTailors = at.data) }
                else -> {}
            }
            when (val uw = client.executeRead { it.listUnallocatedTailorWork() }) {
                is ApiResult.Success -> _state.update { it.copy(unallocatedWork = uw.data) }
                else -> {}
            }
            when (val rmb = client.executeRead { it.listReadyMadeBatches() }) {
                is ApiResult.Success -> _state.update { it.copy(readyMadeBatches = rmb.data) }
                else -> {}
            }
            when (val asu = client.executeRead { it.getAtelierSummary() }) {
                is ApiResult.Success -> _state.update { it.copy(atelierSummary = asu.data) }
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
            val openTailorId = _state.value.selectedTailorStatement?.tailor?.tailorId
            if (openTailorId != null) {
                loadTailorStatement(openTailorId)
            }
        }
    }

    fun loadTailorStatement(tailorId: String) {
        viewModelScope.launch {
            when (val res = client.executeRead { it.getTailorStatement(tailorId) }) {
                is ApiResult.Success -> _state.update { it.copy(selectedTailorStatement = res.data) }
                is ApiResult.Error -> _state.update { it.copy(bannerMessage = res.message, isError = true) }
                is ApiResult.NetworkRetryable -> _state.update { it.copy(bannerMessage = res.message, isError = true) }
            }
        }
    }

    fun createTailor(req: CreateTailorAdminRequest) = runMutation("تمت إضافة الخياط بنجاح") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/tailors", req) { api, key ->
            api.createAdminTailor(key, req)
        }
    }

    fun allocateTailorWork(req: AllocateTailorWorkRequest) = runMutation("تم توزيع العمل وتحويل الباقي لكاس لاتولي") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/tailors/allocate", req) { api, key ->
            api.allocateTailorWork(key, req)
        }
    }

    fun bulkAllocateTailorWork(req: BulkAllocateTailorWorkRequest) =
        runMutation("تم التوزيع الجماعي وتحويل الباقي لكاس لاتولي بنجاح") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/tailors/allocate-bulk", req) { api, key ->
                api.bulkAllocateTailorWork(key, req)
            }
        }

    fun openReadyMadeBatch(req: OpenReadyMadeBatchRequest) =
        runMutation("تم فتح دفعة قماش بالورشة وتحويل التكلفة إلى حساب قيد الإنتاج") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/ready-made/batches", req) { api, key ->
                api.openReadyMadeBatch(key, req)
            }
        }

    fun addFabricToBatch(batchId: String, req: AddBatchFabricRequest) =
        runMutation("تمت إضافة القماش للدفعة بنجاح") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/ready-made/batches/$batchId/add-fabric", req) { api, key ->
                api.addFabricToBatch(batchId, key, req)
            }
        }

    fun receiveFromBatch(batchId: String, req: ReceiveReadyMadeBatchRequest) =
        runMutation("تم استلام القطع الجاهزة وإدراجها في المخزون وقائمة التوزيع") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/ready-made/batches/$batchId/receive", req) { api, key ->
                api.receiveFromBatch(batchId, key, req)
            }
        }

    fun closeReadyMadeBatch(batchId: String, req: CloseReadyMadeBatchRequest) =
        runMutation("تم إغلاق الدفعة وإرجاع الأمتار السليمة وتسوية الفروقات بدقة 0 دج") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/ready-made/batches/$batchId/close", req) { api, key ->
                api.closeReadyMadeBatch(batchId, key, req)
            }
        }

    fun produceSingleReadyMade(req: ProduceReadyMadeRequest) =
        runMutation("تم تحويل القماش إلى قطعة جاهزة واحدة للمخزون") {
            client.executeIdempotentMutation("POST", "/api/v1/ready-made/produce", req) { api, key ->
                api.produceReadyMade(key, req)
            }
        }

    fun giveTailorAdvance(tailorId: String, amountDzd: Long, notes: String?) {
        val req = TailorAdvanceRequest(amountDzd = amountDzd, notes = notes?.takeIf { it.isNotBlank() })
        runMutation("تم تسجيل السلفة للخياط وخصمها من الصندوق") {
            client.executeIdempotentMutation("POST", "/api/v1/tailors/$tailorId/advance", req) { api, key ->
                api.createTailorAdvance(tailorId, key, req)
            }
        }
    }

    fun accrueMonthlySalary(tailorId: String, salaryMonth: String, grossOverride: Long?, notes: String?) {
        val req = AccrueMonthlySalaryRequest(
            salaryMonth = salaryMonth.trim(),
            grossSalaryDzd = grossOverride,
            notes = notes?.takeIf { it.isNotBlank() }
        )
        runMutation("تم اعتماد الراتب الشهري وخصم السلفيات تلقائياً") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/tailors/$tailorId/accrue-salary", req) { api, key ->
                api.accrueMonthlySalary(tailorId, key, req)
            }
        }
    }

    fun createOpeningReadyMade(req: CreateOpeningReadyMadeRequest) =
        runMutation("تمت إضافة العبايات الجاهزة الافتتاحية للمخزون") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/ready-made/opening", req) { api, key ->
                api.createOpeningReadyMade(key, req)
            }
        }

    fun setOpeningCashbox(openingCashDzd: Long, note: String?) {
        val req = OpeningBalanceAdminRequest(openingCashDzd, note?.takeIf { it.isNotBlank() })
        runMutation("تم تسجيل الرصيد الافتتاحي للصندوق بنجاح") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/opening-balance", req) { api, key ->
                api.createOpeningBalance(key, req)
            }
        }
    }

    fun createFabric(req: CreateFabricAdminRequest) = runMutation("تمت إضافة نوع القماش بنجاح") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/fabrics", req) { api, key ->
            api.createAdminFabric(key, req)
        }
    }

    fun createFabricGamme(req: CreateFabricGammeAdminRequest) = runMutation("تم حفظ غاما الألوان بنجاح") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/fabrics/gamme", req) { api, key ->
            api.createAdminFabricGamme(key, req)
        }
    }

    fun restockFabricGamme(req: RestockFabricGammeAdminRequest) = runMutation("تم تموين الغاما وتوزيع التكلفة بدقة من الصندوق") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/fabrics/gamme/restock", req) { api, key ->
            api.restockAdminFabricGamme(key, req)
        }
    }

    fun restockFabric(fabricId: String, req: RestockFabricAdminRequest) = runMutation("تم تموين القماش وتحديث المتوسط المرجح") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/fabrics/$fabricId/restock", req) { api, key ->
            api.restockAdminFabric(fabricId, key, req)
        }
    }

    fun adjustFabricStock(fabricId: String, req: AdjustFabricStockAdminRequest) = runMutation("تمت تسوية ميتراج القماش بنجاح") {
        client.executeIdempotentMutation("POST", "/api/v1/admin/fabrics/$fabricId/adjust-stock", req) { api, key ->
            api.adjustAdminFabricStock(fabricId, key, req)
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

    fun payoutTailor(amountDzd: Long, notes: String?, tailorId: String? = null) {
        val req = TailorPayoutAdminRequest(amountDzd = amountDzd, tailorId = tailorId, notes = notes?.takeIf { it.isNotBlank() })
        runMutation("تم صرف مستحقات الخياطة بنجاح") {
            client.executeIdempotentMutation("POST", "/api/v1/admin/tailors/payouts", req) { api, key ->
                api.createTailorPayout(key, req)
            }
        }
    }

    fun updateTailoringCut(
        mode: TailoringShareMode,
        fixedDzd: Long?,
        bps: Int?,
        maxConcessionBps: Int?,
        maxExpenseDzd: Long?,
        maxTailorAdvanceDzd: Long? = null
    ) {
        val req = UpdateTailoringCutRequest(
            mode = mode,
            fixedDzd = fixedDzd,
            percentageBps = bps,
            maxWorkerConcessionBps = maxConcessionBps,
            maxWorkerExpenseDzd = maxExpenseDzd,
            maxWorkerTailorAdvanceDzd = maxTailorAdvanceDzd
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
