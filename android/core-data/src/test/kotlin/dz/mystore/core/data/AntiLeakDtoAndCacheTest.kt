package dz.mystore.core.data

import dz.mystore.core.data.local.CachedWorkerFabricEntity
import dz.mystore.core.data.remote.WorkerFabricDto
import dz.mystore.core.data.remote.WorkerOrderDto
import dz.mystore.core.data.remote.WorkerReadyMadeDto
import org.junit.Assert.assertFalse
import org.junit.Test

/**
 * Compile-time & reflection Anti-Leak Guard for Android:
 * Guarantees Worker DTOs and Room cached entities NEVER contain secret Admin fields
 * (purchase price, shop share, tailor share, inventory value, unit cost, net profit).
 */
class AntiLeakDtoAndCacheTest {
    private val forbidden = listOf(
        "purchase", "shopshare", "tailorshare", "inventoryvalue",
        "unitcost", "realizedprofit", "netprofit", "fabriccost", "cashbox"
    )

    private fun assertClassHasNoSecretFields(clazz: Class<*>) {
        clazz.declaredFields.forEach { field ->
            val lower = field.name.lowercase()
            forbidden.forEach { bad ->
                assertFalse(
                    "ANTI-LEAK VIOLATION: ${clazz.simpleName}.${field.name} exposes '$bad'!",
                    lower.contains(bad)
                )
            }
        }
    }

    @Test
    fun workerDtosAndRoomCacheContainZeroAdminSecrets() {
        assertClassHasNoSecretFields(WorkerFabricDto::class.java)
        assertClassHasNoSecretFields(WorkerOrderDto::class.java)
        assertClassHasNoSecretFields(WorkerReadyMadeDto::class.java)
        assertClassHasNoSecretFields(CachedWorkerFabricEntity::class.java)
    }
}
