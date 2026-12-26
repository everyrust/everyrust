package com.everyrust.unlock

import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK
import android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import androidx.annotation.RequiresApi
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.everyrust.ui.askActivity
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_unlock`:
 * `EveryrustApp(plugins = listOf(UnlockPlugin()))`.
 */
class UnlockPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_unlock.read") { context, _: ReadLock ->
            context.keyguard()
            // Android does not say if it is a face, a finger or a PIN.
            "ScreenLock"
        }
        registry.call("everyrust_unlock.unlock") { context, unlock: Unlock ->
            val keyguard = context.keyguard()
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                context.showPrompt(unlock.reason)
            } else {
                // Before Android 10, only this screen takes the PIN too.
                @Suppress("DEPRECATION")
                val screen = keyguard.createConfirmDeviceCredentialIntent(unlock.reason, null)
                val result = context.askActivity(StartActivityForResult(), screen)
                result.resultCode == Activity.RESULT_OK
            }
        }
    }
}

private fun Context.keyguard(): KeyguardManager {
    val keyguard = getSystemService(KeyguardManager::class.java)
    // A face or a finger is only possible together with a PIN, a pattern or a password.
    if (!keyguard.isDeviceSecure) throw PluginUnavailable()
    return keyguard
}

/**
 * The answer is `false` if the user closes the screen or is not recognised.
 *
 * This is Android's own class. The one of AndroidX has to be made before the activity starts, and
 * a plugin has the activity only later.
 */
@RequiresApi(Build.VERSION_CODES.Q)
private suspend fun Context.showPrompt(reason: String): Boolean =
    suspendCancellableCoroutine { waiting ->
        val prompt = BiometricPrompt.Builder(this).setTitle(reason)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            prompt.setAllowedAuthenticators(BIOMETRIC_WEAK or DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION") prompt.setDeviceCredentialAllowed(true)
        }
        val callback =
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(
                    result: BiometricPrompt.AuthenticationResult
                ) {
                    if (waiting.isActive) waiting.resume(true)
                }

                override fun onAuthenticationError(code: Int, text: CharSequence) {
                    if (!waiting.isActive) return
                    when (code) {
                        BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED,
                        BiometricPrompt.BIOMETRIC_ERROR_CANCELED,
                        BiometricPrompt.BIOMETRIC_ERROR_TIMEOUT -> waiting.resume(false)
                        BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL ->
                            waiting.resumeWithException(PluginUnavailable())
                        else -> waiting.resumeWithException(Exception(text.toString()))
                    }
                }
            }
        val cancel = CancellationSignal()
        waiting.invokeOnCancellation { cancel.cancel() }
        prompt.build().authenticate(cancel, mainExecutor, callback)
    }

// The same names as in Rust.

@Serializable private class ReadLock

@Serializable private class Unlock(val reason: String)
