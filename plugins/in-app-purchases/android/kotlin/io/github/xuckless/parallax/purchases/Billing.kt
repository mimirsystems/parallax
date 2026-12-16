// Ported from Choochmeque/tauri-plugin-iap android/src/main/java/app/tauri/iap/IapPlugin.kt @ 51f529c (`getProducts`,
// `purchase`, `restorePurchases`, `getProductStatus`, `handlePurchase`, `onPurchasesUpdated`). Copyright (c) 2025 Vladimir
// Pankratov. MIT, see third_party/tauri-plugin-iap/LICENSE. Dropped: Tauri's plugin base, `Invoke` and its argument classes,
// subscription offers, upgrades and downgrades (`oldProductId`), obfuscated profile ids, `consumePurchase`, purchase
// history, the event `purchaseUpdated`. Changed: one object, because Play wants one client and one listener; answers go to
// Rust's pointer once, as JSON (src/android.rs); a purchase is acknowledged as it arrives (Play refunds an unacknowledged
// one after three days); the product type is found by asking for one-time products first, then subscriptions.

package io.github.xuckless.parallax.purchases

import android.app.Activity
import android.content.Context
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.PurchasesUpdatedListener
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import org.json.JSONArray
import org.json.JSONObject

/** The store's one client. Main thread only; Rust's pointers are `reply` (a call) and the watch's own. */
internal object Billing : PurchasesUpdatedListener {
    private var client: BillingClient? = null
    /** The purchase whose sheet is up: Rust's pointer, and the answer to give when the store reports. */
    private var pendingReply = 0L
    private var watching = false
    private val types = listOf(BillingClient.ProductType.INAPP, BillingClient.ProductType.SUBS)

    /** `argument`: for `products` the ids, one per line; for `purchase` the id, then a line with the account id or nothing. */
    @JvmStatic
    fun call(activity: Activity, reply: Long, name: String, argument: String) {
        ready(activity.applicationContext, reply) { client ->
            val lines = argument.split("\n")
            when (name) {
                "products" -> products(client, reply, lines.filter { it.isNotEmpty() })
                "purchase" -> purchase(activity, client, reply, lines[0], lines.getOrNull(1)?.takeIf { it.isNotEmpty() })
                "owned", "restore" -> owned(client) { ids -> ids?.let { answer(reply, null, JSONArray(it).toString()) }
                    ?: answer(reply, "failed", "the store could not list what is owned") }
                else -> answer(reply, "failed", "unknown call")
            }
        }
    }

    /** Starts the stream of changes to what is owned: every purchase that arrives, and the state at the start. */
    @JvmStatic
    fun watch(activity: Activity) {
        watching = true
        ready(activity.applicationContext, 0L) { client -> owned(client) { ids -> ids?.let { nativeEvent(JSONArray(it).toString()) } } }
    }

    /** The client, connected; `then` runs with it, or the call fails with the store's words. */
    private fun ready(context: Context, reply: Long, then: (BillingClient) -> Unit) {
        val existing = client
        if (existing != null && existing.isReady) return then(existing)
        val created = existing ?: BillingClient.newBuilder(context)
            .setListener(this)
            .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
            .enableAutoServiceReconnection()
            .build()
        client = created
        created.startConnection(object : BillingClientStateListener {
            override fun onBillingSetupFinished(result: BillingResult) {
                if (result.responseCode == BillingClient.BillingResponseCode.OK) then(created)
                else if (reply != 0L) answer(reply, failureName(result), result.debugMessage)
            }

            override fun onBillingServiceDisconnected() {}
        })
    }

    private fun failureName(result: BillingResult) = when (result.responseCode) {
        BillingClient.BillingResponseCode.BILLING_UNAVAILABLE, BillingClient.BillingResponseCode.FEATURE_NOT_SUPPORTED -> "not_allowed"
        BillingClient.BillingResponseCode.NETWORK_ERROR, BillingClient.BillingResponseCode.SERVICE_UNAVAILABLE,
        BillingClient.BillingResponseCode.SERVICE_DISCONNECTED -> "network"
        BillingClient.BillingResponseCode.ITEM_UNAVAILABLE -> "no_such_product"
        else -> "failed"
    }

    /** The details of each id, one-time products and subscriptions alike. */
    private fun details(client: BillingClient, ids: List<String>, then: (List<ProductDetails>?, BillingResult?) -> Unit) {
        val found = mutableListOf<ProductDetails>()
        fun next(rest: List<String>) {
            if (rest.isEmpty()) return then(found, null)
            val params = QueryProductDetailsParams.newBuilder().setProductList(ids.map {
                QueryProductDetailsParams.Product.newBuilder().setProductId(it).setProductType(rest[0]).build()
            }).build()
            client.queryProductDetailsAsync(params) { result, query ->
                // A type that holds none of the ids answers an error, or an empty list: the next one is asked.
                if (result.responseCode == BillingClient.BillingResponseCode.OK) found += query.productDetailsList
                if (result.responseCode != BillingClient.BillingResponseCode.OK && rest.size == 1 && found.isEmpty()) {
                    then(null, result)
                } else {
                    next(rest.drop(1))
                }
            }
        }
        next(types)
    }

    private fun products(client: BillingClient, reply: Long, ids: List<String>) {
        details(client, ids) { list, result ->
            if (list == null) return@details answer(reply, failureName(result!!), result.debugMessage)
            val out = JSONArray()
            for (d in list) {
                // One-time products have one price; a subscription shows its first offer's first phase.
                val one = d.oneTimePurchaseOfferDetails
                val phase = d.subscriptionOfferDetails?.firstOrNull()?.pricingPhases?.pricingPhaseList?.firstOrNull()
                out.put(JSONObject()
                    .put("id", d.productId).put("name", d.title).put("description", d.description)
                    .put("price", one?.formattedPrice ?: phase?.formattedPrice)
                    .put("micros", one?.priceAmountMicros ?: phase?.priceAmountMicros)
                    .put("currency", one?.priceCurrencyCode ?: phase?.priceCurrencyCode))
            }
            answer(reply, null, out.toString())
        }
    }

    private fun purchase(activity: Activity, client: BillingClient, reply: Long, id: String, account: String?) {
        if (pendingReply != 0L) return answer(reply, "failed", "another purchase is open")
        // Claimed now, before the async details query: a second purchase must see it, not race into the gap.
        pendingReply = reply
        details(client, listOf(id)) { list, result ->
            val product = list?.firstOrNull { it.productId == id }
            if (product == null) {
                pendingReply = 0L
                return@details answer(reply, if (result == null) "no_such_product" else failureName(result), if (result == null) id else result.debugMessage)
            }
            val params = BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(product)
            // A subscription needs an offer: the first one, as tauri-plugin-iap does by default.
            product.subscriptionOfferDetails?.firstOrNull()?.offerToken?.let { params.setOfferToken(it) }
            val flow = BillingFlowParams.newBuilder().setProductDetailsParamsList(listOf(params.build()))
            account?.let { flow.setObfuscatedAccountId(it) }
            val launched = client.launchBillingFlow(activity, flow.build())
            if (launched.responseCode != BillingClient.BillingResponseCode.OK) {
                pendingReply = 0L
                answer(reply, failureName(launched), launched.debugMessage)
            }
        }
    }

    /** The ids of what is owned and paid for (pending purchases are not owned yet), or null on failure. */
    private fun owned(client: BillingClient, then: (List<String>?) -> Unit) {
        val ids = mutableListOf<String>()
        fun next(rest: List<String>) {
            if (rest.isEmpty()) return then(ids.distinct().sorted())
            client.queryPurchasesAsync(QueryPurchasesParams.newBuilder().setProductType(rest[0]).build()) { result, purchases ->
                if (result.responseCode != BillingClient.BillingResponseCode.OK) return@queryPurchasesAsync then(null)
                purchases.filter { it.purchaseState == Purchase.PurchaseState.PURCHASED }.forEach { acknowledge(it); ids += it.products }
                next(rest.drop(1))
            }
        }
        next(types)
    }

    override fun onPurchasesUpdated(result: BillingResult, purchases: List<Purchase>?) {
        val reply = pendingReply
        pendingReply = 0L
        when (result.responseCode) {
            BillingClient.BillingResponseCode.OK -> {
                purchases?.forEach { acknowledge(it) }
                val states = purchases.orEmpty().map { it.purchaseState }
                if (reply != 0L) {
                    answer(reply, null, if (Purchase.PurchaseState.PURCHASED in states) "purchased" else "pending")
                }
                client?.let { c -> if (watching) owned(c) { ids -> ids?.let { nativeEvent(JSONArray(it).toString()) } } }
            }
            BillingClient.BillingResponseCode.USER_CANCELED -> if (reply != 0L) answer(reply, null, "cancelled")
            else -> if (reply != 0L) answer(reply, failureName(result), result.debugMessage)
        }
    }

    /** Play refunds a purchase nobody acknowledged within three days. */
    private fun acknowledge(purchase: Purchase) {
        if (purchase.purchaseState != Purchase.PurchaseState.PURCHASED || purchase.isAcknowledged) return
        client?.acknowledgePurchase(AcknowledgePurchaseParams.newBuilder().setPurchaseToken(purchase.purchaseToken).build()) {}
    }

    /** Once per pointer: a second answer would reach freed memory. */
    private fun answer(reply: Long, errorName: String?, text: String?) = nativeAnswer(reply, errorName, text)

    @JvmStatic private external fun nativeAnswer(reply: Long, errorName: String?, text: String?)
    @JvmStatic private external fun nativeEvent(json: String)
}
