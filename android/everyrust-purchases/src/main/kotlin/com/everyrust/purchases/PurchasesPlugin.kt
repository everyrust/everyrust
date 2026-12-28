package com.everyrust.purchases

import android.app.Activity
import android.content.Context
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClient.BillingResponseCode
import com.android.billingclient.api.BillingClient.ProductType
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.ConsumeParams
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.PurchasesUpdatedListener
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import com.android.billingclient.api.acknowledgePurchase
import com.android.billingclient.api.consumePurchase
import com.android.billingclient.api.queryProductDetails
import com.android.billingclient.api.queryPurchasesAsync
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.PluginUnavailable
import kotlinx.coroutines.CompletableDeferred
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_purchases`:
 * `EveryrustApp(plugins = listOf(PurchasesPlugin()))`. It uses Google Play Billing, and the sheet
 * to pay is the one of Google Play.
 */
class PurchasesPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_purchases.products") { context, wanted: LoadProducts ->
            Store.of(context).products(wanted.ids)
        }
        registry.call("everyrust_purchases.buy") { context, wanted: BuyProduct ->
            Store.of(context).buy(context, wanted.id)
        }
        registry.call("everyrust_purchases.finish") { context, purchase: FinishPurchase ->
            Store.of(context).finish(purchase)
        }
        registry.call("everyrust_purchases.entitlements") { context, _: Entitlements ->
            Store.of(context).owned().map { it.info() }
        }
        // Google Play has nothing to bring from another device: it always knows all purchases.
        registry.call("everyrust_purchases.restore") { context, _: RestorePurchases ->
            Store.of(context).owned().map { it.info() }
        }
        registry.call("everyrust_purchases.updates") { context, _: PurchaseUpdates ->
            Store.of(context).next()
        }
    }
}

/**
 * The one connection of the app to Google Play. Google Play Billing calls everything on the main
 * thread, as the plugin does.
 */
private class Store(app: Context) : PurchasesUpdatedListener {
    private val client =
        BillingClient.newBuilder(app)
            .setListener(this)
            .enablePendingPurchases(
                PendingPurchasesParams.newBuilder().enableOneTimeProducts().build()
            )
            .enableAutoServiceReconnection()
            .build()
    private var connecting: CompletableDeferred<Unit>? = null
    private val details = HashMap<String, ProductDetails>()
    private var buying: Buying? = null

    /** What came outside of a purchase, until the app asks for it with `PurchaseUpdates`. */
    private val waiting = ArrayList<PurchaseInfo>()
    private var listener: CompletableDeferred<List<PurchaseInfo>>? = null
    private val sent = HashSet<String>()
    private var started = false

    private class Buying(val id: String, val answer: CompletableDeferred<Answer>)

    private class Answer(val result: BillingResult, val purchases: List<Purchase>)

    companion object {
        private var store: Store? = null

        fun of(context: Context): Store =
            store ?: Store(context.applicationContext).also { store = it }
    }

    private suspend fun connect() {
        if (client.isReady) return
        val done =
            connecting
                ?: CompletableDeferred<Unit>().also { done ->
                    connecting = done
                    client.startConnection(
                        object : BillingClientStateListener {
                            override fun onBillingSetupFinished(result: BillingResult) {
                                if (result.responseCode == BillingResponseCode.OK) {
                                    done.complete(Unit)
                                } else {
                                    done.completeExceptionally(problem(result))
                                }
                            }

                            // It connects again by itself, with enableAutoServiceReconnection.
                            override fun onBillingServiceDisconnected() {}
                        }
                    )
                }
        try {
            done.await()
        } finally {
            if (connecting === done) connecting = null
        }
    }

    suspend fun products(ids: List<String>): List<ProductInfo> {
        connect()
        if (ids.isEmpty()) return emptyList()
        // The app doesn't say which ids are subscriptions, and Google Play asks for one type.
        val found = query(ids, ProductType.INAPP) + query(ids, ProductType.SUBS)
        found.forEach { details[it.productId] = it }
        return ids.mapNotNull { id -> found.find { it.productId == id }?.let(::productInfo) }
    }

    private suspend fun query(ids: List<String>, type: String): List<ProductDetails> {
        val products =
            ids.map {
                QueryProductDetailsParams.Product.newBuilder()
                    .setProductId(it)
                    .setProductType(type)
                    .build()
            }
        val answer =
            client.queryProductDetails(
                QueryProductDetailsParams.newBuilder().setProductList(products).build()
            )
        if (answer.billingResult.responseCode != BillingResponseCode.OK) {
            throw problem(answer.billingResult)
        }
        return answer.productDetailsList.orEmpty()
    }

    suspend fun buy(context: Context, id: String): Bought {
        // The sheet of Google Play needs a window.
        val activity = context as? Activity ?: throw PluginUnavailable()
        connect()
        val product =
            details[id]
                ?: (query(listOf(id), ProductType.INAPP) + query(listOf(id), ProductType.SUBS))
                    .firstOrNull()
                    ?.also { details[id] = it }
                ?: throw IllegalStateException("Google Play has no product $id for sale")
        // The offer whose price the app showed.
        val offer =
            if (product.productType == ProductType.SUBS) {
                basePlan(product)?.offerToken
            } else {
                product.oneTimePurchaseOfferDetails?.offerToken
            }
        val item =
            BillingFlowParams.ProductDetailsParams.newBuilder()
                .setProductDetails(product)
                .apply { if (offer != null) setOfferToken(offer) }
                .build()
        val flow = BillingFlowParams.newBuilder().setProductDetailsParamsList(listOf(item)).build()
        check(buying == null) { "Another purchase is open" }
        val waiting = Buying(id, CompletableDeferred())
        buying = waiting
        val answer =
            try {
                val launched = client.launchBillingFlow(activity, flow)
                if (launched.responseCode == BillingResponseCode.OK) {
                    waiting.answer.await()
                } else {
                    Answer(launched, emptyList())
                }
            } finally {
                buying = null
            }
        return when (answer.result.responseCode) {
            BillingResponseCode.OK -> {
                val purchase =
                    answer.purchases.firstOrNull { it.isFor(id) }
                        ?: throw IllegalStateException("Google Play did not say what was bought")
                if (purchase.purchaseState == Purchase.PurchaseState.PURCHASED) {
                    sent += purchase.purchaseToken
                    Bought("purchased", purchase.info())
                } else {
                    // A payment in cash, for example. onPurchasesUpdated gets it when it is paid.
                    Bought("pending")
                }
            }
            BillingResponseCode.USER_CANCELED -> Bought("cancelled")
            // Such as a consumable product that the app did not finish yet: give that one.
            BillingResponseCode.ITEM_ALREADY_OWNED ->
                owned().firstOrNull { it.isFor(id) }?.let { Bought("purchased", it.info()) }
                    ?: throw problem(answer.result)
            else -> throw problem(answer.result)
        }
    }

    override fun onPurchasesUpdated(result: BillingResult, purchases: List<Purchase>?) {
        val all = purchases.orEmpty()
        val buying = buying
        val forBuying =
            buying != null &&
                (result.responseCode != BillingResponseCode.OK ||
                    all.any { it.isFor(buying.id) })
        if (forBuying) buying.answer.complete(Answer(result, all))
        if (result.responseCode != BillingResponseCode.OK) return
        // A pending purchase that is paid now, or one with a promo code in Google Play.
        all.filter { !forBuying || !it.isFor(buying.id) }.forEach(::send)
    }

    private fun send(purchase: Purchase) {
        if (purchase.purchaseState != Purchase.PurchaseState.PURCHASED) return
        // Each one once, as iOS does.
        if (!sent.add(purchase.purchaseToken)) return
        val info = purchase.info()
        val listener = listener
        if (listener != null) {
            this.listener = null
            listener.complete(listOf(info))
        } else {
            waiting += info
        }
    }

    suspend fun next(): List<PurchaseInfo> {
        connect()
        if (!started) {
            // As on iOS, the purchases that the app did not finish come once after the start, such
            // as one that was paid while the app was closed.
            owned().filter { !it.isAcknowledged }.forEach(::send)
            started = true
        }
        if (waiting.isNotEmpty()) return waiting.toList().also { waiting.clear() }
        // Only one waits. The one before gets an empty answer, and doesn't wait for ever.
        listener?.complete(emptyList())
        val mine = CompletableDeferred<List<PurchaseInfo>>()
        listener = mine
        try {
            return mine.await()
        } finally {
            if (listener === mine) listener = null
        }
    }

    /** The products bought once, also consumable ones not finished yet, and the subscriptions. */
    suspend fun owned(): List<Purchase> {
        connect()
        return (query(ProductType.INAPP) + query(ProductType.SUBS)).filter {
            it.purchaseState == Purchase.PurchaseState.PURCHASED
        }
    }

    private suspend fun query(type: String): List<Purchase> {
        val answer =
            client.queryPurchasesAsync(
                QueryPurchasesParams.newBuilder().setProductType(type).build()
            )
        if (answer.billingResult.responseCode != BillingResponseCode.OK) {
            throw problem(answer.billingResult)
        }
        return answer.purchasesList
    }

    suspend fun finish(purchase: FinishPurchase) {
        val token =
            purchase.token ?: throw IllegalArgumentException("not a purchase of Google Play")
        connect()
        val result =
            if (purchase.consume) {
                client
                    .consumePurchase(ConsumeParams.newBuilder().setPurchaseToken(token).build())
                    .billingResult
            } else {
                val owned = owned().find { it.purchaseToken == token }
                if (owned == null || owned.isAcknowledged) return
                client.acknowledgePurchase(
                    AcknowledgePurchaseParams.newBuilder().setPurchaseToken(token).build()
                )
            }
        // Consumed already.
        if (result.responseCode == BillingResponseCode.ITEM_NOT_OWNED) return
        if (result.responseCode != BillingResponseCode.OK) throw problem(result)
    }
}

/** The base plan of a subscription, and not an offer such as a free trial. */
private fun basePlan(product: ProductDetails): ProductDetails.SubscriptionOfferDetails? {
    val offers = product.subscriptionOfferDetails.orEmpty()
    return offers.firstOrNull { it.offerId == null } ?: offers.firstOrNull()
}

private fun productInfo(product: ProductDetails): ProductInfo? =
    if (product.productType == ProductType.SUBS) {
        // The last phase is the one that repeats, after a free trial or an offer.
        basePlan(product)?.pricingPhases?.pricingPhaseList?.lastOrNull()?.let {
            ProductInfo(
                product.productId,
                product.name,
                product.description,
                it.formattedPrice,
                it.billingPeriod,
            )
        }
    } else {
        product.oneTimePurchaseOfferDetails?.let {
            ProductInfo(
                product.productId,
                product.name,
                product.description,
                it.formattedPrice,
                null,
            )
        }
    }

/** The plugin buys one product at a time, so each purchase is of one. */
private fun Purchase.isFor(id: String) = productsList.any { it.productId == id }

private fun Purchase.info() =
    PurchaseInfo(
        product_id = productsList.first().productId,
        id = orderId ?: purchaseToken,
        quantity = productsList.first().quantity,
        finished = isAcknowledged,
        proof = Proof(store = "google", token = purchaseToken, order_id = orderId),
    )

private fun problem(result: BillingResult): Exception =
    when (result.responseCode) {
        // No Google Play, or no account in it, or not in a country where it sells.
        BillingResponseCode.BILLING_UNAVAILABLE,
        BillingResponseCode.FEATURE_NOT_SUPPORTED -> PluginUnavailable()
        else ->
            IllegalStateException(
                "Google Play answered ${result.responseCode}: ${result.debugMessage}"
            )
    }

// The same names as in Rust. Json leaves out a field that has its default, so only `purchase` has
// one.

@Serializable private class LoadProducts(val ids: List<String>)

@Serializable private class BuyProduct(val id: String)

@Serializable private class FinishPurchase(val id: String, val token: String?, val consume: Boolean)

@Serializable private class Entitlements

@Serializable private class RestorePurchases

@Serializable private class PurchaseUpdates

@Serializable
private class ProductInfo(
    val id: String,
    val title: String,
    val description: String,
    val price: String,
    val period: String?,
)

@Serializable private class Bought(val state: String, val purchase: PurchaseInfo? = null)

@Serializable
private class PurchaseInfo(
    val product_id: String,
    val id: String,
    val quantity: Int,
    val finished: Boolean,
    val proof: Proof,
)

@Serializable private class Proof(val store: String, val token: String, val order_id: String?)
