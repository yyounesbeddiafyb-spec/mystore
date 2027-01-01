package dz.mystore.core.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class UserRole {
    @SerialName("ADMIN") ADMIN,
    @SerialName("WORKER") WORKER
}

@Serializable
enum class OrderType {
    @SerialName("CUSTOM_ORDER") CUSTOM_ORDER,
    @SerialName("BRICOLE") BRICOLE,
    @SerialName("TAILORING_ONLY") TAILORING_ONLY
}

@Serializable
enum class OrderStatus {
    @SerialName("IN_PROGRESS") IN_PROGRESS,
    @SerialName("READY_FOR_PICKUP") READY_FOR_PICKUP,
    @SerialName("DELIVERED") DELIVERED,
    @SerialName("CANCELLED") CANCELLED
}

@Serializable
enum class TailoringShareMode {
    @SerialName("FIXED_DZD") FIXED_DZD,
    @SerialName("PERCENTAGE_BPS") PERCENTAGE_BPS
}

@Serializable
enum class DepositCancelAction {
    @SerialName("FULL_REFUND") FULL_REFUND,
    @SerialName("PARTIAL_REFUND") PARTIAL_REFUND,
    @SerialName("FORFEIT_ALL") FORFEIT_ALL
}

@Serializable
enum class CancellationFabricAction {
    @SerialName("NONE") NONE,
    @SerialName("RETURN_TO_STOCK") RETURN_TO_STOCK,
    @SerialName("SPOILED_CUT_LOSS") SPOILED_CUT_LOSS,
    @SerialName("CONVERTED_TO_READY_MADE") CONVERTED_TO_READY_MADE
}

@Serializable
enum class ReadyMadeStatus {
    @SerialName("IN_STOCK") IN_STOCK,
    @SerialName("SOLD") SOLD,
    @SerialName("DAMAGED") DAMAGED
}

@Serializable
enum class DebtStatus {
    @SerialName("OPEN") OPEN,
    @SerialName("PARTIALLY_PAID") PARTIALLY_PAID,
    @SerialName("PAID") PAID,
    @SerialName("WRITTEN_OFF") WRITTEN_OFF,
    @SerialName("CANCELLED") CANCELLED
}

@Serializable
enum class ExpenseCategory(val labelAr: String) {
    @SerialName("SUPPLIES_THREAD_BUTTONS") SUPPLIES_THREAD_BUTTONS("خيط وأزرار ولوازم"),
    @SerialName("RENT") RENT("كراء المحل"),
    @SerialName("UTILITIES_ELECTRICITY_WATER") UTILITIES_ELECTRICITY_WATER("كهرباء وماء وإنترنت"),
    @SerialName("SALARIES_STAFF") SALARIES_STAFF("رواتب العمال"),
    @SerialName("MAINTENANCE") MAINTENANCE("صيانة آلات"),
    @SerialName("TRANSPORT") TRANSPORT("نقل وتوصيل"),
    @SerialName("MARKETING") MARKETING("إشهار وتسويق"),
    @SerialName("OTHER") OTHER("مصاريف أخرى")
}

@Serializable
enum class ReconciliationStatus {
    @SerialName("BALANCED") BALANCED,
    @SerialName("SHORTAGE") SHORTAGE,
    @SerialName("OVERAGE") OVERAGE
}

@Serializable
enum class TailorCompType(val labelAr: String) {
    @SerialName("UNIFIED_POOL") UNIFIED_POOL("المجمع الافتراضي"),
    @SerialName("PIECE_RATE") PIECE_RATE("بالقطعة"),
    @SerialName("MONTHLY_SALARY") MONTHLY_SALARY("شهري")
}
