import EveryrustUI
import StoreKit

/// The iOS part of the crate `everyrust_purchases`: `EveryrustApp(plugins: [PurchasesPlugin()])`.
///
/// It uses StoreKit 2. The sheet that asks the user to pay is the system's.
public struct PurchasesPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        // Apple: listen from the start of the app, or a purchase that completes outside of it, such
        // as after a parent agreed, is lost.
        Updates.shared.start()
        registry.call("everyrust_purchases.products") { (wanted: LoadProducts) -> [ProductInfo] in
            try await Product.products(for: wanted.ids).map(ProductInfo.init)
        }
        registry.call("everyrust_purchases.buy") { (wanted: BuyProduct) -> Bought in
            try await buy(wanted.id)
        }
        registry.call("everyrust_purchases.finish") { (purchase: FinishPurchase) in
            await finish(purchase.id)
        }
        registry.call("everyrust_purchases.entitlements") { (_: Entitlements) -> [Purchase] in
            await entitlements()
        }
        registry.call("everyrust_purchases.restore") { (_: RestorePurchases) -> [Purchase] in
            do {
                try await AppStore.sync()
            } catch StoreKitError.userCancelled {
                // The user did not sign in. What the device knows is still the answer.
            }
            return await entitlements()
        }
        registry.call("everyrust_purchases.updates") { (_: PurchaseUpdates) -> [Purchase] in
            await Updates.shared.next()
        }
    }
}

@MainActor
private func buy(_ id: String) async throws -> Bought {
    // Screen Time, or a profile of a company, can forbid it.
    guard AppStore.canMakePayments else { throw PluginDenied() }
    guard let product = try await Product.products(for: [id]).first else { throw NoProduct(id: id) }
    let result: Product.PurchaseResult
    do {
        result = try await product.purchase()
    } catch Product.PurchaseError.purchaseNotAllowed {
        throw PluginDenied()
    }
    switch result {
    case .success(let verification):
        guard let purchase = Purchase(verification, finished: false) else { throw Unverified() }
        return Bought(state: "purchased", purchase: purchase)
    case .pending:
        // Ask to Buy, or a payment that takes time. It comes in `Transaction.updates`.
        return Bought(state: "pending", purchase: nil)
    case .userCancelled:
        return Bought(state: "cancelled", purchase: nil)
    @unknown default:
        return Bought(state: "cancelled", purchase: nil)
    }
}

/// Without the main actor, so that the sequences of StoreKit stay on one side.
private func finish(_ id: String) async {
    for await result in StoreKit.Transaction.unfinished {
        let transaction = result.unsafePayloadValue
        if String(transaction.id) == id {
            await transaction.finish()
            return
        }
    }
}

/// What the user owns, and the consumable products that are not finished yet, as on Android.
private func entitlements() async -> [Purchase] {
    var unfinished = Set<UInt64>()
    var consumables: [VerificationResult<StoreKit.Transaction>] = []
    for await result in StoreKit.Transaction.unfinished {
        let transaction = result.unsafePayloadValue
        unfinished.insert(transaction.id)
        if transaction.productType == .consumable { consumables.append(result) }
    }
    var owned: [Purchase] = []
    for await result in StoreKit.Transaction.currentEntitlements {
        let finished = !unfinished.contains(result.unsafePayloadValue.id)
        if let purchase = Purchase(result, finished: finished) { owned.append(purchase) }
    }
    owned += consumables.compactMap { Purchase($0, finished: false) }
    return owned
}

/// What comes in `Transaction.updates`, until the app asks for it with `PurchaseUpdates`.
@MainActor
private final class Updates {
    static let shared = Updates()

    private var waiting: [Purchase] = []
    private var listener: CheckedContinuation<[Purchase], Never>?
    private var listening: Task<Void, Never>?

    func start() {
        guard listening == nil else { return }
        listening = Task.detached {
            for await result in StoreKit.Transaction.updates {
                // A refund, or a purchase that Apple could not verify, is not one to give.
                guard let purchase = Purchase(result, finished: false) else { continue }
                await Updates.shared.add(purchase)
            }
        }
    }

    func add(_ purchase: Purchase) {
        if let listener {
            self.listener = nil
            listener.resume(returning: [purchase])
        } else {
            waiting.append(purchase)
        }
    }

    func next() async -> [Purchase] {
        if !waiting.isEmpty {
            defer { waiting = [] }
            return waiting
        }
        // Only one waits. The one before gets an empty answer, and doesn't wait for ever.
        listener?.resume(returning: [])
        return await withCheckedContinuation { listener = $0 }
    }
}

private struct NoProduct: LocalizedError {
    let id: String
    var errorDescription: String? { "the App Store has no product \(id) for sale" }
}

private struct Unverified: LocalizedError {
    var errorDescription: String? { "the App Store could not verify the purchase" }
}

// The same names as in Rust.

private struct LoadProducts: Decodable {
    let ids: [String]
}

private struct BuyProduct: Decodable {
    let id: String
}

private struct FinishPurchase: Decodable {
    let id: String
}

private struct Entitlements: Decodable {}

private struct RestorePurchases: Decodable {}

private struct PurchaseUpdates: Decodable {}

private struct ProductInfo: Encodable {
    let id: String
    let title: String
    let description: String
    let price: String
    let period: String?

    init(_ product: Product) {
        id = product.id
        title = product.displayName
        description = product.description
        price = product.displayPrice
        period = product.type == .autoRenewable ? product.subscription.map(iso) : nil
    }
}

/// Such as `P1M`, as on Android.
private func iso(_ subscription: Product.SubscriptionInfo) -> String {
    let period = subscription.subscriptionPeriod
    let unit =
        switch period.unit {
        case .day: "D"
        case .week: "W"
        case .month: "M"
        case .year: "Y"
        @unknown default: "D"
        }
    return "P\(period.value)\(unit)"
}

private struct Bought: Encodable {
    let state: String
    let purchase: Purchase?
}

private struct Purchase: Encodable, Sendable {
    let product_id: String
    let id: String
    let quantity: Int
    let finished: Bool
    let proof: Proof

    /// Nil for a transaction that Apple could not verify, or that was refunded.
    init?(_ result: VerificationResult<StoreKit.Transaction>, finished: Bool) {
        guard case .verified(let transaction) = result, transaction.revocationDate == nil
        else { return nil }
        product_id = transaction.productID
        id = String(transaction.id)
        quantity = transaction.purchasedQuantity
        self.finished = finished
        proof = Proof(jws: result.jwsRepresentation)
    }
}

private struct Proof: Encodable, Sendable {
    var store = "apple"
    let jws: String
}
