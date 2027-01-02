package dz.mystore.core.data.remote

import retrofit2.Response
import retrofit2.http.Body
import retrofit2.http.GET
import retrofit2.http.Header
import retrofit2.http.PATCH
import retrofit2.http.POST
import retrofit2.http.PUT
import retrofit2.http.Path
import retrofit2.http.Query

interface MyStoreApi {
    // Auth
    @POST("api/v1/auth/login")
    suspend fun login(@Body req: LoginRequestDto): Response<AuthTokensResponseDto>

    @POST("api/v1/auth/refresh")
    suspend fun refresh(@Body req: RefreshRequestDto): Response<AuthTokensResponseDto>

    @POST("api/v1/auth/logout")
    suspend fun logout(@Body req: LogoutRequestDto): Response<Unit>

    // Worker Operations (Strictly Worker DTOs)
    @GET("api/v1/fabrics")
    suspend fun listWorkerFabrics(): Response<List<WorkerFabricDto>>

    @GET("api/v1/orders")
    suspend fun listWorkerOrders(
        @Query("status") status: String? = null,
        @Query("q") q: String? = null
    ): Response<List<WorkerOrderDto>>

    @POST("api/v1/orders/custom")
    suspend fun createCustomOrder(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateCustomOrderRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/bricole")
    suspend fun createBricoleOrder(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateBricoleRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/tailoring-only")
    suspend fun createTailoringOnlyOrder(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateTailoringOnlyRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/unified")
    suspend fun createUnifiedOrder(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateUnifiedOrderRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/fabric-sale")
    suspend fun createFabricSale(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateFabricSaleRequest
    ): Response<WorkerFabricSaleDto>

    @POST("api/v1/orders/{id}/deposits")
    suspend fun addOrderDeposit(
        @Path("id") orderId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: AddDepositRequest
    ): Response<WorkerOrderDto>

    @PATCH("api/v1/orders/{id}/status")
    suspend fun updateOrderStatus(
        @Path("id") orderId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: UpdateOrderStatusRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/{id}/deliver")
    suspend fun deliverOrder(
        @Path("id") orderId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: DeliverOrderRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/{id}/deliver-items")
    suspend fun deliverOrderItems(
        @Path("id") orderId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: DeliverOrderItemsRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/{id}/items/{itemId}/ready")
    suspend fun markOrderItemReady(
        @Path("id") orderId: String,
        @Path("itemId") itemId: String,
        @Header("Idempotency-Key") idempotencyKey: String
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/{id}/items/{itemId}/alteration")
    suspend fun sendItemToAlteration(
        @Path("id") orderId: String,
        @Path("itemId") itemId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: SendItemAlterationRequest
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/{id}/items/{itemId}/redeliver")
    suspend fun redeliverAlteredItem(
        @Path("id") orderId: String,
        @Path("itemId") itemId: String,
        @Header("Idempotency-Key") idempotencyKey: String
    ): Response<WorkerOrderDto>

    @POST("api/v1/orders/{id}/cancel")
    suspend fun cancelOrder(
        @Path("id") orderId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CancelOrderRequest
    ): Response<WorkerOrderDto>

    // Ready-Made Abayas (Worker)
    @GET("api/v1/ready-made")
    suspend fun listWorkerReadyMade(@Query("status") status: String? = null): Response<List<WorkerReadyMadeDto>>

    @POST("api/v1/ready-made/produce")
    suspend fun produceReadyMade(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: ProduceReadyMadeRequest
    ): Response<WorkerReadyMadeDto>

    @POST("api/v1/ready-made/{id}/sell")
    suspend fun sellReadyMade(
        @Path("id") abayaId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: SellReadyMadeRequest
    ): Response<WorkerReadyMadeSaleDto>

    @POST("api/v1/ready-made/{id}/return")
    suspend fun returnReadyMade(
        @Path("id") abayaId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: ReturnReadyMadeRequest
    ): Response<WorkerReadyMadeDto>

    // Debts & Expenses
    @GET("api/v1/debts")
    suspend fun listDebts(@Query("status") status: String? = null): Response<List<CustomerDebtDto>>

    @POST("api/v1/debts/{id}/payments")
    suspend fun repayDebt(
        @Path("id") debtId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: RepayDebtRequest
    ): Response<CustomerDebtDto>

    @GET("api/v1/expenses")
    suspend fun listExpenses(): Response<List<ExpenseDto>>

    @POST("api/v1/expenses")
    suspend fun createExpense(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateExpenseRequest
    ): Response<ExpenseDto>

    // Worker-Safe Tailors Selector & Cash Advances (Admin + Worker)
    @GET("api/v1/tailors")
    suspend fun listWorkerTailors(): Response<List<WorkerTailorDto>>

    @POST("api/v1/tailors/{id}/advance")
    suspend fun createTailorAdvance(
        @Path("id") tailorId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: TailorAdvanceRequest
    ): Response<TailorAdvanceDto>

    // Admin Endpoints (In-Memory Only in :feature-admin!)
    @GET("api/v1/admin/reports/dashboard")
    suspend fun getAdminDashboard(
        @Query("period") period: String = "monthly",
        @Query("from") from: String? = null,
        @Query("to") to: String? = null
    ): Response<AdminDashboardReportDto>

    @GET("api/v1/fabrics")
    suspend fun listAdminFabrics(): Response<List<AdminFabricDto>>

    @POST("api/v1/admin/fabrics")
    suspend fun createAdminFabric(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateFabricAdminRequest
    ): Response<AdminFabricDto>

    @POST("api/v1/admin/fabrics/gamme")
    suspend fun createAdminFabricGamme(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateFabricGammeAdminRequest
    ): Response<List<AdminFabricDto>>

    @POST("api/v1/admin/fabrics/gamme/restock")
    suspend fun restockAdminFabricGamme(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: RestockFabricGammeAdminRequest
    ): Response<List<AdminFabricDto>>

    @POST("api/v1/admin/fabrics/{id}/restock")
    suspend fun restockAdminFabric(
        @Path("id") fabricId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: RestockFabricAdminRequest
    ): Response<AdminFabricDto>

    @POST("api/v1/admin/fabrics/{id}/adjust-stock")
    suspend fun adjustAdminFabricStock(
        @Path("id") fabricId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: AdjustFabricStockAdminRequest
    ): Response<AdminFabricDto>

    @PATCH("api/v1/admin/fabrics/{id}")
    suspend fun updateAdminFabric(
        @Path("id") fabricId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: UpdateFabricAdminRequest
    ): Response<AdminFabricDto>

    @POST("api/v1/admin/ready-made/opening")
    suspend fun createOpeningReadyMade(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateOpeningReadyMadeRequest
    ): Response<List<AdminReadyMadeDto>>

    @GET("api/v1/admin/ready-made/batches")
    suspend fun listReadyMadeBatches(
        @Query("status") status: String? = null
    ): Response<List<AdminReadyMadeBatchDto>>

    @POST("api/v1/admin/ready-made/batches")
    suspend fun openReadyMadeBatch(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: OpenReadyMadeBatchRequest
    ): Response<AdminReadyMadeBatchDto>

    @POST("api/v1/admin/ready-made/batches/{id}/add-fabric")
    suspend fun addFabricToBatch(
        @Path("id") batchId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: AddBatchFabricRequest
    ): Response<AdminReadyMadeBatchDto>

    @POST("api/v1/admin/ready-made/batches/{id}/receive")
    suspend fun receiveFromBatch(
        @Path("id") batchId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: ReceiveReadyMadeBatchRequest
    ): Response<AdminReadyMadeBatchDto>

    @POST("api/v1/admin/ready-made/batches/{id}/close")
    suspend fun closeReadyMadeBatch(
        @Path("id") batchId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CloseReadyMadeBatchRequest
    ): Response<AdminReadyMadeBatchDto>

    @POST("api/v1/admin/opening-balance")
    suspend fun createOpeningBalance(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: OpeningBalanceAdminRequest
    ): Response<Unit>

    @GET("api/v1/admin/settings")
    suspend fun getShopSettings(): Response<ShopSettingsDto>

    @PUT("api/v1/admin/settings/tailoring-cut")
    suspend fun updateTailoringCut(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: UpdateTailoringCutRequest
    ): Response<ShopSettingsDto>

    @GET("api/v1/admin/tailors")
    suspend fun listAdminTailors(): Response<List<AdminTailorSummaryDto>>

    @POST("api/v1/admin/tailors")
    suspend fun createAdminTailor(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateTailorAdminRequest
    ): Response<AdminTailorSummaryDto>

    @GET("api/v1/admin/tailors/unallocated-work")
    suspend fun listUnallocatedTailorWork(): Response<List<UnallocatedTailorWorkDto>>

    @POST("api/v1/admin/tailors/allocate")
    suspend fun allocateTailorWork(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: AllocateTailorWorkRequest
    ): Response<TailorWorkAllocationDto>

    @POST("api/v1/admin/tailors/allocate-bulk")
    suspend fun bulkAllocateTailorWork(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: BulkAllocateTailorWorkRequest
    ): Response<BulkTailorWorkAllocationDto>

    @GET("api/v1/admin/tailors/{id}/statement")
    suspend fun getTailorStatement(@Path("id") tailorId: String): Response<TailorStatementDto>

    @POST("api/v1/admin/tailors/{id}/accrue-salary")
    suspend fun accrueMonthlySalary(
        @Path("id") tailorId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: AccrueMonthlySalaryRequest
    ): Response<TailorMonthlySalaryDto>

    @GET("api/v1/admin/atelier/summary")
    suspend fun getAtelierSummary(): Response<AtelierSummaryDto>

    @GET("api/v1/admin/tailors/balance")
    suspend fun getTailorBalances(): Response<List<TailorBalanceDto>>

    @POST("api/v1/admin/tailors/payouts")
    suspend fun createTailorPayout(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: TailorPayoutAdminRequest
    ): Response<Unit>

    @POST("api/v1/admin/owner-draws")
    suspend fun createOwnerDraw(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: OwnerEquityAdminRequest
    ): Response<Unit>

    @POST("api/v1/admin/owner-injections")
    suspend fun createOwnerInjection(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: OwnerEquityAdminRequest
    ): Response<Unit>

    @POST("api/v1/admin/cashbox/reconciliations")
    suspend fun createCashboxReconciliation(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CashboxReconciliationAdminRequest
    ): Response<CashboxReconciliationDto>

    @GET("api/v1/admin/users")
    suspend fun listAdminUsers(): Response<List<AdminUserDto>>

    @POST("api/v1/admin/users")
    suspend fun createAdminUser(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: CreateUserAdminRequest
    ): Response<AdminUserDto>

    @PATCH("api/v1/admin/users/{id}/status")
    suspend fun updateAdminUserStatus(
        @Path("id") userId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: UpdateUserStatusAdminRequest
    ): Response<AdminUserDto>

    @GET("api/v1/admin/audit-logs")
    suspend fun listAuditLogs(@Query("limit") limit: Int = 100): Response<List<AuditLogDto>>

    @POST("api/v1/admin/ready-made/{id}/write-off")
    suspend fun writeOffReadyMade(
        @Path("id") abayaId: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body req: WriteOffRequest
    ): Response<Unit>
}
