package dz.mystore.core.model

import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import java.math.BigInteger

/** Non-negative Algerian Dinar amount (>= 0 DZD). Zero floats anywhere. */
@JvmInline
@Serializable(with = DzdSerializer::class)
value class Dzd(val amount: Long) : Comparable<Dzd> {
    init {
        require(amount >= 0L) { "المبلغ بالدينار لا يمكن أن يكون سالباً: $amount" }
    }

    operator fun plus(other: Dzd): Dzd = Dzd(Math.addExact(amount, other.amount))
    operator fun minus(other: Dzd): Dzd = Dzd(Math.subtractExact(amount, other.amount))
    override fun compareTo(other: Dzd): Int = amount.compareTo(other.amount)

    companion object {
        val ZERO = Dzd(0L)
    }
}

/** Signed Algerian Dinar amount (may be negative for net profit or reconciliation variance). */
@JvmInline
@Serializable
value class SignedDzd(val amount: Long)

/** Single line-item fabric length in centimeters (> 0). Example: 325 = 3.25 m. */
@JvmInline
@Serializable
value class Centimeters(val value: Int) {
    init {
        require(value > 0) { "طول القماش يجب أن يكون أكبر من الصفر: $value" }
    }

    fun toDisplayMeters(): String = formatCmAsMeters(value.toLong())
}

/** Cumulative fabric stock balance in centimeters (>= 0), matching PostgreSQL BIGINT / Rust i64. */
@JvmInline
@Serializable
value class StockCentimeters(val value: Long) {
    init {
        require(value >= 0L) { "رصيد القماش لا يمكن أن يكون سالباً: $value" }
    }

    fun toDisplayMeters(): String = formatCmAsMeters(value)
}

/** Percentage in Basis Points (0..10_000, where 2000 = 20.00%). */
@JvmInline
@Serializable
value class BasisPoints(val value: Int) {
    init {
        require(value in 0..10_000) { "النسبة يجب أن تكون بين 0 و 10000: $value" }
    }
}

object DzdSerializer : KSerializer<Dzd> {
    override val descriptor = PrimitiveSerialDescriptor("Dzd", PrimitiveKind.LONG)
    override fun serialize(encoder: Encoder, value: Dzd) = encoder.encodeLong(value.amount)
    override fun deserialize(decoder: Decoder): Dzd = Dzd(decoder.decodeLong())
}

/** Deterministic integer math matching PostgreSQL (`01`) and Rust (`02`) verbatim. */
object DzdMath {
    /** Formula: floor((length_cm * price_per_meter_dzd + 50) / 100) using exact BigInteger arithmetic. */
    fun calcFabricAmount(lengthCm: Centimeters, pricePerMeter: Dzd): Dzd {
        val num = BigInteger.valueOf(lengthCm.value.toLong())
            .multiply(BigInteger.valueOf(pricePerMeter.amount))
            .add(BigInteger.valueOf(50L))
        return Dzd(num.divide(BigInteger.valueOf(100L)).longValueExact())
    }

    /**
     * Parses a user-entered meters string (e.g., "3.25", "2,5", "4") directly into exact [Centimeters]
     * using ONLY string/integer math — zero Float/Double conversions!
     */
    fun parseMetersToCm(rawInput: String): Centimeters? {
        val normalized = rawInput.trim().replace(',', '.')
        if (normalized.isEmpty()) return null
        val parts = normalized.split('.')
        if (parts.size > 2) return null

        val wholePart = parts[0]
        if (wholePart.isNotEmpty() && !wholePart.all { it.isDigit() }) return null
        val meters = if (wholePart.isEmpty()) 0L else wholePart.toLongOrNull() ?: return null

        val fracCm = if (parts.size == 2) {
            val frac = parts[1]
            if (frac.length > 2 || !frac.all { it.isDigit() }) return null
            when (frac.length) {
                0 -> 0L
                1 -> (frac.toLongOrNull() ?: return null) * 10L
                2 -> frac.toLongOrNull() ?: return null
                else -> return null
            }
        } else {
            0L
        }

        val totalCm = meters * 100L + fracCm
        if (totalCm <= 0L || totalCm > Int.MAX_VALUE.toLong()) return null
        return Centimeters(totalCm.toInt())
    }

    /**
     * Parses a user-entered meters string that may be zero (e.g., "0", "2.5", "12,75")
     * directly into exact [StockCentimeters] using ONLY string/integer math — zero floats!
     */
    fun parseNonNegativeMetersToCm(rawInput: String): StockCentimeters? {
        val normalized = rawInput.trim().replace(',', '.')
        if (normalized.isEmpty()) return null
        val parts = normalized.split('.')
        if (parts.size > 2) return null

        val wholePart = parts[0]
        if (wholePart.isNotEmpty() && !wholePart.all { it.isDigit() }) return null
        val meters = if (wholePart.isEmpty()) 0L else wholePart.toLongOrNull() ?: return null

        val fracCm = if (parts.size == 2) {
            val frac = parts[1]
            if (frac.length > 2 || !frac.all { it.isDigit() }) return null
            when (frac.length) {
                0 -> 0L
                1 -> (frac.toLongOrNull() ?: return null) * 10L
                2 -> frac.toLongOrNull() ?: return null
                else -> return null
            }
        } else {
            0L
        }

        val totalCm = try {
            Math.addExact(Math.multiplyExact(meters, 100L), fracCm)
        } catch (_: ArithmeticException) {
            return null
        }
        if (totalCm < 0L) return null
        return StockCentimeters(totalCm)
    }
}

fun formatCmAsMeters(cm: Long): String {
    val meters = cm / 100L
    val rem = cm % 100L
    return if (rem == 0L) {
        "$meters م"
    } else {
        val frac = rem.toString().padStart(2, '0').trimEnd('0')
        "$meters.$frac م"
    }
}

/**
 * Algerian Dinar & Centime formatter with LTR numeric isolation (RTL-safe)
 * and exact centime hint preserving remainder dinars (`dzd % 10L`).
 */
object AlgerianMoneyFormatter {
    private const val LRI = "\u2066"
    private const val PDI = "\u2069"

    fun formatDzd(amount: Long): String {
        val neg = amount < 0L
        val absStr = kotlin.math.abs(amount).toString()
        val grouped = absStr.reversed().chunked(3).joinToString(" ").reversed()
        val sign = if (neg) "-" else ""
        return "${LRI}${sign}${grouped}${PDI} دج"
    }

    /**
     * Converts DZD to familiar Algerian spoken centimes while NEVER dropping remainder dinars.
     * Examples:
     * - 10_000 DZD -> "1 مليون سنتيم"
     * - 10_005 DZD -> "1 مليون و 500 سنتيم"
     * - 4_500 DZD  -> "450 ألف سنتيم"
     * - 500 DZD    -> "50 ألف سنتيم"
     * - 55 DZD     -> "5 500 سنتيم"
     */
    fun formatCentimeHint(dzd: Long): String {
        if (dzd <= 0L) return "0 سنتيم"
        val millions = dzd / 10_000L
        val remAfterMillions = dzd % 10_000L
        val thousands = remAfterMillions / 10L // 10 DZD = 1,000 centimes
        val remDinars = remAfterMillions % 10L // 1 DZD = 100 centimes
        val remCentimes = remDinars * 100L

        val parts = mutableListOf<String>()
        if (millions > 0L) parts.add("$millions مليون")
        if (thousands > 0L) parts.add("$thousands ألف")
        if (remCentimes > 0L) parts.add("$remCentimes")

        return parts.joinToString(" و ") + " سنتيم"
    }

    /** Warns workers if an entered price looks suspiciously high (common extra-zero centime typo). */
    fun isLikelyCentimeTypo(dzd: Long, thresholdDzd: Long = 200_000L): Boolean = dzd >= thresholdDzd
}
