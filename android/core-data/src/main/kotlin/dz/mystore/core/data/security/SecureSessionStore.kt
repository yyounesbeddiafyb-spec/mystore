package dz.mystore.core.data.security

import android.content.Context
import android.util.Base64
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.google.crypto.tink.Aead
import com.google.crypto.tink.KeyTemplates
import com.google.crypto.tink.RegistryConfiguration
import com.google.crypto.tink.aead.AeadConfig
import com.google.crypto.tink.integration.android.AndroidKeysetManager
import dz.mystore.core.model.AdminThemeStyle
import dz.mystore.core.model.UserRole
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

private val Context.sessionDataStore: DataStore<Preferences> by preferencesDataStore(
    name = "mystore_secure_session"
)

@Serializable
data class UserSession(
    val userId: String,
    val username: String,
    val fullName: String,
    val role: UserRole,
    val accessToken: String,
    val refreshToken: String,
    val baseUrl: String
)

/**
 * Hardware-backed encrypted session store using **Google Tink AEAD + Android Keystore + DataStore**
 * (modern replacement for deprecated EncryptedSharedPreferences).
 */
class SecureSessionStore(private val context: Context) {
    private val json = Json { ignoreUnknownKeys = true }
    private val sessionKey = stringPreferencesKey("encrypted_session_v1")
    private val serverUrlKey = stringPreferencesKey("server_base_url_v1")
    private val adminThemeKey = stringPreferencesKey("admin_theme_style_v1")
    private val aad = "mystore_session_aad_v1".toByteArray(Charsets.UTF_8)

    private val aead: Aead by lazy {
        AeadConfig.register()
        val keysetHandle = AndroidKeysetManager.Builder()
            .withSharedPref(context, "mystore_tink_keyset", "mystore_tink_prefs")
            .withKeyTemplate(KeyTemplates.get("AES256_GCM"))
            .withMasterKeyUri("android-keystore://mystore_master_key_v1")
            .build()
            .keysetHandle
        keysetHandle.getPrimitive(RegistryConfiguration.get(), Aead::class.java)
    }

    val sessionFlow: Flow<UserSession?> = context.sessionDataStore.data.map { prefs ->
        val encoded = prefs[sessionKey] ?: return@map null
        runCatching {
            val cipherBytes = Base64.decode(encoded, Base64.NO_WRAP)
            val plain = aead.decrypt(cipherBytes, aad).toString(Charsets.UTF_8)
            json.decodeFromString<UserSession>(plain)
        }.getOrNull()
    }

    val adminThemeFlow: Flow<AdminThemeStyle> = context.sessionDataStore.data.map { prefs ->
        AdminThemeStyle.fromStorageKey(prefs[adminThemeKey])
    }

    suspend fun saveAdminTheme(theme: AdminThemeStyle) {
        context.sessionDataStore.edit { it[adminThemeKey] = theme.storageKey }
    }

    suspend fun getSession(): UserSession? = sessionFlow.first()

    suspend fun getSavedBaseUrl(): String =
        context.sessionDataStore.data.first()[serverUrlKey] ?: "https://api.your-abaya-shop.dz/"

    suspend fun saveBaseUrl(url: String) {
        val normalized = if (url.endsWith("/")) url else "$url/"
        context.sessionDataStore.edit { it[serverUrlKey] = normalized }
    }

    suspend fun saveSession(session: UserSession) {
        val plain = json.encodeToString(session).toByteArray(Charsets.UTF_8)
        val encrypted = Base64.encodeToString(aead.encrypt(plain, aad), Base64.NO_WRAP)
        context.sessionDataStore.edit { prefs ->
            prefs[sessionKey] = encrypted
            prefs[serverUrlKey] = session.baseUrl
        }
    }

    /** Wipes tokens immediately on logout, account switch, or 401 ACCOUNT_DISABLED/SESSION_REVOKED. */
    suspend fun clearSession() {
        context.sessionDataStore.edit { it.remove(sessionKey) }
    }
}
