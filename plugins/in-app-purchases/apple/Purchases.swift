// Ported from 0xtlt/prismsdk crates/prism-apple-build/apple/Bridge/PrismPurchases.swift @ d8dad48. MIT, see
// third_party/prism/LICENSE. Dropped: the `PRISM_STOREKIT` switch and its stub (the crate is the opt-in), the `prism_device_*`
// reply functions and stream ids (one C callback per call, one for the stream), `prism_store_*` names. Changed: the answers
// are JSON through `ParallaxPurchasesDone`, and the error names are this crate's (src/error.rs).

import Foundation
import StoreKit
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

/// `(context, json, error name, error words)`; the json when it worked.
public typealias ParallaxPurchasesDone = @convention(c) (
  UnsafeMutableRawPointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?, UnsafePointer<CChar>?
) -> Void
/// What the person owns now: a JSON array of product ids.
public typealias ParallaxPurchasesEvent = @convention(c) (UnsafePointer<CChar>) -> Void

/// Answers on the main thread, where GPUI is.
private struct Reply {
    let context: UnsafeMutableRawPointer?
    let done: ParallaxPurchasesDone

    func text(_ value: String) {
        DispatchQueue.main.async { value.withCString { done(context, $0, nil, nil) } }
    }

    func failure(_ name: String, _ words: String) {
        DispatchQueue.main.async { name.withCString { n in words.withCString { w in done(context, nil, n, w) } } }
    }

    func failure(_ error: Error) {
        let (name, words) = message(error)
        failure(name, words)
    }
}

private func json(_ value: Any) -> String {
    let data = (try? JSONSerialization.data(withJSONObject: value)) ?? Data("[]".utf8)
    return String(decoding: data, as: UTF8.self)
}

/// StoreKit's errors as this crate's names.
private func message(_ error: Error) -> (String, String) {
    let words = error.localizedDescription
    if let e = error as? StoreKitError {
        switch e {
        case .networkError: return ("network", words)
        case .notAvailableInStorefront: return ("no_such_product", words)
        default: return ("failed", words)
        }
    }
    if let e = error as? Product.PurchaseError {
        switch e {
        case .purchaseNotAllowed: return ("not_allowed", words)
        case .productUnavailable: return ("no_such_product", words)
        default: return ("failed", words)
        }
    }
    return ("failed", words)
}

enum Purchases {
    /// Entitlement streams of the app (main thread).
    static var event: ParallaxPurchasesEvent?
    /// Bumped by each change: only the latest answer reaches the app.
    static var generation = 0
    static var listener: Task<Void, Never>?

    /// The ids of the products the user owns: verified, not revoked.
    static func owned() async -> [String] {
        var ids = Set<String>()
        for await result in Transaction.currentEntitlements {
            if case .verified(let t) = result, t.revocationDate == nil {
                ids.insert(t.productID)
            }
        }
        return ids.sorted()
    }

    /// Listens to StoreKit's transactions for the rest of the run (main
    /// thread). Transactions left unfinished by an earlier run arrive first.
    static func listen() {
        guard listener == nil else { return }
        listener = Task.detached {
            for await result in Transaction.unfinished {
                if case .verified(let t) = result { await t.finish() }
            }
            changed()
            for await result in Transaction.updates {
                // An unverified transaction grants nothing: left unfinished.
                if case .verified(let t) = result { await t.finish() }
                changed()
            }
        }
    }

    /// Tells every watch what the user owns now.
    static func changed() {
        DispatchQueue.main.async {
            generation += 1
            let mine = generation
            Task.detached {
                let ids = json(await owned())
                DispatchQueue.main.async {
                    guard mine == generation else { return }
                    if let event = event { ids.withCString { event($0) } }
                }
            }
        }
    }
}

/// Shows StoreKit's sheet over the app's active scene or window.
@MainActor
private func buy(_ product: Product, _ options: Set<Product.PurchaseOption>) async throws -> Product.PurchaseResult {
    #if os(iOS) || os(tvOS) || os(visionOS)
    let scenes = UIApplication.shared.connectedScenes
    if let scene = scenes.first(where: { $0.activationState == .foregroundActive }) ?? scenes.first {
        return try await product.purchase(confirmIn: scene, options: options)
    }
    #if os(visionOS)
    throw StoreKitError.unknown
    #else
    return try await product.purchase(options: options)
    #endif
    #elseif os(macOS)
    if #available(macOS 15.2, *), let window = NSApp.keyWindow ?? NSApp.mainWindow ?? NSApp.windows.first {
        return try await product.purchase(confirmIn: window, options: options)
    }
    return try await product.purchase(options: options)
    #else
    return try await product.purchase(options: options)
    #endif
}

/// `products` (the argument: ids, one per line), `purchase` (the product id, then a line with an account token UUID or
/// nothing), `owned` and `restore`. `done` is called once, on the main thread.
@_cdecl("parallax_purchases_call")
public func parallaxPurchasesCall(
  _ name: UnsafePointer<CChar>,
  _ argument: UnsafePointer<CChar>?,
  _ context: UnsafeMutableRawPointer?,
  _ done: @escaping ParallaxPurchasesDone
) {
    let reply = Reply(context: context, done: done)
    let argument = argument.map { String(cString: $0) } ?? ""
    switch String(cString: name) {
    case "products": products(reply, argument.split(separator: "\n").map(String.init))
    case "purchase":
        let lines = argument.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        purchase(reply, lines[0], lines.count > 1 && !lines[1].isEmpty ? lines[1] : nil)
    case "owned": entitlements(reply, restore: false)
    case "restore": entitlements(reply, restore: true)
    default: reply.failure("failed", "unknown call")
    }
}

/// Starts the stream of changes to what is owned.
@_cdecl("parallax_purchases_watch")
public func parallaxPurchasesWatch(_ event: @escaping ParallaxPurchasesEvent) {
    DispatchQueue.main.async {
        Purchases.event = event
        Purchases.listen()
        Purchases.changed()
    }
}

/// What the person owns, after `AppStore.sync()` when `restore`.
private func entitlements(_ reply: Reply, restore: Bool) {
    Task.detached {
        if restore {
            do { try await AppStore.sync() } catch { return reply.failure(error) }
        }
        reply.text(json(await Purchases.owned()))
        Purchases.changed()
    }
}

private func products(_ reply: Reply, _ wanted: [String]) {
    Task.detached {
        do {
            let products = try await Product.products(for: wanted)
            let list: [[String: Any]] = products.map { p in
                [
                    "id": p.id,
                    "name": p.displayName,
                    "description": p.description,
                    "price": p.displayPrice,
                    "micros": NSDecimalNumber(decimal: p.price).multiplying(byPowerOf10: 6).int64Value,
                    "currency": p.priceFormatStyle.currencyCode,
                ]
            }
            reply.text(json(list))
        } catch {
            reply.failure(error)
        }
    }
}

private func purchase(_ reply: Reply, _ productID: String, _ account: String?) {
    Task { @MainActor in
        guard AppStore.canMakePayments else { return reply.failure("not_allowed", "this device may not make purchases") }
        var options = Set<Product.PurchaseOption>()
        if let account {
            guard let uuid = UUID(uuidString: account) else {
                return reply.failure("failed", "the account token \(account) is not a UUID")
            }
            options.insert(.appAccountToken(uuid))
        }
        do {
            guard let found = try await Product.products(for: [productID]).first else {
                return reply.failure("no_such_product", productID)
            }
            switch try await buy(found, options) {
            case .success(.verified(let transaction)):
                await transaction.finish()
                reply.text("purchased")
                Purchases.changed()
            case .success(.unverified(_, let error)):
                reply.failure("failed", "the App Store's transaction did not verify: \(error.localizedDescription)")
            case .pending:
                reply.text("pending")
            case .userCancelled:
                reply.text("cancelled")
            @unknown default:
                reply.failure("failed", "StoreKit answered a purchase result this crate does not know")
            }
        } catch {
            reply.failure(error)
        }
    }
}
