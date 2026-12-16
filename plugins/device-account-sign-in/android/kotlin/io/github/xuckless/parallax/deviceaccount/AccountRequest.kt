// Ported from flutter/packages packages/google_sign_in/google_sign_in_android/android/src/main/kotlin/io/flutter/plugins/
// googlesignin/GoogleSignInPlugin.kt (`getCredential`, `clearCredentialState`) @ google_sign_in_android's tree at the pin in
// third_party/flutter/PORTED.md. Copyright 2013 The Flutter Authors, BSD-3-Clause, see third_party/flutter/LICENSE.
// Dropped: the Pigeon API and its result types, the Activity result listener, `authorize` and scopes, hosted domains, the
// button flow, `clearAuthorizationToken`. Changed: callbacks answer Rust's pointer once (as the passkeys plugin's request
// does), on the main thread; errors are a short name and the OS's words.

package io.github.xuckless.parallax.deviceaccount

import android.app.Activity
import android.os.CancellationSignal
import androidx.credentials.ClearCredentialStateRequest
import androidx.credentials.CredentialManager
import androidx.credentials.CredentialManagerCallback
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetCredentialResponse
import androidx.credentials.exceptions.ClearCredentialException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import androidx.credentials.exceptions.GetCredentialUnsupportedException
import androidx.credentials.exceptions.NoCredentialException
import com.google.android.libraries.identity.googleid.GetGoogleIdOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import org.json.JSONObject

/**
 * One sign-in or sign-out. `reply` is Rust's (src/android.rs): `answer` gives it back once and zeroes it. Main thread only.
 */
internal class AccountRequest(private var reply: Long) {
    private val cancellationSignal = CancellationSignal()

    /** `optionsJson`: serverClientId, onlyAuthorized, nonce (src/lib.rs `Request`). */
    fun signIn(activity: Activity, optionsJson: String) = guarded {
        val options = JSONObject(optionsJson)
        val serverClientId = options.optString("serverClientId")
        if (serverClientId.isEmpty()) {
            return@guarded answer("not_configured", "Google needs the server's web client id (Request::google_server_client_id)", null)
        }
        val google = GetGoogleIdOption.Builder()
            .setFilterByAuthorizedAccounts(options.optBoolean("onlyAuthorized"))
            .setServerClientId(serverClientId)
            .apply { options.optString("nonce").takeIf { it.isNotEmpty() }?.let { setNonce(it) } }
            .build()
        CredentialManager.create(activity).getCredentialAsync(
            activity,
            GetCredentialRequest.Builder().addCredentialOption(google).build(),
            cancellationSignal,
            activity.mainExecutor,
            object : CredentialManagerCallback<GetCredentialResponse, GetCredentialException> {
                override fun onResult(result: GetCredentialResponse) {
                    val credential = result.credential
                    if (credential is CustomCredential &&
                        credential.type == GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL) {
                        val google = GoogleIdTokenCredential.createFrom(credential.data)
                        val json = JSONObject()
                            .put("provider", "google")
                            .put("user", google.id)
                            .put("email", google.id)
                            .put("displayName", google.displayName)
                            .put("givenName", google.givenName)
                            .put("familyName", google.familyName)
                            .put("picture", google.profilePictureUri?.toString())
                            .put("idToken", google.idToken)
                        answer(null, null, json.toString())
                    } else {
                        answer("failed", "Unexpected credential type: $credential", null)
                    }
                }

                override fun onError(e: GetCredentialException) {
                    val name = when (e) {
                        is GetCredentialCancellationException -> "cancelled"
                        is NoCredentialException -> "no_account"
                        is GetCredentialUnsupportedException -> "unsupported"
                        is GetCredentialProviderConfigurationException -> "not_configured"
                        else -> "failed"
                    }
                    answer(name, e.errorMessage?.toString() ?: e.type, null)
                }
            },
        )
    }

    fun signOut(activity: Activity) = guarded {
        CredentialManager.create(activity).clearCredentialStateAsync(
            ClearCredentialStateRequest(),
            cancellationSignal,
            activity.mainExecutor,
            object : CredentialManagerCallback<Void?, ClearCredentialException> {
                override fun onResult(result: Void?) = answer(null, null, "{}")
                override fun onError(e: ClearCredentialException) = answer("failed", e.errorMessage?.toString() ?: e.type, null)
            },
        )
    }

    /** Closes the sheet, if it is still up. */
    fun cancel() = cancellationSignal.cancel()

    private inline fun guarded(block: () -> Unit) {
        try {
            block()
        } catch (e: RuntimeException) {
            answer("failed", e.message ?: e.toString(), null)
        }
    }

    private fun answer(errorName: String?, words: String?, json: String?) {
        val pointer = reply
        // Once: a second answer would reach freed memory.
        if (pointer == 0L) return
        reply = 0L
        nativeAnswer(pointer, errorName, words ?: json)
    }

    private external fun nativeAnswer(reply: Long, errorName: String?, text: String?)
}
