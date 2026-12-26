package com.everyrust.signin

import android.content.Context
import androidx.credentials.ClearCredentialStateRequest
import androidx.credentials.CreatePublicKeyCredentialRequest
import androidx.credentials.CreatePublicKeyCredentialResponse
import androidx.credentials.CredentialManager
import androidx.credentials.CredentialOption
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetPublicKeyCredentialOption
import androidx.credentials.PublicKeyCredential
import androidx.credentials.exceptions.ClearCredentialProviderConfigurationException
import androidx.credentials.exceptions.CreateCredentialCancellationException
import androidx.credentials.exceptions.CreateCredentialProviderConfigurationException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_sign_in`, for Google and passkeys:
 * `EveryrustApp(plugins = listOf(SignInPlugin()))`.
 */
class SignInPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        // Apple has no button and no library for Android, so this shows nothing.
        registry.view("everyrust_sign_in.apple") { _: AppleButton, _: (Outcome) -> Unit, _ -> }
        registry.view("everyrust_sign_in.google") {
            button: GoogleButton,
            send: (Outcome) -> Unit,
            modifier ->
            GoogleButtonView(button, send, modifier)
        }
        registry.call("everyrust_sign_in.sign_out_of_google") { context, _: SignOutOfGoogle ->
            try {
                CredentialManager.create(context)
                    .clearCredentialState(ClearCredentialStateRequest())
            } catch (_: ClearCredentialProviderConfigurationException) {
                throw PluginUnavailable()
            }
        }
        registry.call("everyrust_sign_in.create_passkey") { context, passkey: Passkey ->
            context.createPasskey(passkey.options)
        }
        registry.call("everyrust_sign_in.use_passkey") { context, passkey: Passkey ->
            val answer = context.ask(GetPublicKeyCredentialOption(passkey.options))
            answer?.let { (it as PublicKeyCredential).authenticationResponseJson }
        }
    }
}

/** The answer is `null` if the user closes the screen. */
private suspend fun Context.createPasskey(options: String): String? =
    try {
        val made =
            CredentialManager.create(this)
                .createCredential(this, CreatePublicKeyCredentialRequest(options))
        (made as CreatePublicKeyCredentialResponse).registrationResponseJson
    } catch (_: CreateCredentialCancellationException) {
        null
    } catch (_: CreateCredentialProviderConfigurationException) {
        throw PluginUnavailable()
    }

/** Shows the screen of Android. The answer is `null` if the user closes it. */
private suspend fun Context.ask(option: CredentialOption) =
    try {
        CredentialManager.create(this)
            .getCredential(this, GetCredentialRequest(listOf(option)))
            .credential
    } catch (_: GetCredentialCancellationException) {
        null
    } catch (_: GetCredentialProviderConfigurationException) {
        // Such as a phone without Google Play services.
        throw PluginUnavailable()
    }

/** The answer is `null` if the user closes the screen. */
internal suspend fun Context.signInWithGoogle(button: GoogleButton): Outcome? {
    val option =
        GetSignInWithGoogleOption.Builder(button.client_id).setNonce(button.nonce).build()
    return try {
        val answer = ask(option) ?: return null
        val token = GoogleIdTokenCredential.createFrom(answer.data).idToken
        Outcome(GoogleAccount(token))
    } catch (_: PluginUnavailable) {
        Outcome()
    } catch (error: Exception) {
        if (error is kotlinx.coroutines.CancellationException) throw error
        Outcome(error = error.message ?: error.toString())
    }
}

// The same names as in Rust.

@Serializable
internal class GoogleButton(
    val label: String,
    val client_id: String,
    val ios_client_id: String?,
    val nonce: String,
)

@Serializable
internal class Outcome(val account: GoogleAccount? = null, val error: String? = null)

@Serializable internal class GoogleAccount(val id_token: String)

@Serializable private class SignOutOfGoogle

@Serializable private class Passkey(val options: String)

@Serializable
private class AppleButton(val label: String, val nonce: String, val web: AppleWeb?)

@Serializable private class AppleWeb(val services_id: String, val redirect_url: String)
