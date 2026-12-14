package mx.koy.app

import android.app.Activity
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@InvokeArg
class WriteArgs {
    lateinit var value: String
}

/** Encrypts the account secret with an AES key that never leaves Android Keystore. */
@TauriPlugin
class SecretPlugin(private val activity: Activity) : Plugin(activity) {
    private val alias = "koy.master.v1"
    private val prefs get() = activity.getSharedPreferences("koy_secret", Context.MODE_PRIVATE)

    private fun key(create: Boolean): SecretKey? {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(alias, null) as? SecretKey)?.let { return it }
        if (!create) return null
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(spec) }.generateKey()
    }

    @Command
    fun write(invoke: Invoke) {
        try {
            val value = invoke.parseArgs(WriteArgs::class.java).value
            val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key(true)) }
            val sealed = cipher.iv + cipher.doFinal(value.toByteArray())
            // commit(), not apply(): the caller must know the backup key is on disk.
            check(prefs.edit().putString("v", Base64.encodeToString(sealed, Base64.NO_WRAP)).commit())
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject("No se pudo guardar la clave en el teléfono")
        }
    }

    @Command
    fun read(invoke: Invoke) {
        val stored = prefs.getString("v", null) ?: return invoke.resolve(JSObject())
        try {
            val raw = Base64.decode(stored, Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(false), GCMParameterSpec(128, raw, 0, 12)) }
            invoke.resolve(JSObject().put("value", String(cipher.doFinal(raw, 12, raw.size - 12))))
        } catch (e: Exception) {
            // Never fall through to "no account": that would silently create a new one.
            invoke.reject("No se pudo abrir la clave guardada en el teléfono")
        }
    }
}
