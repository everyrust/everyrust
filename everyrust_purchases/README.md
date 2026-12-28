# Everyrust Purchases

A plugin to sell digital goods in the app, such as coins, "Pro" or a subscription, with the store of
the platform. The sheet that asks the user to pay is the system's, and the store takes the money.

| | iOS | Android | Browser |
| --- | --- | --- | --- |
| Uses | StoreKit 2 | Google Play Billing 9 | Nothing: `PluginError::Unavailable` |
| The sheet to pay | The App Store's | Google Play's | |

```rust,ignore
use everyrust_purchases::{
    Bought, BuyProduct, Entitlements, FinishPurchase, LoadProducts, PurchaseUpdates,
};

// In `update`, at each start of the app:
Event::Started => return LoadProducts::new(["coins_100", "pro", "pro_monthly"])
    .request()
    .then_send(Event::Loaded)
    .and(Entitlements {}.request().then_send(Event::Owned))
    .and(PurchaseUpdates {}.request().then_send(Event::Updated)),

// Show each product with `product.title()` and `product.price()`, and a button:
Event::BuyPressed(id) => return BuyProduct::new(id).request().then_send(Event::Bought),

Event::Bought(Ok(Bought::Purchased(purchase))) => return give(model, purchase),
Event::Bought(Ok(Bought::Pending)) => model.waiting = true,
Event::Bought(Ok(Bought::Cancelled)) => {}
// Ask again after each answer, so that the next one comes too.
Event::Updated(Ok(purchases)) => {
    let given = Command::all(purchases.into_iter().map(|purchase| give(model, purchase)));
    return given.and(PurchaseUpdates {}.request().then_send(Event::Updated));
}

/// Save what the user got, and then tell the store.
fn give(model: &mut Model, purchase: Purchase) -> Command<UiEffect, Event> {
    if purchase.product_id() == "coins_100" {
        model.coins += 100 * purchase.quantity();
        // Save the coins before this line.
        FinishPurchase::consume(&purchase).request().then_send(Event::Finished)
    } else {
        model.pro = true;
        FinishPurchase::new(&purchase).request().then_send(Event::Finished)
    }
}
```

## The calls

| | What it does | The answer |
| --- | --- | --- |
| `LoadProducts` | Loads products by their ids | The products that the store knows, with their prices |
| `BuyProduct` | Shows the sheet to buy one | `Purchased`, `Pending` or `Cancelled` |
| `FinishPurchase` | Says that the app gave the user what they bought | Nothing |
| `Entitlements` | What the user owns now | The purchases |
| `RestorePurchases` | The same, after asking the store, for a button "Restore purchases" | The purchases |
| `PurchaseUpdates` | Waits for purchases that complete outside of `BuyProduct` | The purchases |

### Three kinds of products

- **Consumable,** such as coins: the user uses them up and can buy them again. Say
  `FinishPurchase::consume` after the app saved them.
- **Non-consumable,** such as "Pro": the user buys it once and keeps it, also on a new device. Say
  `FinishPurchase::new`.
- **Subscription,** such as "Pro, each month": it renews by itself until the user cancels it. Say
  `FinishPurchase::new`. `Product::period` says how long a period is, such as `"P1M"`.

Each store knows the kind from its own settings, and the app says it with the two ways of
`FinishPurchase`. Give each product the same id in both stores, so that the Rust code is the same.

## What to know

- **Show the price as it is.** `Product::price` is the text of the store, such as `"4,99 €"`, in the
  currency and the way of writing of the user's country. Never compute or write a price yourself.
- **Finish each purchase,** after the app saved what the user got. Until then, `PurchaseUpdates`
  gives it again after each start of the app, so nothing is lost if the app stops in between.
  **Google Play gives the money back after three days** if the app has not finished a purchase.
- **Don't give a purchase twice.** A consumable one can come from `BuyProduct` and again from
  `PurchaseUpdates`, if the app stopped before it finished it. Save the `Purchase::id` of each one
  that you gave, and skip one that you know.
- **Ask for `PurchaseUpdates` at the start of the app, and again after each answer.** It brings a
  pending purchase that is paid now, one that a parent agreed to with Ask to Buy, a promo code
  that the user redeemed in the store, the renewal of a subscription on iOS, and the purchases
  that are not finished yet. The answer can come much later. Don't ask again after an error, such
  as in a browser.
- **Pending:** a parent who has to agree, or a payment in cash in some countries, can take days.
  Say that it waits, and give nothing yet. iOS and Google Play tell the user when it is done.
- **Ask for `Entitlements` at each start of the app, and when it comes back to the foreground.**
  The user can cancel a subscription in the settings of the store, get a refund, or buy on another
  device. A subscription that ended or a refund is not in the answer any more.
  `Purchase::is_finished` says if the app still has to give it.
- **A button "Restore purchases":** Apple wants it in an app that sells non-consumable products or
  subscriptions. Give it `RestorePurchases`. iOS can ask the user to sign in to the App Store for
  it, so do it only when the user presses the button. On Android, it is the same as
  `Entitlements`.
- **Errors:** `PluginError::Denied` if the user may not buy in apps, such as because of Screen
  Time on iOS. `PluginError::Unavailable` if the device has no store: an Android phone without
  Google Play, a Google Play without an account, or a browser.
- **Manage a subscription:** the store has a page for it, where the user can cancel or change the
  plan. Open it with `OpenLink` of [`everyrust_share`](../everyrust_share): on iOS
  `https://apps.apple.com/account/subscriptions`, and on Android
  `https://play.google.com/store/account/subscriptions?sku=pro_monthly&package=com.example.app`.
- **Only digital goods.** Apple and Google want their stores for what the user gets in the app.
  Real goods and services, such as tea or a taxi, are paid in another way, and not with this
  plugin.

### Browsers

There is no store in a browser, so each call answers `PluginError::Unavailable`. A web app takes
payments with a payment service, such as Stripe or Paddle, on its server, which then tells the app
what the user owns. That is not a part of Everyrust. A page of the payment service can open in
[`everyrust_web_view`](../everyrust_web_view) or as a link.

## Check a purchase on your server

The app can't prove to itself that a purchase is real, because the user controls the device. For
something that matters, such as an account with more features on your server, send the
`Purchase::proof` to your server, over `https`. As JSON it is `{"store":"apple","jws":"…"}` or
`{"store":"google","token":"…","order_id":"GPA.…"}`.

- **Apple:** `jws` is the transaction, signed by Apple. Check the signature and its chain of
  certificates up to the Apple Root CA G3, and the `bundleId`, `productId` and `environment` in it.
  The [App Store Server Library](https://developer.apple.com/documentation/appstoreserverapi/simplifying-your-implementation-by-using-the-app-store-server-library)
  of Apple does this, or asks the [App Store Server API](https://developer.apple.com/documentation/appstoreserverapi)
  for the transaction, with a key for in-app purchases from App Store Connect.
- **Google:** ask the [Google Play Developer API](https://developer.android.com/google/play/billing/security#verify)
  for the `token`, with `purchases.productsv2` for products and `purchases.subscriptionsv2` for
  subscriptions, and the package name of your app. It needs a service account that has access in
  the Play Console. Your server can then acknowledge or consume the purchase itself, instead of
  `FinishPurchase`.

For renewals, cancellations and refunds while the app is closed, the stores tell your server: App
Store Server Notifications, and the Real-time developer notifications of Google Play. Keep the keys
of both on the server only, and never in the app or in git.

## Set up App Store Connect

This needs a paid account of the Apple Developer Program.

1. In [App Store Connect](https://appstoreconnect.apple.com), under Business, accept the Paid
   Applications Agreement, and add your bank and taxes. Without it, the App Store has no products
   for the app.
2. In your app, under Monetization, add each product. Choose "In-App Purchases" for consumable and
   non-consumable ones, and "Subscriptions" for subscriptions, which are in a group. Give each one
   its id, such as `pro_monthly`, a price, a name and a description in each language, and a
   screenshot for the review.
3. The first products go to the review together with a version of the app.

The app needs nothing in `apple/project.yml`: each app may sell in the App Store.

### Try it without App Store Connect

Xcode can sell from a file, without an account and without a network, on the simulator and on a
device that Xcode starts.

1. In Xcode, choose File, New, File, and "StoreKit Configuration File". Save it as
   `App/Products.storekit`. Add the products with the same ids, or choose to sync it with App
   Store Connect.
2. Let the scheme use it. In `apple/project.yml`, and then run `xcodegen`:

   ```yaml
   schemes:
     MyApp:
       build:
         targets:
           MyApp: all
       run:
         config: Debug
         storeKitConfiguration: App/Products.storekit
   ```

3. In Xcode, Debug, StoreKit, Manage Transactions shows each purchase. There you can refund one,
   agree to an Ask to Buy, and let subscriptions renew faster. The sheet says "[Environment: Xcode]".

### Try it with the sandbox

The sandbox is the App Store with accounts that pay nothing.

1. In App Store Connect, under Users and Access, Sandbox, add a test account. It needs an email
   address that is no Apple Account yet.
2. On the iPhone, in Settings, App Store, sign in to "Sandbox Account" at the bottom.
3. Start the app from Xcode without the StoreKit file. Builds from TestFlight use the sandbox by
   themselves. A subscription renews every few minutes there.

## Set up the Play Console

1. In the [Play Console](https://play.google.com/console), set up a payments profile, under
   Settings, Payments profile.
2. Upload a build of the app with this plugin to a track, such as "Internal testing". Google Play
   lets you add products only after that.
3. Under Monetize with Play, Products, add each product. One-time products are consumable and
   non-consumable ones, and subscriptions have a base plan, such as each month. Give each one the
   same id as in App Store Connect, a price, a name and a description, and activate it.

`LoadProducts` gives the base plan of a subscription, and its price after a free trial or an offer.
Give each subscription product one base plan, and make each length of a period a product of its
own, as in App Store Connect.

### Try it with license testers

License testers buy with test cards, and pay nothing.

1. In the Play Console, under Settings, License testing, add the Google accounts of the testers.
2. Add them to the track too, and let them install the app from Google Play once, from the link of
   the track. A build from Android Studio needs the same `applicationId`. If the sheet says that
   the app is not set up for billing, install the build of the track.
3. The sheet of Google Play then offers test cards: "Test card, always approves", "Test card,
   always declines", and "Slow test card", which approves or declines after a few minutes. The slow
   one gives `Bought::Pending`, and the purchase comes in `PurchaseUpdates` later.

A test subscription renews every few minutes, and ends after six renewals.

## Not yet

- **Offers and promo codes in the app.** A code redeemed in the store comes as a purchase already.
  iOS has its own sheet to redeem a code, and Google Play a link.
- **Changing to another subscription,** such as from each month to each year. On iOS, the App
  Store does it for subscriptions of the same group. Google Play needs more in the plugin.
- **Free trials and offers** for subscriptions: `LoadProducts` gives only the normal price.
- **Family Sharing** of iOS. A shared purchase comes as any other.
- **Refunds in the app.** iOS has a sheet for it, and Google Play doesn't.
- **An account of the user** with each purchase, to find it on your server: Apple's
  `appAccountToken` and Google's `obfuscatedAccountId`.
- **The views of StoreKit,** such as `SubscriptionStoreView`, which draw a whole page of products.
  Android has no such page.

## Add it to an app

Follow the [steps for a plugin](../everyrust_share/README.md#add-it-to-an-app), with these names:

| Where | What |
| --- | --- |
| `Cargo.toml` | `everyrust_purchases` |
| `apple/project.yml` | `EveryrustPurchases`, in `swift/EveryrustPurchases` |
| `AppMain.swift` | `import EveryrustPurchases`, `PurchasesPlugin()` |
| Gradle | `:everyrust-purchases`, in `android/everyrust-purchases` |
| `MainActivity.kt` | `import com.everyrust.purchases.PurchasesPlugin`, `PurchasesPlugin()` |

The plugin starts to listen to the App Store when the app starts, as Apple wants. On Android, it
connects to Google Play at the first call.
