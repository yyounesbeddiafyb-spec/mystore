package dz.mystore.core.model

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreModelTests {

    @Test
    fun fabricAmountMatchesSqlAndRustExactParity() {
        assertEquals(5_200L, DzdMath.calcFabricAmount(Centimeters(325), Dzd(1_600)).amount)
        assertEquals(1_502L, DzdMath.calcFabricAmount(Centimeters(150), Dzd(1_001)).amount)
        assertEquals(1_491L, DzdMath.calcFabricAmount(Centimeters(149), Dzd(1_001)).amount)
        assertEquals(1L, DzdMath.calcFabricAmount(Centimeters(1), Dzd(50)).amount)
        assertEquals(0L, DzdMath.calcFabricAmount(Centimeters(1), Dzd(49)).amount)
    }

    @Test
    fun meterStringParserAvoidsFloatsCompletely() {
        assertEquals(Centimeters(325), DzdMath.parseMetersToCm("3.25"))
        assertEquals(Centimeters(250), DzdMath.parseMetersToCm("2,5"))
        assertEquals(Centimeters(400), DzdMath.parseMetersToCm("4"))
        assertEquals(Centimeters(50), DzdMath.parseMetersToCm("0.50"))
        assertNull(DzdMath.parseMetersToCm("0"))
        assertNull(DzdMath.parseMetersToCm("-2.5"))
        assertNull(DzdMath.parseMetersToCm("2.125"))
        assertNull(DzdMath.parseMetersToCm("abc"))
    }

    @Test
    fun centimeHintPreservesRemainderDinars() {
        assertEquals("1 مليون سنتيم", AlgerianMoneyFormatter.formatCentimeHint(10_000L))
        assertEquals("1 مليون و 500 سنتيم", AlgerianMoneyFormatter.formatCentimeHint(10_005L))
        assertEquals("450 ألف سنتيم", AlgerianMoneyFormatter.formatCentimeHint(4_500L))
        assertEquals("5 ألف و 500 سنتيم", AlgerianMoneyFormatter.formatCentimeHint(55L))
        assertTrue(AlgerianMoneyFormatter.isLikelyCentimeTypo(450_000L))
        assertFalse(AlgerianMoneyFormatter.isLikelyCentimeTypo(4_500L))
    }

    @Test
    fun canonicalJsonMatchesRustKeySorting() {
        val a = """{"z":1,"a":{"d":4,"b":[2,1]}}"""
        val b = """{"a":{"b":[2,1],"d":4},"z":1}"""
        assertEquals(
            CanonicalJsonSerializer.canonicalString(a),
            CanonicalJsonSerializer.canonicalString(b)
        )
        assertEquals(
            """{"a":{"b":[2,1],"d":4},"z":1}""",
            CanonicalJsonSerializer.canonicalString(a)
        )
    }

    @Test
    fun uuidV7GeneratesValidVersion7Uuids() {
        val id = UuidV7Generator.generate()
        assertEquals(36, id.length)
        assertEquals('7', id[14])
    }
}
