package dz.mystore.core.model

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import java.security.SecureRandom
import java.util.UUID

/** RFC 9562 UUIDv7 generator for deterministic, time-ordered Idempotency-Key values. */
object UuidV7Generator {
    private val random = SecureRandom()

    fun generate(): String {
        val tsMillis = System.currentTimeMillis()
        val randBytes = ByteArray(10)
        random.nextBytes(randBytes)

        var msb = (tsMillis and 0xFFFFFFFFFFFFL) shl 16
        msb = msb or 0x7000L // Version 7
        msb = msb or (((randBytes[0].toLong() and 0x0FL) shl 8) or (randBytes[1].toLong() and 0xFFL))

        var lsb = (randBytes[2].toLong() and 0x3FL) shl 56
        lsb = lsb or (0x80L shl 56) // Variant RFC 4122 (10xx)
        for (i in 3 until 10) {
            lsb = lsb or ((randBytes[i].toLong() and 0xFFL) shl ((9 - i) * 8))
        }
        return UUID(msb, lsb).toString()
    }
}

/**
 * Recursively sorts all JSON object keys alphabetically to match Rust's `canonicalize_json`
 * byte-for-byte, guaranteeing identical `Idempotency-Key` SHA-256 request hashes on retry.
 */
object CanonicalJsonSerializer {
    private val compactJson = Json {
        encodeDefaults = true
        explicitNulls = true
    }

    fun canonicalize(element: JsonElement): JsonElement = when (element) {
        is JsonObject -> JsonObject(
            element.entries
                .sortedBy { it.key }
                .associate { (k, v) -> k to canonicalize(v) }
        )
        is JsonArray -> JsonArray(element.map { canonicalize(it) })
        else -> element
    }

    fun canonicalString(rawJson: String): String {
        val parsed = compactJson.parseToJsonElement(rawJson)
        return compactJson.encodeToString(JsonElement.serializer(), canonicalize(parsed))
    }
}
