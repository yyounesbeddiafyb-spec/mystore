package dz.mystore.core.data.remote

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import dz.mystore.core.data.local.MyStoreDatabase
import dz.mystore.core.data.local.PendingSubmissionEntity
import dz.mystore.core.data.security.SecureSessionStore
import dz.mystore.core.data.security.UserSession
import dz.mystore.core.model.CanonicalJsonSerializer
import dz.mystore.core.model.UuidV7Generator
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import retrofit2.Response
import retrofit2.Retrofit
import retrofit2.converter.kotlinx.serialization.asConverterFactory
import java.io.IOException
import java.util.concurrent.TimeUnit

sealed interface ApiResult<out T> {
    data class Success<T>(val data: T) : ApiResult<T>
    data class NetworkRetryable(val idempotencyKey: String, val message: String) : ApiResult<Nothing>
    data class Error(val code: String, val message: String) : ApiResult<Nothing>
}

class NetworkConnectivityObserver(private val context: Context) {
    val isOnlineFlow: Flow<Boolean> = callbackFlow {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        fun checkOnline(): Boolean {
            val net = cm.activeNetwork ?: return false
            val caps = cm.getNetworkCapabilities(net) ?: return false
            return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        }
        trySend(checkOnline())
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) { trySend(true) }
            override fun onLost(network: Network) { trySend(checkOnline()) }
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
                trySend(caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET))
            }
        }
        val req = NetworkRequest.Builder()
            .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .build()
        cm.registerNetworkCallback(req, callback)
        awaitClose { cm.unregisterNetworkCallback(callback) }
    }.distinctUntilChanged()
}

/**
 * Central API Client & 4-Layer Idempotent Safe Retry Executor:
 * - Persists `PendingSubmissionEntity(UUIDv7, canonicalPayloadJson)` in Room BEFORE sending.
 * - Reuses the exact same `Idempotency-Key` on weak-network retry (`SocketTimeoutException` / `IOException`)
 *   making double-charges or double-fabric deductions mathematically impossible!
 * - Detects `401 ACCOUNT_DISABLED / SESSION_REVOKED`, immediately wipes Tink session + Room cache
 *   (Shared-Phone Protection), and emits [sessionInvalidated].
 */
class MyStoreClient(
    val sessionStore: SecureSessionStore,
    val database: MyStoreDatabase
) {
    val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = true
    }

    private val _sessionInvalidated = MutableSharedFlow<String>(extraBufferCapacity = 4)
    val sessionInvalidated: SharedFlow<String> = _sessionInvalidated.asSharedFlow()

    @Volatile
    private var cachedBaseUrl: String? = null

    @Volatile
    private var cachedApi: MyStoreApi? = null

    fun apiFor(baseUrl: String): MyStoreApi {
        val normalized = if (baseUrl.endsWith("/")) baseUrl else "$baseUrl/"
        cachedApi?.let { existing ->
            if (cachedBaseUrl == normalized) return existing
        }
        val client = OkHttpClient.Builder()
            .connectTimeout(12, TimeUnit.SECONDS)
            .readTimeout(25, TimeUnit.SECONDS)
            .writeTimeout(25, TimeUnit.SECONDS)
            .addInterceptor { chain ->
                val session = runBlocking { sessionStore.getSession() }
                val reqBuilder = chain.request().newBuilder()
                if (session != null && chain.request().header("Authorization") == null) {
                    reqBuilder.header("Authorization", "Bearer ${session.accessToken}")
                }
                chain.proceed(reqBuilder.build())
            }
            .build()

        val retrofit = Retrofit.Builder()
            .baseUrl(normalized)
            .client(client)
            .addConverterFactory(json.asConverterFactory("application/json".toMediaType()))
            .build()

        val api = retrofit.create(MyStoreApi::class.java)
        cachedBaseUrl = normalized
        cachedApi = api
        return api
    }

    suspend fun currentApi(): MyStoreApi {
        val session = sessionStore.getSession()
        val url = session?.baseUrl ?: sessionStore.getSavedBaseUrl()
        return apiFor(url)
    }

    /** Full shared-phone wipe + logout. */
    suspend fun logoutAndWipe() {
        val session = sessionStore.getSession()
        if (session != null) {
            runCatching { apiFor(session.baseUrl).logout(LogoutRequestDto(session.refreshToken)) }
        }
        sessionStore.clearSession()
        database.wipeAllForSharedPhoneSafety()
    }

    suspend fun <T> executeRead(call: suspend (MyStoreApi) -> Response<T>): ApiResult<T> {
        return try {
            val resp = call(currentApi())
            handleResponse(resp, idempotencyKey = null, userId = null)
        } catch (_: IOException) {
            ApiResult.Error("NETWORK_ERROR", "لا يوجد اتصال بالإنترنت أو الشبكة ضعيفة حالياً")
        }
    }

    suspend inline fun <reified Req, Resp> executeIdempotentMutation(
        method: String,
        endpoint: String,
        payload: Req,
        existingIdempotencyKey: String? = null,
        crossinline call: suspend (MyStoreApi, String) -> Response<Resp>
    ): ApiResult<Resp> {
        val session = sessionStore.getSession()
            ?: return ApiResult.Error("SESSION_REVOKED", "يرجى تسجيل الدخول أولاً")
        val key = existingIdempotencyKey ?: UuidV7Generator.generate()
        val canonicalJson = CanonicalJsonSerializer.canonicalString(json.encodeToString(payload))

        // Layer 3: Persist PendingSubmissionEntity BEFORE sending over weak 4G!
        database.pendingSubmissionDao().upsert(
            PendingSubmissionEntity(
                idempotencyKey = key,
                userId = session.userId,
                role = session.role.name,
                method = method,
                endpoint = endpoint,
                canonicalPayloadJson = canonicalJson,
                status = "IN_FLIGHT"
            )
        )

        return try {
            val resp = call(apiFor(session.baseUrl), key)
            handleResponse(resp, idempotencyKey = key, userId = session.userId)
        } catch (_: IOException) {
            // Keep PendingSubmissionEntity with the EXACT same UUIDv7 key for safe retry!
            database.pendingSubmissionDao().updateStatus(
                key = key,
                currentUserId = session.userId,
                status = "RETRYABLE_NETWORK_ERROR",
                error = "انقطع الاتصال أثناء الإرسال؛ اضغط إعادة المحاولة بأمان دون تكرار العملية"
            )
            ApiResult.NetworkRetryable(
                idempotencyKey = key,
                message = "انقطع الاتصال منتصف الإرسال. اضغط «إعادة المحاولة الآمنة» (نفس المفتاح محمي ضد التكرار)."
            )
        }
    }

    suspend fun <T> handleResponse(
        resp: Response<T>,
        idempotencyKey: String?,
        userId: String?
    ): ApiResult<T> {
        if (resp.isSuccessful) {
            if (idempotencyKey != null && userId != null) {
                database.pendingSubmissionDao().deleteByKey(idempotencyKey, userId)
            }
            val body = resp.body()
            @Suppress("UNCHECKED_CAST")
            return ApiResult.Success(body as T)
        }

        val errBodyStr = resp.errorBody()?.string().orEmpty()
        val parsed = runCatching { json.decodeFromString<ApiErrorDto>(errBodyStr) }
            .getOrElse { ApiErrorDto("HTTP_${resp.code()}", "تعذر إتمام الطلب (${resp.code()})") }

        // Handle 401 instant session invalidation + full shared-phone wipe
        if (resp.code() == 401 && parsed.code in setOf("ACCOUNT_DISABLED", "SESSION_REVOKED", "TOKEN_EXPIRED", "INVALID_TOKEN")) {
            sessionStore.clearSession()
            database.wipeAllForSharedPhoneSafety()
            _sessionInvalidated.tryEmit(parsed.message)
        }

        if (idempotencyKey != null && userId != null && resp.code() in 400..499 && parsed.code != "IDEMPOTENCY_IN_PROGRESS") {
            database.pendingSubmissionDao().deleteByKey(idempotencyKey, userId)
        }

        return ApiResult.Error(parsed.code, parsed.message)
    }
}
