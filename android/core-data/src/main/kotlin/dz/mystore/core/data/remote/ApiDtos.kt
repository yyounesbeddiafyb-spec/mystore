package dz.mystore.core.data.remote

import dz.mystore.core.model.CancellationFabricAction
import dz.mystore.core.model.DebtStatus
import dz.mystore.core.model.DepositCancelAction
import dz.mystore.core.model.ExpenseCategory
import dz.mystore.core.model.OrderItemKind
import dz.mystore.core.model.OrderItemStatus
import dz.mystore.core.model.OrderStatus
import dz.mystore.core.model.OrderType
import dz.mystore.core.model.ReadyMadeBatchStatus
import dz.mystore.core.model.ReadyMadeStatus
import dz.mystore.core.model.ReconciliationStatus
import dz.mystore.core.model.TailorCompType
import dz.mystore.core.model.TailoringShareMode
import dz.mystore.core.model.UserRole
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// ============================================================================
// Standard API Error & Auth DTOs
// ============================================================================

@Serializable
data class ApiErrorDto(
    val code: String = "UNKNOWN",
    val message: String = "حدث خطأ غير متوقع"
)

@Serializable
data class LoginRequestDto(val username: String, val password: String)

@Serializable
data class RefreshRequestDto(@SerialName("refresh_token") val refreshToken: String)

@Serializable
data class LogoutRequestDto(@SerialName("refresh_token") val refreshToken: String)

@Serializable
data class AuthUserProfileDto(
    val id: String,
    val username: String,
    @SerialName("full_name") val fullName: String,
    val role: UserRole
)

@Serializable
data class AuthTokensResponseDto(
    @SerialName("access_token") val accessToken: String,
    @SerialName("refresh_token") val refreshToken: String,
    @SerialName("expires_in_secs") val expiresInSecs: Long,
    val user: AuthUserProfileDto
)

// ============================================================================
// Worker-Safe Response DTOs (Strictly ZERO secret financial fields)
// ============================================================================

@Serializable
data class WorkerFabricDto(
    val id: String,
    val sku: String? = null,
    val name: String,
    @SerialName("fabric_group") val fabricGroup: String? = null,
    val color: String? = null,
    @SerialName("sale_price_per_meter_dzd") val salePricePerMeterDzd: Long,
    @SerialName("available_cm") val availableCm: Long,
    @SerialName("is_low_stock") val isLowStock: Boolean,
    @SerialName("is_active") val isActive: Boolean
)

@Serializable
data class WorkerOrderItemDto(
    val id: String,
    @SerialName("item_index") val itemIndex: Int,
    @SerialName("item_kind") val itemKind: OrderItemKind = OrderItemKind.CUSTOM_SHOP_FABRIC,
    @SerialName("item_status") val itemStatus: OrderItemStatus = OrderItemStatus.IN_PROGRESS,
    @SerialName("is_delivered") val isDelivered: Boolean = false,
    val description: String,
    @SerialName("fabric_id") val fabricId: String? = null,
    @SerialName("fabric_name") val fabricName: String? = null,
    @SerialName("length_cm") val lengthCm: Int = 0,
    @SerialName("fabric_sale_price_per_meter_dzd") val fabricSalePricePerMeterDzd: Long = 0,
    @SerialName("fabric_sale_total_dzd") val fabricSaleTotalDzd: Long = 0,
    @SerialName("tailoring_price_dzd") val tailoringPriceDzd: Long = 0,
    @SerialName("ready_at") val readyAt: String? = null,
    @SerialName("delivered_at") val deliveredAt: String? = null,
    @SerialName("alteration_count") val alterationCount: Int = 0,
    @SerialName("last_alteration_note") val lastAlterationNote: String? = null,
    @SerialName("last_redelivered_at") val lastRedeliveredAt: String? = null
)

@Serializable
data class WorkerOrderDto(
    val id: String,
    @SerialName("order_number") val orderNumber: Long,
    @SerialName("order_type") val orderType: OrderType,
    val status: OrderStatus,
    @SerialName("customer_id") val customerId: String,
    @SerialName("customer_name") val customerName: String,
    @SerialName("customer_phone") val customerPhone: String? = null,
    @SerialName("fabric_total_dzd") val fabricTotalDzd: Long,
    @SerialName("tailoring_total_dzd") val tailoringTotalDzd: Long,
    @SerialName("total_amount_dzd") val totalAmountDzd: Long,
    @SerialName("deposit_paid_dzd") val depositPaidDzd: Long,
    @SerialName("unapplied_deposit_dzd") val unappliedDepositDzd: Long = 0,
    @SerialName("delivered_items_total_dzd") val deliveredItemsTotalDzd: Long = 0,
    @SerialName("remaining_items_total_dzd") val remainingItemsTotalDzd: Long = 0,
    @SerialName("remaining_before_delivery_dzd") val remainingBeforeDeliveryDzd: Long,
    @SerialName("delivery_cash_paid_dzd") val deliveryCashPaidDzd: Long = 0,
    @SerialName("delivery_concession_dzd") val deliveryConcessionDzd: Long = 0,
    @SerialName("debt_created_dzd") val debtCreatedDzd: Long = 0,
    @SerialName("due_date") val dueDate: String? = null,
    @SerialName("hold_until_date") val holdUntilDate: String? = null,
    @SerialName("ready_items_count") val readyItemsCount: Int = 0,
    @SerialName("delivered_items_count") val deliveredItemsCount: Int = 0,
    @SerialName("in_alteration_items_count") val inAlterationItemsCount: Int = 0,
    val notes: String? = null,
    val items: List<WorkerOrderItemDto> = emptyList(),
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class WorkerFabricSaleDto(
    val id: String,
    @SerialName("sale_number") val saleNumber: Long,
    @SerialName("gross_sale_total_dzd") val grossSaleTotalDzd: Long,
    @SerialName("discount_dzd") val discountDzd: Long,
    @SerialName("net_sale_total_dzd") val netSaleTotalDzd: Long,
    @SerialName("cash_paid_dzd") val cashPaidDzd: Long,
    @SerialName("debt_created_dzd") val debtCreatedDzd: Long
)

@Serializable
data class WorkerReadyMadeDto(
    val id: String,
    val sku: String? = null,
    val title: String,
    @SerialName("model_style") val modelStyle: String? = null,
    @SerialName("size_label") val sizeLabel: String? = null,
    val color: String? = null,
    val status: ReadyMadeStatus,
    @SerialName("fabric_id") val fabricId: String? = null,
    @SerialName("fabric_name") val fabricName: String,
    @SerialName("fabric_length_cm") val fabricLengthCm: Int? = null,
    @SerialName("suggested_sale_price_dzd") val suggestedSalePriceDzd: Long? = null
)

@Serializable
data class WorkerReadyMadeSaleDto(
    @SerialName("sale_id") val saleId: String,
    @SerialName("sale_number") val saleNumber: Long,
    @SerialName("agreed_sale_price_dzd") val agreedSalePriceDzd: Long,
    @SerialName("cash_paid_dzd") val cashPaidDzd: Long,
    @SerialName("debt_created_dzd") val debtCreatedDzd: Long
)

/**
 * Worker-safe Tailor selector for giving cash advances:
 * STRUCTURALLY strips monthly salary, payable balance, advances total, and atelier margins!
 */
@Serializable
data class WorkerTailorDto(
    val id: String,
    @SerialName("full_name") val fullName: String
)

@Serializable
data class TailorAdvanceRequest(
    @SerialName("amount_dzd") val amountDzd: Long,
    val notes: String? = null
)

@Serializable
data class TailorAdvanceDto(
    val id: String,
    @SerialName("tailor_id") val tailorId: String,
    @SerialName("tailor_name") val tailorName: String,
    @SerialName("amount_dzd") val amountDzd: Long,
    val notes: String? = null,
    @SerialName("given_by_name") val givenByName: String,
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class CustomerDebtDto(
    val id: String,
    @SerialName("customer_name") val customerName: String,
    @SerialName("customer_phone") val customerPhone: String? = null,
    @SerialName("original_amount_dzd") val originalAmountDzd: Long,
    @SerialName("paid_amount_dzd") val paidAmountDzd: Long,
    @SerialName("remaining_amount_dzd") val remainingAmountDzd: Long,
    val status: DebtStatus,
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class ExpenseDto(
    val id: String,
    val category: ExpenseCategory,
    @SerialName("amount_dzd") val amountDzd: Long,
    val description: String,
    @SerialName("expense_date") val expenseDate: String,
    @SerialName("created_by_name") val createdByName: String
)

// ============================================================================
// Worker Operational Request DTOs (Zero Floats!)
// ============================================================================

@Serializable
data class CustomOrderItemRequest(
    @SerialName("fabric_id") val fabricId: String,
    @SerialName("length_cm") val lengthCm: Int,
    @SerialName("tailoring_price_dzd") val tailoringPriceDzd: Long,
    val description: String
)

@Serializable
data class CreateCustomOrderRequest(
    @SerialName("customer_name") val customerName: String,
    @SerialName("customer_phone") val customerPhone: String? = null,
    val items: List<CustomOrderItemRequest>,
    @SerialName("deposit_paid_dzd") val depositPaidDzd: Long = 0,
    val notes: String? = null
)

@Serializable
data class BricoleFabricRequest(
    @SerialName("fabric_id") val fabricId: String,
    @SerialName("length_cm") val lengthCm: Int,
    val description: String? = null
)

@Serializable
data class CreateBricoleRequest(
    @SerialName("customer_name") val customerName: String,
    @SerialName("customer_phone") val customerPhone: String? = null,
    val description: String,
    @SerialName("tailoring_price_dzd") val tailoringPriceDzd: Long,
    @SerialName("fabric_items") val fabricItems: List<BricoleFabricRequest> = emptyList(),
    @SerialName("deposit_paid_dzd") val depositPaidDzd: Long = 0,
    @SerialName("delivered_immediately") val deliveredImmediately: Boolean = false,
    val notes: String? = null
)

@Serializable
data class CreateTailoringOnlyRequest(
    @SerialName("customer_name") val customerName: String,
    @SerialName("customer_phone") val customerPhone: String? = null,
    val description: String? = null,
    @SerialName("total_amount_dzd") val totalAmountDzd: Long,
    @SerialName("deposit_paid_dzd") val depositPaidDzd: Long = 0,
    val notes: String? = null
)

@Serializable
data class FabricSaleItemRequest(
    @SerialName("fabric_id") val fabricId: String,
    @SerialName("length_cm") val lengthCm: Int
)

@Serializable
data class CreateFabricSaleRequest(
    @SerialName("customer_name") val customerName: String? = null,
    @SerialName("customer_phone") val customerPhone: String? = null,
    val items: List<FabricSaleItemRequest>,
    @SerialName("discount_dzd") val discountDzd: Long = 0,
    @SerialName("discount_reason") val discountReason: String? = null,
    @SerialName("cash_paid_dzd") val cashPaidDzd: Long,
    @SerialName("debt_created_dzd") val debtCreatedDzd: Long = 0
)

@Serializable
data class AddDepositRequest(
    @SerialName("amount_dzd") val amountDzd: Long,
    val notes: String? = null
)

@Serializable
data class UnifiedOrderItemRequest(
    @SerialName("item_kind") val itemKind: OrderItemKind,
    val description: String,
    @SerialName("fabric_id") val fabricId: String? = null,
    @SerialName("length_cm") val lengthCm: Int? = null,
    @SerialName("tailoring_price_dzd") val tailoringPriceDzd: Long = 0
)

@Serializable
data class CreateUnifiedOrderRequest(
    @SerialName("customer_name") val customerName: String,
    @SerialName("customer_phone") val customerPhone: String? = null,
    val items: List<UnifiedOrderItemRequest>,
    @SerialName("deposit_paid_dzd") val depositPaidDzd: Long = 0,
    val notes: String? = null
)

@Serializable
data class UpdateOrderStatusRequest(val status: OrderStatus)

@Serializable
data class DeliverOrderRequest(
    @SerialName("delivery_cash_paid_dzd") val deliveryCashPaidDzd: Long,
    @SerialName("delivery_concession_dzd") val deliveryConcessionDzd: Long = 0,
    @SerialName("concession_reason") val concessionReason: String? = null,
    @SerialName("debt_created_dzd") val debtCreatedDzd: Long = 0,
    val notes: String? = null
)

@Serializable
data class DeliverOrderItemsRequest(
    @SerialName("item_ids") val itemIds: List<String>,
    @SerialName("delivery_cash_paid_dzd") val deliveryCashPaidDzd: Long,
    @SerialName("delivery_concession_dzd") val deliveryConcessionDzd: Long = 0,
    @SerialName("concession_reason") val concessionReason: String? = null,
    @SerialName("debt_created_dzd") val debtCreatedDzd: Long = 0,
    @SerialName("hold_until_date") val holdUntilDate: String? = null,
    val notes: String? = null
)

@Serializable
data class SendItemAlterationRequest(
    val reason: String
)

@Serializable
data class CancelFabricDispositionRequest(
    @SerialName("order_item_id") val orderItemId: String,
    val action: CancellationFabricAction,
    @SerialName("ready_made_title") val readyMadeTitle: String? = null,
    @SerialName("suggested_sale_price_dzd") val suggestedSalePriceDzd: Long? = null
)

@Serializable
data class CancelOrderRequest(
    val reason: String,
    @SerialName("deposit_action") val depositAction: DepositCancelAction,
    @SerialName("refund_dzd") val refundDzd: Long? = null,
    @SerialName("tailoring_completed") val tailoringCompleted: Boolean = false,
    @SerialName("fabric_dispositions") val fabricDispositions: List<CancelFabricDispositionRequest> = emptyList()
)

@Serializable
data class ProduceReadyMadeRequest(
    @SerialName("fabric_id") val fabricId: String,
    @SerialName("length_cm") val lengthCm: Int,
    @SerialName("tailoring_cost_dzd") val tailoringCostDzd: Long,
    val title: String,
    @SerialName("size_label") val sizeLabel: String? = null,
    val color: String? = null,
    @SerialName("suggested_sale_price_dzd") val suggestedSalePriceDzd: Long? = null
)

@Serializable
data class SellReadyMadeRequest(
    @SerialName("agreed_sale_price_dzd") val agreedSalePriceDzd: Long,
    @SerialName("cash_paid_dzd") val cashPaidDzd: Long,
    @SerialName("debt_created_dzd") val debtCreatedDzd: Long = 0,
    @SerialName("customer_name") val customerName: String? = null,
    @SerialName("customer_phone") val customerPhone: String? = null
)

@Serializable
data class ReturnReadyMadeRequest(
    @SerialName("return_condition") val returnCondition: ReadyMadeStatus,
    val reason: String
)

@Serializable
data class RepayDebtRequest(
    @SerialName("paid_dzd") val paidDzd: Long,
    val notes: String? = null
)

@Serializable
data class CreateExpenseRequest(
    val category: ExpenseCategory,
    @SerialName("amount_dzd") val amountDzd: Long,
    val description: String
)

// ============================================================================
// Admin-Only DTOs (Consumed EXCLUSIVELY by :feature-admin in-memory!)
// ============================================================================

@Serializable
data class AdminFabricDto(
    val id: String,
    val sku: String? = null,
    val name: String,
    @SerialName("fabric_group") val fabricGroup: String? = null,
    val color: String? = null,
    @SerialName("purchase_price_per_meter_dzd") val purchasePricePerMeterDzd: Long,
    @SerialName("sale_price_per_meter_dzd") val salePricePerMeterDzd: Long,
    @SerialName("available_cm") val availableCm: Long,
    @SerialName("inventory_value_dzd") val inventoryValueDzd: Long,
    @SerialName("is_low_stock") val isLowStock: Boolean,
    @SerialName("is_estimated_stock") val isEstimatedStock: Boolean = false,
    @SerialName("is_active") val isActive: Boolean
)

@Serializable
data class CreateFabricAdminRequest(
    val name: String,
    @SerialName("fabric_group") val fabricGroup: String? = null,
    val color: String? = null,
    @SerialName("purchase_price_per_meter_dzd") val purchasePricePerMeterDzd: Long,
    @SerialName("sale_price_per_meter_dzd") val salePricePerMeterDzd: Long,
    @SerialName("initial_available_cm") val initialAvailableCm: Long = 0,
    @SerialName("pay_from_cashbox") val payFromCashbox: Boolean = false,
    @SerialName("is_estimated_stock") val isEstimatedStock: Boolean = false
)

@Serializable
data class GammeColorInputDto(
    val color: String,
    @SerialName("initial_available_cm") val initialAvailableCm: Long = 0,
    @SerialName("low_stock_threshold_cm") val lowStockThresholdCm: Long? = null,
    val sku: String? = null
)

@Serializable
data class CreateFabricGammeAdminRequest(
    @SerialName("gamme_name") val gammeName: String,
    @SerialName("supplier_note") val supplierNote: String? = null,
    @SerialName("purchase_price_per_meter_dzd") val purchasePricePerMeterDzd: Long,
    @SerialName("sale_price_per_meter_dzd") val salePricePerMeterDzd: Long,
    @SerialName("pay_from_cashbox") val payFromCashbox: Boolean = false,
    @SerialName("is_estimated_stock") val isEstimatedStock: Boolean = false,
    val colors: List<GammeColorInputDto>
)

@Serializable
data class GammeRestockLineInputDto(
    @SerialName("fabric_id") val fabricId: String,
    @SerialName("added_cm") val addedCm: Int
)

@Serializable
data class RestockFabricGammeAdminRequest(
    val items: List<GammeRestockLineInputDto>,
    @SerialName("total_cost_dzd") val totalCostDzd: Long,
    @SerialName("supplier_name") val supplierName: String? = null,
    val notes: String? = null
)

@Serializable
data class AdjustFabricStockAdminRequest(
    @SerialName("actual_available_cm") val actualAvailableCm: Long,
    @SerialName("mark_as_exact") val markAsExact: Boolean = false,
    val reason: String? = null
)

@Serializable
data class RestockFabricAdminRequest(
    @SerialName("added_cm") val addedCm: Int,
    @SerialName("total_cost_dzd") val totalCostDzd: Long,
    @SerialName("supplier_name") val supplierName: String? = null
)

@Serializable
data class UpdateFabricAdminRequest(
    @SerialName("fabric_group") val fabricGroup: String? = null,
    @SerialName("sale_price_per_meter_dzd") val salePricePerMeterDzd: Long? = null,
    @SerialName("is_estimated_stock") val isEstimatedStock: Boolean? = null,
    @SerialName("is_active") val isActive: Boolean? = null,
    val reason: String? = null
)

@Serializable
data class WorkerConcessionSummaryDto(
    @SerialName("user_id") val userId: String,
    @SerialName("full_name") val fullName: String,
    @SerialName("concession_count") val concessionCount: Long,
    @SerialName("total_concession_dzd") val totalConcessionDzd: Long
)

@Serializable
data class DailyTrendPointDto(
    val date: String,
    @SerialName("cash_in_dzd") val cashInDzd: Long,
    @SerialName("cash_out_dzd") val cashOutDzd: Long,
    @SerialName("net_profit_dzd") val netProfitDzd: Long
)

@Serializable
data class AdminDashboardReportDto(
    @SerialName("from_date") val fromDate: String,
    @SerialName("to_date") val toDate: String,
    @SerialName("cashbox_balance_dzd") val cashboxBalanceDzd: Long,
    @SerialName("fabric_inventory_value_dzd") val fabricInventoryValueDzd: Long,
    @SerialName("fabric_remaining_cm") val fabricRemainingCm: Long,
    @SerialName("ready_made_in_stock_count") val readyMadeInStockCount: Long,
    @SerialName("ready_made_inventory_value_dzd") val readyMadeInventoryValueDzd: Long,
    @SerialName("wip_fabric_value_dzd") val wipFabricValueDzd: Long,
    @SerialName("wip_ready_made_fabric_value_dzd") val wipReadyMadeFabricValueDzd: Long = 0,
    @SerialName("open_deposits_liability_dzd") val openDepositsLiabilityDzd: Long,
    @SerialName("open_customer_debts_dzd") val openCustomerDebtsDzd: Long,
    @SerialName("tailor_payable_liability_dzd") val tailorPayableLiabilityDzd: Long,
    @SerialName("balance_sheet_discrepancy_dzd") val balanceSheetDiscrepancyDzd: Long,
    @SerialName("period_cash_in_dzd") val periodCashInDzd: Long,
    @SerialName("period_cash_out_dzd") val periodCashOutDzd: Long,
    @SerialName("period_fabric_consumed_cm") val periodFabricConsumedCm: Long,
    @SerialName("period_gross_revenue_dzd") val periodGrossRevenueDzd: Long,
    @SerialName("period_concessions_dzd") val periodConcessionsDzd: Long,
    @SerialName("period_returns_dzd") val periodReturnsDzd: Long,
    @SerialName("period_net_revenue_dzd") val periodNetRevenueDzd: Long,
    @SerialName("period_cogs_and_losses_dzd") val periodCogsAndLossesDzd: Long,
    @SerialName("period_operating_expenses_dzd") val periodOperatingExpensesDzd: Long,
    @SerialName("period_true_net_profit_dzd") val periodTrueNetProfitDzd: Long,
    @SerialName("period_owner_draws_dzd") val periodOwnerDrawsDzd: Long,
    @SerialName("concessions_by_worker") val concessionsByWorker: List<WorkerConcessionSummaryDto> = emptyList(),
    @SerialName("daily_trend") val dailyTrend: List<DailyTrendPointDto> = emptyList()
)

@Serializable
data class ShopSettingsDto(
    @SerialName("shop_name") val shopName: String,
    @SerialName("tailoring_only_share_mode") val tailoringOnlyShareMode: TailoringShareMode,
    @SerialName("tailoring_only_share_fixed_dzd") val tailoringOnlyShareFixedDzd: Long,
    @SerialName("tailoring_only_share_bps") val tailoringOnlyShareBps: Int,
    @SerialName("max_worker_concession_bps") val maxWorkerConcessionBps: Int? = null,
    @SerialName("max_worker_expense_dzd") val maxWorkerExpenseDzd: Long? = null,
    @SerialName("max_worker_tailor_advance_dzd") val maxWorkerTailorAdvanceDzd: Long? = null,
    @SerialName("allow_credit_on_fabric_sale") val allowCreditOnFabricSale: Boolean,
    @SerialName("allow_credit_on_ready_made") val allowCreditOnReadyMade: Boolean
)

@Serializable
data class UpdateTailoringCutRequest(
    val mode: TailoringShareMode,
    @SerialName("fixed_dzd") val fixedDzd: Long? = null,
    @SerialName("percentage_bps") val percentageBps: Int? = null,
    @SerialName("max_worker_concession_bps") val maxWorkerConcessionBps: Int? = null,
    @SerialName("max_worker_expense_dzd") val maxWorkerExpenseDzd: Long? = null,
    @SerialName("max_worker_tailor_advance_dzd") val maxWorkerTailorAdvanceDzd: Long? = null
)

@Serializable
data class TailorBalanceDto(
    @SerialName("tailor_id") val tailorId: String,
    @SerialName("full_name") val fullName: String,
    @SerialName("total_accrued_dzd") val totalAccruedDzd: Long,
    @SerialName("total_paid_or_reversed_dzd") val totalPaidOrReversedDzd: Long,
    @SerialName("current_payable_dzd") val currentPayableDzd: Long
)

@Serializable
data class TailorPayoutAdminRequest(
    @SerialName("amount_dzd") val amountDzd: Long,
    @SerialName("tailor_id") val tailorId: String? = null,
    val notes: String? = null
)

@Serializable
data class OwnerEquityAdminRequest(
    @SerialName("amount_dzd") val amountDzd: Long,
    val reason: String
)

@Serializable
data class OpeningBalanceAdminRequest(
    @SerialName("opening_cash_dzd") val openingCashDzd: Long,
    val note: String? = null
)

@Serializable
data class CreateOpeningReadyMadeRequest(
    val title: String,
    @SerialName("unit_cost_dzd") val unitCostDzd: Long,
    val quantity: Int = 1,
    @SerialName("fabric_label") val fabricLabel: String? = null,
    @SerialName("size_label") val sizeLabel: String? = null,
    val color: String? = null,
    @SerialName("suggested_sale_price_dzd") val suggestedSalePriceDzd: Long? = null
)

@Serializable
data class AdminReadyMadeDto(
    val id: String,
    val title: String,
    @SerialName("model_style") val modelStyle: String? = null,
    @SerialName("size_label") val sizeLabel: String? = null,
    val color: String? = null,
    val status: ReadyMadeStatus,
    @SerialName("is_opening_stock") val isOpeningStock: Boolean = false,
    @SerialName("batch_id") val batchId: String? = null,
    @SerialName("fabric_name") val fabricName: String = "",
    @SerialName("fabric_length_cm") val fabricLengthCm: Int? = null,
    @SerialName("fabric_cost_dzd") val fabricCostDzd: Long = 0,
    @SerialName("fabric_cost_adjustment_dzd") val fabricCostAdjustmentDzd: Long = 0,
    @SerialName("tailoring_cost_dzd") val tailoringCostDzd: Long = 0,
    @SerialName("atelier_retained_dzd") val atelierRetainedDzd: Long = 0,
    @SerialName("unit_cost_dzd") val unitCostDzd: Long,
    @SerialName("suggested_sale_price_dzd") val suggestedSalePriceDzd: Long? = null
)

@Serializable
data class AdminReadyMadeBatchFabricDto(
    val id: String,
    @SerialName("fabric_id") val fabricId: String,
    @SerialName("fabric_name") val fabricName: String,
    @SerialName("initial_cm") val initialCm: Long,
    @SerialName("remaining_cm") val remainingCm: Long,
    @SerialName("returned_cm") val returnedCm: Long,
    @SerialName("consumed_cm") val consumedCm: Long,
    @SerialName("initial_cost_dzd") val initialCostDzd: Long,
    @SerialName("remaining_cost_dzd") val remainingCostDzd: Long,
    @SerialName("returned_cost_dzd") val returnedCostDzd: Long,
    @SerialName("purchase_price_snapshot_dzd") val purchasePriceSnapshotDzd: Long,
    @SerialName("produced_count") val producedCount: Long
)

@Serializable
data class AdminReadyMadeBatchDto(
    val id: String,
    @SerialName("batch_number") val batchNumber: Long,
    val title: String,
    val status: ReadyMadeBatchStatus,
    val notes: String? = null,
    @SerialName("opened_at") val openedAt: String,
    @SerialName("closed_at") val closedAt: String? = null,
    @SerialName("total_initial_cm") val totalInitialCm: Long,
    @SerialName("total_remaining_cm") val totalRemainingCm: Long,
    @SerialName("total_returned_cm") val totalReturnedCm: Long,
    @SerialName("total_initial_cost_dzd") val totalInitialCostDzd: Long,
    @SerialName("total_remaining_cost_dzd") val totalRemainingCostDzd: Long,
    @SerialName("total_produced_count") val totalProducedCount: Long,
    @SerialName("total_tailoring_cost_dzd") val totalTailoringCostDzd: Long,
    val fabrics: List<AdminReadyMadeBatchFabricDto> = emptyList(),
    val abayas: List<AdminReadyMadeDto> = emptyList()
)

@Serializable
data class BatchFabricInput(
    @SerialName("fabric_id") val fabricId: String,
    @SerialName("length_cm") val lengthCm: Int
)

@Serializable
data class OpenReadyMadeBatchRequest(
    val title: String,
    val fabrics: List<BatchFabricInput>,
    val notes: String? = null
)

@Serializable
data class AddBatchFabricRequest(
    val fabrics: List<BatchFabricInput>,
    val notes: String? = null
)

@Serializable
data class ReceiveBatchAbayaGroupInput(
    @SerialName("batch_fabric_id") val batchFabricId: String,
    val title: String,
    @SerialName("model_style") val modelStyle: String? = null,
    @SerialName("size_label") val sizeLabel: String? = null,
    val color: String? = null,
    val quantity: Int = 1,
    @SerialName("length_cm_per_piece") val lengthCmPerPiece: Int,
    @SerialName("tailoring_cost_dzd") val tailoringCostDzd: Long,
    @SerialName("suggested_sale_price_dzd") val suggestedSalePriceDzd: Long? = null
)

@Serializable
data class ReceiveReadyMadeBatchRequest(
    val items: List<ReceiveBatchAbayaGroupInput>,
    val notes: String? = null
)

@Serializable
data class BatchFabricReturnInput(
    @SerialName("batch_fabric_id") val batchFabricId: String,
    @SerialName("return_cm") val returnCm: Long = 0
)

@Serializable
data class CloseBatchAbayaGroupInput(
    @SerialName("batch_fabric_id") val batchFabricId: String,
    val title: String,
    @SerialName("model_style") val modelStyle: String? = null,
    @SerialName("size_label") val sizeLabel: String? = null,
    val color: String? = null,
    val quantity: Int = 1,
    @SerialName("length_cm_per_piece") val lengthCmPerPiece: Int? = null,
    @SerialName("tailoring_cost_dzd") val tailoringCostDzd: Long,
    @SerialName("suggested_sale_price_dzd") val suggestedSalePriceDzd: Long? = null
)

@Serializable
data class CloseReadyMadeBatchRequest(
    val returns: List<BatchFabricReturnInput> = emptyList(),
    @SerialName("final_items") val finalItems: List<CloseBatchAbayaGroupInput> = emptyList(),
    val notes: String? = null
)

@Serializable
data class CreateTailorAdminRequest(
    @SerialName("full_name") val fullName: String,
    val phone: String? = null,
    @SerialName("compensation_type") val compensationType: TailorCompType,
    @SerialName("monthly_salary_dzd") val monthlySalaryDzd: Long? = null
)

@Serializable
data class AdminTailorSummaryDto(
    @SerialName("tailor_id") val tailorId: String,
    @SerialName("full_name") val fullName: String,
    val phone: String? = null,
    @SerialName("compensation_type") val compensationType: TailorCompType,
    @SerialName("monthly_salary_dzd") val monthlySalaryDzd: Long? = null,
    @SerialName("is_default_pool") val isDefaultPool: Boolean = false,
    @SerialName("is_active") val isActive: Boolean = true,
    @SerialName("total_accrued_dzd") val totalAccruedDzd: Long = 0,
    @SerialName("total_paid_or_reversed_dzd") val totalPaidOrReversedDzd: Long = 0,
    @SerialName("net_balance_dzd") val netBalanceDzd: Long = 0,
    @SerialName("current_payable_dzd") val currentPayableDzd: Long = 0,
    @SerialName("current_advance_dzd") val currentAdvanceDzd: Long = 0,
    @SerialName("pieces_worked_count") val piecesWorkedCount: Long = 0,
    @SerialName("total_productivity_dzd") val totalProductivityDzd: Long = 0
)

@Serializable
data class UnallocatedTailorWorkDto(
    @SerialName("source_type") val sourceType: String,
    @SerialName("source_id") val sourceId: String,
    @SerialName("work_category") val workCategory: String = "TAILORING",
    @SerialName("item_kind") val itemKind: OrderItemKind? = null,
    val title: String,
    @SerialName("order_number") val orderNumber: Long? = null,
    @SerialName("order_type") val orderType: OrderType? = null,
    @SerialName("customer_name") val customerName: String? = null,
    @SerialName("batch_id") val batchId: String? = null,
    @SerialName("batch_number") val batchNumber: Long? = null,
    @SerialName("batch_title") val batchTitle: String? = null,
    @SerialName("model_style") val modelStyle: String? = null,
    @SerialName("size_label") val sizeLabel: String? = null,
    @SerialName("status_label") val statusLabel: String,
    @SerialName("pool_amount_dzd") val poolAmountDzd: Long,
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class AllocateWorkLineInput(
    @SerialName("tailor_id") val tailorId: String,
    @SerialName("payable_amount_dzd") val payableAmountDzd: Long = 0,
    @SerialName("productivity_value_dzd") val productivityValueDzd: Long? = null,
    @SerialName("role_note") val roleNote: String? = null
)

@Serializable
data class AllocateTailorWorkRequest(
    @SerialName("source_type") val sourceType: String,
    @SerialName("source_id") val sourceId: String,
    val lines: List<AllocateWorkLineInput>,
    val notes: String? = null
)

@Serializable
data class BulkAllocateTargetInput(
    @SerialName("source_type") val sourceType: String,
    @SerialName("source_id") val sourceId: String
)

@Serializable
data class BulkAllocateTailorWorkRequest(
    val items: List<BulkAllocateTargetInput>,
    val lines: List<AllocateWorkLineInput>,
    val notes: String? = null
)

@Serializable
data class BulkTailorWorkAllocationDto(
    @SerialName("allocated_count") val allocatedCount: Int,
    @SerialName("total_pool_dzd") val totalPoolDzd: Long,
    @SerialName("total_piece_rate_dzd") val totalPieceRateDzd: Long,
    @SerialName("total_atelier_retained_dzd") val totalAtelierRetainedDzd: Long
)

@Serializable
data class TailorWorkAllocationDto(
    val id: String,
    @SerialName("source_type") val sourceType: String,
    @SerialName("source_id") val sourceId: String,
    @SerialName("pool_amount_dzd") val poolAmountDzd: Long,
    @SerialName("piece_rate_total_dzd") val pieceRateTotalDzd: Long,
    @SerialName("atelier_retained_dzd") val atelierRetainedDzd: Long
)

@Serializable
data class AccrueMonthlySalaryRequest(
    @SerialName("salary_month") val salaryMonth: String,
    @SerialName("gross_salary_dzd") val grossSalaryDzd: Long? = null,
    val notes: String? = null
)

@Serializable
data class TailorMonthlySalaryDto(
    val id: String,
    @SerialName("tailor_id") val tailorId: String,
    @SerialName("salary_month") val salaryMonth: String,
    @SerialName("gross_salary_dzd") val grossSalaryDzd: Long,
    @SerialName("advances_offset_dzd") val advancesOffsetDzd: Long,
    @SerialName("net_payable_added_dzd") val netPayableAddedDzd: Long,
    @SerialName("new_net_balance_dzd") val newNetBalanceDzd: Long,
    val notes: String? = null,
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class TailorWorkLineHistoryDto(
    @SerialName("allocation_id") val allocationId: String,
    @SerialName("source_type") val sourceType: String,
    @SerialName("source_id") val sourceId: String,
    @SerialName("work_category") val workCategory: String = "TAILORING",
    val title: String,
    @SerialName("pool_amount_dzd") val poolAmountDzd: Long,
    @SerialName("payable_amount_dzd") val payableAmountDzd: Long,
    @SerialName("productivity_value_dzd") val productivityValueDzd: Long,
    @SerialName("atelier_retained_dzd") val atelierRetainedDzd: Long,
    @SerialName("role_note") val roleNote: String? = null,
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class TailorPayoutHistoryDto(
    val id: String,
    @SerialName("payout_kind") val payoutKind: String,
    @SerialName("amount_dzd") val amountDzd: Long,
    val notes: String? = null,
    @SerialName("paid_by_name") val paidByName: String,
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class TailorStatementDto(
    val tailor: AdminTailorSummaryDto,
    @SerialName("work_lines") val workLines: List<TailorWorkLineHistoryDto> = emptyList(),
    @SerialName("payouts_and_advances") val payoutsAndAdvances: List<TailorPayoutHistoryDto> = emptyList(),
    @SerialName("monthly_salaries") val monthlySalaries: List<TailorMonthlySalaryDto> = emptyList()
)

@Serializable
data class AtelierSummaryDto(
    @SerialName("unallocated_pool_dzd") val unallocatedPoolDzd: Long,
    @SerialName("unallocated_items_count") val unallocatedItemsCount: Long,
    @SerialName("total_allocated_pool_dzd") val totalAllocatedPoolDzd: Long,
    @SerialName("total_piece_rate_allocated_dzd") val totalPieceRateAllocatedDzd: Long,
    @SerialName("total_atelier_retained_dzd") val totalAtelierRetainedDzd: Long,
    @SerialName("total_monthly_salaries_dzd") val totalMonthlySalariesDzd: Long,
    @SerialName("atelier_net_profit_dzd") val atelierNetProfitDzd: Long,
    @SerialName("named_tailors_payable_dzd") val namedTailorsPayableDzd: Long,
    @SerialName("total_tailor_advances_dzd") val totalTailorAdvancesDzd: Long,
    @SerialName("tailoring_allocated_pool_dzd") val tailoringAllocatedPoolDzd: Long = 0,
    @SerialName("tailoring_atelier_retained_dzd") val tailoringAtelierRetainedDzd: Long = 0,
    @SerialName("tailoring_allocated_count") val tailoringAllocatedCount: Long = 0,
    @SerialName("bricole_allocated_pool_dzd") val bricoleAllocatedPoolDzd: Long = 0,
    @SerialName("bricole_atelier_retained_dzd") val bricoleAtelierRetainedDzd: Long = 0,
    @SerialName("bricole_allocated_count") val bricoleAllocatedCount: Long = 0,
    @SerialName("ready_made_allocated_pool_dzd") val readyMadeAllocatedPoolDzd: Long = 0,
    @SerialName("ready_made_atelier_retained_dzd") val readyMadeAtelierRetainedDzd: Long = 0,
    @SerialName("ready_made_allocated_count") val readyMadeAllocatedCount: Long = 0,
    @SerialName("open_ready_made_batches_count") val openReadyMadeBatchesCount: Long = 0,
    @SerialName("wip_ready_made_fabric_dzd") val wipReadyMadeFabricDzd: Long = 0
)

@Serializable
data class CashboxReconciliationAdminRequest(
    @SerialName("counted_cash_dzd") val countedCashDzd: Long,
    val notes: String? = null
)

@Serializable
data class CashboxReconciliationDto(
    val id: String,
    @SerialName("expected_book_dzd") val expectedBookDzd: Long,
    @SerialName("actual_counted_dzd") val actualCountedDzd: Long,
    @SerialName("variance_dzd") val varianceDzd: Long,
    val status: ReconciliationStatus
)

@Serializable
data class AdminUserDto(
    val id: String,
    val username: String,
    @SerialName("full_name") val fullName: String,
    val role: UserRole,
    @SerialName("is_active") val isActive: Boolean
)

@Serializable
data class CreateUserAdminRequest(
    val username: String,
    @SerialName("full_name") val fullName: String,
    val password: String,
    val role: UserRole
)

@Serializable
data class UpdateUserStatusAdminRequest(
    @SerialName("is_active") val isActive: Boolean,
    val reason: String? = null
)

@Serializable
data class AuditLogDto(
    val id: String,
    @SerialName("actor_name") val actorName: String? = null,
    val action: String,
    @SerialName("entity_type") val entityType: String,
    val reason: String? = null,
    @SerialName("created_at") val createdAt: String
)

@Serializable
data class WriteOffRequest(val reason: String)
