package dz.mystore.core.data.local

import android.content.Context
import androidx.room.Dao
import androidx.room.Database
import androidx.room.Entity
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.Room
import androidx.room.RoomDatabase
import kotlinx.coroutines.flow.Flow

/**
 * Worker-safe Read-Only Fabric Cache.
 * SHARED-PHONE PROTECTION (ATK-09): Admin financial metrics, purchase prices, costs,
 * shop shares, and profits are STRICTLY FORBIDDEN from Room SQLite (In-Memory Only!).
 */
@Entity(tableName = "cached_worker_fabrics")
data class CachedWorkerFabricEntity(
    @PrimaryKey val id: String,
    val sku: String?,
    val name: String,
    val color: String?,
    val salePricePerMeterDzd: Long,
    val availableCm: Long,
    val isLowStock: Boolean,
    val isActive: Boolean,
    val updatedAtEpochMs: Long
)

/**
 * Local durable store for in-flight Idempotency-Key retries against weak 4G networks.
 * Scoped strictly by `userId` and `role` so Admin submissions are purged on logout/switch.
 */
@Entity(tableName = "pending_submissions")
data class PendingSubmissionEntity(
    @PrimaryKey val idempotencyKey: String,
    val userId: String,
    val role: String, // "WORKER" or "ADMIN"
    val method: String,
    val endpoint: String,
    val canonicalPayloadJson: String,
    val status: String, // "IN_FLIGHT" | "RETRYABLE_NETWORK_ERROR" | "SUCCEEDED" | "FAILED_TERMINAL"
    val lastError: String? = null,
    val createdAtEpochMs: Long = System.currentTimeMillis()
)

@Dao
interface WorkerFabricCacheDao {
    @Query("SELECT * FROM cached_worker_fabrics WHERE isActive = 1 ORDER BY name ASC")
    fun observeActiveFabrics(): Flow<List<CachedWorkerFabricEntity>>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(items: List<CachedWorkerFabricEntity>)

    @Query("DELETE FROM cached_worker_fabrics")
    suspend fun clearAll()
}

@Dao
interface PendingSubmissionDao {
    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(entity: PendingSubmissionEntity)

    @Query("SELECT * FROM pending_submissions WHERE userId = :currentUserId AND status IN ('IN_FLIGHT', 'RETRYABLE_NETWORK_ERROR') ORDER BY createdAtEpochMs DESC")
    fun observePendingForUser(currentUserId: String): Flow<List<PendingSubmissionEntity>>

    @Query("SELECT * FROM pending_submissions WHERE idempotencyKey = :key AND userId = :currentUserId LIMIT 1")
    suspend fun findByKey(key: String, currentUserId: String): PendingSubmissionEntity?

    @Query("UPDATE pending_submissions SET status = :status, lastError = :error WHERE idempotencyKey = :key AND userId = :currentUserId")
    suspend fun updateStatus(key: String, currentUserId: String, status: String, error: String?)

    @Query("DELETE FROM pending_submissions WHERE idempotencyKey = :key AND userId = :currentUserId")
    suspend fun deleteByKey(key: String, currentUserId: String)

    /** Shared-phone guard: purges ALL Admin submissions immediately on logout or role switch. */
    @Query("DELETE FROM pending_submissions WHERE role = 'ADMIN'")
    suspend fun purgeAllAdminSubmissions()

    @Query("DELETE FROM pending_submissions")
    suspend fun clearAll()
}

@Database(
    entities = [CachedWorkerFabricEntity::class, PendingSubmissionEntity::class],
    version = 1,
    exportSchema = false
)
abstract class MyStoreDatabase : RoomDatabase() {
    abstract fun workerFabricCacheDao(): WorkerFabricCacheDao
    abstract fun pendingSubmissionDao(): PendingSubmissionDao

    /** Comprehensive wipe invoked on Logout, Role Switch, or 401 ACCOUNT_DISABLED/SESSION_REVOKED. */
    suspend fun wipeAllForSharedPhoneSafety() {
        workerFabricCacheDao().clearAll()
        pendingSubmissionDao().purgeAllAdminSubmissions()
        pendingSubmissionDao().clearAll()
    }

    companion object {
        fun build(context: Context): MyStoreDatabase = Room.databaseBuilder(
            context.applicationContext,
            MyStoreDatabase::class.java,
            "mystore_local_v1.db"
        ).fallbackToDestructiveMigration().build()
    }
}
