package dz.mystore.core.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class UserRole {
    @SerialName("ADMIN") ADMIN,
    @SerialName("WORKER") WORKER
}

@Serializable
enum class OrderType(val labelAr: String) {
    @SerialName("CUSTOM_ORDER") CUSTOM_ORDER("تفصيل (قماش المحل)"),
    @SerialName("BRICOLE") BRICOLE("بريكول / تعديل"),
    @SerialName("TAILORING_ONLY") TAILORING_ONLY("خياطة فقط"),
    @SerialName("MIXED") MIXED("طلب شامل")
}

@Serializable
enum class OrderItemKind(val labelAr: String) {
    @SerialName("CUSTOM_SHOP_FABRIC") CUSTOM_SHOP_FABRIC("قماش المحل"),
    @SerialName("CUSTOMER_OWN_FABRIC") CUSTOMER_OWN_FABRIC("قماش الزبون"),
    @SerialName("BRICOLE") BRICOLE("بريكول / تعديل")
}

@Serializable
enum class OrderStatus(val labelAr: String) {
    @SerialName("IN_PROGRESS") IN_PROGRESS("قيد التفصيل"),
    @SerialName("READY_FOR_PICKUP") READY_FOR_PICKUP("جاهز للتسليم"),
    @SerialName("PARTIALLY_DELIVERED") PARTIALLY_DELIVERED("مُسلّم جزئياً"),
    @SerialName("DELIVERED") DELIVERED("تم التسليم"),
    @SerialName("CANCELLED") CANCELLED("ملغى")
}

@Serializable
enum class OrderItemStatus(val labelAr: String) {
    @SerialName("IN_PROGRESS") IN_PROGRESS("قيد التنفيذ"),
    @SerialName("READY") READY("جاهز"),
    @SerialName("IN_ALTERATION") IN_ALTERATION("قيد التعديل"),
    @SerialName("DELIVERED") DELIVERED("مُسلّم"),
    @SerialName("CANCELLED") CANCELLED("ملغى")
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
enum class ReadyMadeStatus(val labelAr: String) {
    @SerialName("IN_STOCK") IN_STOCK("متوفر"),
    @SerialName("SOLD") SOLD("مُباع"),
    @SerialName("DAMAGED") DAMAGED("تالف")
}

@Serializable
enum class DebtStatus(val labelAr: String) {
    @SerialName("OPEN") OPEN("مفتوح"),
    @SerialName("PARTIALLY_PAID") PARTIALLY_PAID("مدفوع جزئياً"),
    @SerialName("PAID") PAID("مسدّد"),
    @SerialName("WRITTEN_OFF") WRITTEN_OFF("مشطوب"),
    @SerialName("CANCELLED") CANCELLED("ملغى")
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

@Serializable
enum class ReadyMadeBatchStatus(val labelAr: String) {
    @SerialName("OPEN") OPEN("مفتوحة بالورشة"),
    @SerialName("CLOSED") CLOSED("مغلقة")
}

@Serializable
enum class AtelierWorkCategory(val labelAr: String) {
    @SerialName("TAILORING") TAILORING("تفصيل وخياطة"),
    @SerialName("BRICOLE") BRICOLE("بريكول وتعديلات"),
    @SerialName("READY_MADE") READY_MADE("عبايات جاهزة")
}

@Serializable
enum class AdminThemeStyle(
    val storageKey: String,
    val labelAr: String,
    val subtitleAr: String
) {
    @SerialName("PEARL_WHITE") PEARL_WHITE("PEARL_WHITE", "الأبيض اللؤلؤي", "مريح ونقي للنهار"),
    @SerialName("ROYAL_OBSIDIAN") ROYAL_OBSIDIAN("ROYAL_OBSIDIAN", "الكحلي الملكي", "فاخر بلمسة ذهبية"),
    @SerialName("ATELIER_EMERALD") ATELIER_EMERALD("ATELIER_EMERALD", "الزمردي الفاخر", "هوية أتيليه الفاخر");

    companion object {
        fun fromStorageKey(raw: String?): AdminThemeStyle =
            entries.firstOrNull { it.storageKey == raw } ?: PEARL_WHITE
    }
}
