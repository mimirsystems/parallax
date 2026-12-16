// Ported from expo/expo packages/expo-store-review/android/src/main/java/expo/modules/storereview/StoreReviewModule.kt
// @ e9e324c. Copyright (c) 2015-present 650 Industries, Inc. (aka Expo). MIT, see third_party/expo/LICENSE. Dropped:
// ExpoModulesCore (`Module`, `Promise`, the exceptions). Changed: the answers go to Rust's pointer, as text.

package io.github.xuckless.parallax.storereview

import android.app.Activity
import android.content.pm.PackageManager
import com.google.android.play.core.review.ReviewManagerFactory

internal object StoreReview {
    private const val PLAY_STORE = "com.android.vending"

    /** `is_available` or `request_review`; `reply` is Rust's pointer, given back once. Main thread only. */
    @JvmStatic
    fun call(activity: Activity, reply: Long, name: String, argument: String) {
        when (name) {
            "is_available" -> answer(reply, null, isPlayStoreInstalled(activity).toString())
            "request_review" -> requestReview(activity, reply)
            else -> answer(reply, "failed", "unknown call")
        }
    }

    private fun requestReview(activity: Activity, reply: Long) {
        val manager = ReviewManagerFactory.create(activity)
        manager.requestReviewFlow().addOnCompleteListener { request ->
            val info = if (request.isSuccessful) request.result else null
            if (info == null) return@addOnCompleteListener answer(reply, "failed", "Google Play gave no review flow")
            manager.launchReviewFlow(activity, info).addOnCompleteListener { flow ->
                if (flow.isSuccessful) answer(reply, null, "done") else answer(reply, "failed", "the review flow did not finish")
            }
        }
    }

    private fun isPlayStoreInstalled(activity: Activity): Boolean = try {
        activity.packageManager.getPackageInfo(PLAY_STORE, 0)
        true
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }

    private fun answer(reply: Long, errorName: String?, text: String?) = nativeAnswer(reply, errorName, text)

    @JvmStatic private external fun nativeAnswer(reply: Long, errorName: String?, text: String?)
}
