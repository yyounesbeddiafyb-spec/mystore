package dz.mystore.feature.worker

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dz.mystore.core.data.local.CachedWorkerFabricEntity
import dz.mystore.core.data.remote.*
import dz.mystore.core.model.OrderStatus
import dz.mystore.core.model.ReadyMadeStatus
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class WorkerUiState(
    val isLoading: Boolean = false,
    val isSubmitting: Boolean = false,
    val fabrics: List<WorkerFabricDto> = emptyList(),
    val orders: List<WorkerOrderDto> = emptyList(),
    val readyMade: List<WorkerReadyMadeDto> = emptyList(),
    val debts: List<CustomerDebtDto> = emptyList(),
    val expenses: List<ExpenseDto> = emptyList(),
    val tailors: List<WorkerTailorDto> = emptyList(),
    val bannerMessage: String? = null,
    val isErrorBanner: Boolean = false,
    /** Preserves exact Idempotency-Key + retry action when 4G drops mid-submission! */
    val retryableKey: String? = null
)

class WorkerViewModel(
    private val client: MyStoreClient
) : ViewModel() {

    private val _state = MutableStateFlow(WorkerUiState())
    val state: StateFlow<WorkerUiState> = _state.asStateFlow()

    init {
        observeCachedFabrics()
        refreshAll()
    }

    private fun observeCachedFabrics() {
        viewModelScope.launch {
            client.database.workerFabricCacheDao().observeActiveFabrics().collect { cached ->
                if (_state.value.fabrics.isEmpty() && cached.isNotEmpty()) {
                    _state.update { s ->
                        s.copy(
                            fabrics = cached.map {
                                WorkerFabricDto(
                                    id = it.id,
                                    sku = it.sku,
                                    name = it.name,
                                    color = it.color,
                                    salePricePerMeterDzd = it.salePricePerMeterDzd,
                                    availableCm = it.availableCm,
                                    isLowStock = it.isLowStock,
                                    isActive = it.isActive
                                )
                            }
                        )
                    }
                }
            }
        }
    }

    fun clearBanner() {
        _state.update { it.copy(bannerMessage = null, retryableKey = null) }
    }

    fun refreshAll() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true) }
            when (val f = client.executeRead { it.listWorkerFabrics() }) {
                is ApiResult.Success -> {
                    val activeFabrics = f.data.filter { it.isActive }
                    _state.update { it.copy(fabrics = activeFabrics) }
                    val now = System.currentTimeMillis()
                    client.database.workerFabricCacheDao().upsertAll(
                        activeFabrics.map {
                            CachedWorkerFabricEntity(
                                id = it.id,
                                sku = it.sku,
                                name = it.name,
                                color = it.color,
                                salePricePerMeterDzd = it.salePricePerMeterDzd,
                                availableCm = it.availableCm,
                                isLowStock = it.isLowStock,
                                isActive = it.isActive,
                                updatedAtEpochMs = now
                            )
                        }
                    )
                }
                else -> {}
            }
            when (val o = client.executeRead { it.listWorkerOrders() }) {
                is ApiResult.Success -> _state.update { it.copy(orders = o.data) }
                else -> {}
            }
            when (val rm = client.executeRead { it.listWorkerReadyMade() }) {
                is ApiResult.Success -> _state.update { it.copy(readyMade = rm.data) }
                else -> {}
            }
            when (val d = client.executeRead { it.listDebts() }) {
                is ApiResult.Success -> _state.update { it.copy(debts = d.data) }
                else -> {}
            }
            when (val e = client.executeRead { it.listExpenses() }) {
                is ApiResult.Success -> _state.update { it.copy(expenses = e.data) }
                else -> {}
            }
            when (val t = client.executeRead { it.listWorkerTailors() }) {
                is ApiResult.Success -> _state.update { it.copy(tailors = t.data) }
                else -> {}
            }
            _state.update { it.copy(isLoading = false) }
        }
    }

    fun submitCustomOrder(req: CreateCustomOrderRequest, existingKey: String? = null, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/custom",
                payload = req,
                existingIdempotencyKey = existingKey
            ) { api, key -> api.createCustomOrder(key, req) }
            handleMutationOutcome(res, "تم تسجيل طلب التفصيل بنجاح", onSuccess)
        }
    }

    fun submitUnifiedOrder(req: CreateUnifiedOrderRequest, existingKey: String? = null, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/unified",
                payload = req,
                existingIdempotencyKey = existingKey
            ) { api, key -> api.createUnifiedOrder(key, req) }
            handleMutationOutcome(res, "تم تسجيل طلب الزبون الشامل بنجاح", onSuccess)
        }
    }

    fun submitTailoringOnly(req: CreateTailoringOnlyRequest, existingKey: String? = null, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/tailoring-only",
                payload = req,
                existingIdempotencyKey = existingKey
            ) { api, key -> api.createTailoringOnlyOrder(key, req) }
            handleMutationOutcome(res, "تم تسجيل طلب الخياطة بنجاح", onSuccess)
        }
    }

    fun submitBricole(req: CreateBricoleRequest, existingKey: String? = null, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/bricole",
                payload = req,
                existingIdempotencyKey = existingKey
            ) { api, key -> api.createBricoleOrder(key, req) }
            handleMutationOutcome(res, "تم تسجيل البريكول بنجاح", onSuccess)
        }
    }

    fun submitFabricSale(req: CreateFabricSaleRequest, existingKey: String? = null, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/fabric-sale",
                payload = req,
                existingIdempotencyKey = existingKey
            ) { api, key -> api.createFabricSale(key, req) }
            handleMutationOutcome(res, "تم تسجيل بيع القماش بنجاح", onSuccess)
        }
    }

    fun addDeposit(orderId: String, req: AddDepositRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/$orderId/deposits",
                payload = req
            ) { api, key -> api.addOrderDeposit(orderId, key, req) }
            handleMutationOutcome(res, "تمت إضافة دفعة العربون للصندوق", onSuccess)
        }
    }

    fun markReadyForPickup(orderId: String) {
        if (_state.value.isSubmitting) return
        val req = UpdateOrderStatusRequest(OrderStatus.READY_FOR_PICKUP)
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "PATCH",
                endpoint = "/api/v1/orders/$orderId/status",
                payload = req
            ) { api, key -> api.updateOrderStatus(orderId, key, req) }
            handleMutationOutcome(res, "تم تحويل الطلب إلى جاهز للاستلام") {}
        }
    }

    fun deliverOrder(orderId: String, req: DeliverOrderRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/$orderId/deliver",
                payload = req
            ) { api, key -> api.deliverOrder(orderId, key, req) }
            handleMutationOutcome(res, "تم تسليم الطلب وتسويته بنجاح", onSuccess)
        }
    }

    fun deliverOrderItems(orderId: String, req: DeliverOrderItemsRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/$orderId/deliver-items",
                payload = req
            ) { api, key -> api.deliverOrderItems(orderId, key, req) }
            handleMutationOutcome(res, "تم تسجيل التسليم وتسوية الحساب بنجاح", onSuccess)
        }
    }

    fun markOrderItemReady(orderId: String, itemId: String, isAfterAlteration: Boolean = false) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/$orderId/items/$itemId/ready",
                payload = mapOf<String, String>()
            ) { api, key -> api.markOrderItemReady(orderId, itemId, key) }
            val msg = if (isAfterAlteration) {
                "انتهى تعديل القطعة وأصبحت جاهزة"
            } else {
                "تم تجهيز القطعة وترحيل خياطتها للورشة"
            }
            handleMutationOutcome(res, msg) {}
        }
    }

    fun sendItemToAlteration(orderId: String, itemId: String, reason: String, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        val req = SendItemAlterationRequest(reason = reason.trim())
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/$orderId/items/$itemId/alteration",
                payload = req
            ) { api, key -> api.sendItemToAlteration(orderId, itemId, key, req) }
            handleMutationOutcome(res, "تم إرجاع القطعة للورشة للتعديل", onSuccess)
        }
    }

    fun redeliverAlteredItem(orderId: String, itemId: String) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/$orderId/items/$itemId/redeliver",
                payload = mapOf<String, String>()
            ) { api, key -> api.redeliverAlteredItem(orderId, itemId, key) }
            handleMutationOutcome(res, "تمت إعادة تسليم القطعة بعد التعديل بنجاح") {}
        }
    }

    fun cancelOrder(orderId: String, req: CancelOrderRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/orders/$orderId/cancel",
                payload = req
            ) { api, key -> api.cancelOrder(orderId, key, req) }
            handleMutationOutcome(res, "تم إلغاء الطلب وتوثيق السبب", onSuccess)
        }
    }

    fun produceReadyMade(req: ProduceReadyMadeRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/ready-made/produce",
                payload = req
            ) { api, key -> api.produceReadyMade(key, req) }
            handleMutationOutcome(res, "تم تحويل القماش إلى عباية جاهزة بالمخزون", onSuccess)
        }
    }

    fun sellReadyMade(abayaId: String, req: SellReadyMadeRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/ready-made/$abayaId/sell",
                payload = req
            ) { api, key -> api.sellReadyMade(abayaId, key, req) }
            handleMutationOutcome(res, "تم بيع العباية الجاهزة بنجاح", onSuccess)
        }
    }

    fun returnReadyMade(abayaId: String, condition: ReadyMadeStatus, reason: String, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        val req = ReturnReadyMadeRequest(returnCondition = condition, reason = reason)
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/ready-made/$abayaId/return",
                payload = req
            ) { api, key -> api.returnReadyMade(abayaId, key, req) }
            handleMutationOutcome(res, "تم تسجيل إرجاع العباية الجاهزة", onSuccess)
        }
    }

    fun repayDebt(debtId: String, req: RepayDebtRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/debts/$debtId/payments",
                payload = req
            ) { api, key -> api.repayDebt(debtId, key, req) }
            handleMutationOutcome(res, "تم تسجيل دفعة سداد الدين في الصندوق", onSuccess)
        }
    }

    fun createExpense(req: CreateExpenseRequest, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/expenses",
                payload = req
            ) { api, key -> api.createExpense(key, req) }
            handleMutationOutcome(res, "تم تسجيل المصروف بنجاح", onSuccess)
        }
    }

    fun giveTailorAdvance(tailorId: String, amountDzd: Long, notes: String?, onSuccess: () -> Unit) {
        if (_state.value.isSubmitting) return
        val req = TailorAdvanceRequest(amountDzd = amountDzd, notes = notes?.takeIf { it.isNotBlank() })
        viewModelScope.launch {
            _state.update { it.copy(isSubmitting = true, bannerMessage = null) }
            val res = client.executeIdempotentMutation(
                method = "POST",
                endpoint = "/api/v1/tailors/$tailorId/advance",
                payload = req
            ) { api, key -> api.createTailorAdvance(tailorId, key, req) }
            handleMutationOutcome(res, "تم تسجيل السلفة للخياط وخصمها من الصندوق", onSuccess)
        }
    }

    private fun <T> handleMutationOutcome(
        res: ApiResult<T>,
        successMessage: String,
        onSuccess: () -> Unit
    ) {
        when (res) {
            is ApiResult.Success -> {
                _state.update {
                    it.copy(
                        isSubmitting = false,
                        bannerMessage = successMessage,
                        isErrorBanner = false,
                        retryableKey = null
                    )
                }
                refreshAll()
                onSuccess()
            }
            is ApiResult.NetworkRetryable -> {
                _state.update {
                    it.copy(
                        isSubmitting = false,
                        bannerMessage = res.message,
                        isErrorBanner = true,
                        retryableKey = res.idempotencyKey
                    )
                }
            }
            is ApiResult.Error -> {
                _state.update {
                    it.copy(
                        isSubmitting = false,
                        bannerMessage = res.message,
                        isErrorBanner = true,
                        retryableKey = null
                    )
                }
            }
        }
    }
}
