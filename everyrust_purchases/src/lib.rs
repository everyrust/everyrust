//! Sells digital goods in the app, with the store of the platform, as a plugin of Everyrust:
//! `StoreKit` on iOS, and Google Play Billing on Android.
//!
//! The app loads its products, shows their prices as the store writes them, and buys one. The
//! sheet that asks the user to pay is the system's. The
//! [README](https://github.com/everyrust/everyrust/tree/main/everyrust_purchases) says how to set
//! up the products in App Store Connect and the Play Console, and how to try them. In tests of your
//! app, [`PluginOperation::read`] gives you what it asked for:
//!
//! ```
//! # use everyrust_core::Command;
//! # use everyrust_ui::prelude::*;
//! # use everyrust_ui::plugin::PluginError;
//! use everyrust_purchases::{BuyProduct, Bought};
//!
//! enum Event {
//!     Bought(Result<Bought, PluginError>),
//! }
//!
//! let mut command: Command<UiEffect, Event> =
//!     BuyProduct::new("pro_monthly").request().then_send(Event::Bought);
//! let request = command.effects().find_map(UiEffect::into_plugin).unwrap();
//! assert_eq!(request.operation.read(), Some(BuyProduct::new("pro_monthly")));
//! ```
//!
//! Browsers have no store, so each call answers [`PluginError::Unavailable`] there. A web app takes
//! payments with a payment service on its server.
//!
//! [`PluginOperation::read`]: everyrust_ui::plugin::PluginOperation::read

use std::future::Future;

use everyrust_core::{Request, command::RequestBuilder};
use everyrust_ui::plugin::{self, Call, PluginError, PluginOperation};
use serde::{Deserialize, Serialize};

/// Loads products from the store by their ids, to show them with their prices:
/// `LoadProducts::new(["coins_100", "pro_monthly"]).request().then_send(Event::Loaded)`.
///
/// The answer has only the products that the store knows, and that are ready for sale. A missing
/// one is often a product that is not set up yet, or a wrong id.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct LoadProducts {
    ids: Vec<String>,
}

impl LoadProducts {
    /// The ids of the products, as in App Store Connect and the Play Console. Give each product the
    /// same id in both stores.
    pub fn new(ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            ids: ids.into_iter().map(Into::into).collect(),
        }
    }

    #[must_use]
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<Product>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for LoadProducts {
    const NAME: &'static str = "everyrust_purchases.products";
    type Output = Vec<Product>;
}

/// A product of the store, as [`LoadProducts`] gives it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Product {
    id: String,
    title: String,
    description: String,
    price: String,
    period: Option<String>,
}

impl Product {
    /// For the tests of an app. In the app, a product comes from [`LoadProducts`].
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        price: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            price: price.into(),
            period: None,
        }
    }

    /// The same for a subscription, with its [`period`](Self::period), such as `"P1M"`.
    #[must_use]
    pub fn every(mut self, period: impl Into<String>) -> Self {
        self.period = Some(period.into());
        self
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The name, in the language of the store.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The price as the store writes it for the user, such as `"4,99 €"`, with the currency of the
    /// user's country. Show it as it is. The user pays this, so don't compute or write a price
    /// yourself.
    ///
    /// For a subscription, it is the price of each [`period`](Self::period), and not of a free
    /// trial or an offer.
    #[must_use]
    pub fn price(&self) -> &str {
        &self.price
    }

    /// For a subscription that renews by itself, how long each period is, as in ISO 8601:
    /// `"P1W"` for a week, `"P1M"` for a month, `"P3M"` for three months, and `"P1Y"` for a year.
    /// `None` for a product that the user buys once.
    #[must_use]
    pub fn period(&self) -> Option<&str> {
        self.period.as_deref()
    }
}

/// Shows the system's sheet to buy a product:
/// `BuyProduct::new("pro_monthly").request().then_send(Event::Bought)`.
///
/// The answer is
///
/// - [`Bought::Purchased`] when it is paid. Give the user what they bought, and then say
///   [`FinishPurchase`].
/// - [`Bought::Pending`] when it waits for something, such as a parent who has to agree, or a
///   payment in cash. It comes from [`PurchaseUpdates`] later, if it is paid.
/// - [`Bought::Cancelled`] when the user closed the sheet.
/// - [`PluginError::Denied`] if the user may not buy in apps, such as because of Screen Time.
/// - [`PluginError::Unavailable`] if the device has no store: an Android phone without Google Play,
///   or a browser.
/// - [`PluginError::Failed`] if the store does not know the product, or has no connection.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct BuyProduct {
    id: String,
}

impl BuyProduct {
    /// The id of the product, as in [`LoadProducts`]. Load the products first, and show their
    /// prices, before the user can buy one.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Bought, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for BuyProduct {
    const NAME: &'static str = "everyrust_purchases.buy";
    type Output = Bought;
}

/// How [`BuyProduct`] ended.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "state", content = "purchase", rename_all = "snake_case")]
pub enum Bought {
    /// It is paid. Give the user what they bought, and then say [`FinishPurchase`].
    Purchased(Purchase),
    /// It waits for something, such as a parent who has to agree. Don't give it yet.
    /// [`PurchaseUpdates`] brings it when it is paid.
    Pending,
    /// The user closed the sheet. Say nothing about it.
    Cancelled,
}

/// Something that the user bought.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Purchase {
    product_id: String,
    id: String,
    quantity: u32,
    finished: bool,
    proof: Proof,
}

impl Purchase {
    /// For the tests of an app. In the app, a purchase comes from the store.
    pub fn new(product_id: impl Into<String>, id: impl Into<String>, proof: Proof) -> Self {
        Self {
            product_id: product_id.into(),
            id: id.into(),
            quantity: 1,
            finished: false,
            proof,
        }
    }

    /// The same, after [`FinishPurchase`].
    #[must_use]
    pub const fn finished(mut self) -> Self {
        self.finished = true;
        self
    }

    /// The id of the [`Product`].
    #[must_use]
    pub fn product_id(&self) -> &str {
        &self.product_id
    }

    /// The id of this purchase in the store: the transaction id on iOS, and the order id on
    /// Android. For a subscription, each renewal has a new one.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// How many the user bought, usually 1.
    #[must_use]
    pub const fn quantity(&self) -> u32 {
        self.quantity
    }

    /// Whether the app said [`FinishPurchase`] for it. If not, give the user what they bought,
    /// and say it.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// What your server checks with Apple or Google, before it gives the user something that
    /// matters, such as an account with more features.
    #[must_use]
    pub const fn proof(&self) -> &Proof {
        &self.proof
    }
}

/// What your server checks with the store, to know that a [`Purchase`] is real. As JSON, it is
/// `{"store":"apple","jws":"…"}` or `{"store":"google","token":"…","order_id":"GPA.…"}`.
///
/// The app can't prove a purchase to itself on a device that the user controls. The
/// [README](https://github.com/everyrust/everyrust/tree/main/everyrust_purchases#check-a-purchase-on-your-server)
/// says what your server does with it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "store", rename_all = "lowercase")]
pub enum Proof {
    /// The App Store, for iOS.
    Apple {
        /// The transaction, signed by Apple, as a JSON Web Signature.
        jws: String,
    },
    /// Google Play, for Android.
    Google {
        /// The purchase token, for the Google Play Developer API.
        token: String,
        /// The order id, such as `GPA.1234-5678-9012-34567`. A purchase with a promo code has
        /// none.
        order_id: Option<String>,
    },
}

/// Says that the app gave the user what they bought.
///
/// `FinishPurchase::new(&purchase).request().then_send(Event::Finished)`, or
/// [`FinishPurchase::consume`] for a product that the user can buy again, such as coins.
///
/// Say it after the app has saved what the user got, or after your server has checked it. Until
/// then, [`PurchaseUpdates`] gives the purchase again after each start of the app. **Google Play
/// gives the money back after three days** if the app has not said it.
///
/// It does nothing for a purchase that is finished already.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct FinishPurchase {
    id: String,
    token: Option<String>,
    consume: bool,
}

impl FinishPurchase {
    /// For something that the user keeps: a product bought once, such as "Pro", or a subscription.
    #[must_use]
    pub fn new(purchase: &Purchase) -> Self {
        Self::of(purchase, false)
    }

    /// For something that the user uses up, and can buy again, such as coins. After this, the
    /// purchase is not in [`Entitlements`] any more, so save what the user got first.
    #[must_use]
    pub fn consume(purchase: &Purchase) -> Self {
        Self::of(purchase, true)
    }

    fn of(purchase: &Purchase, consume: bool) -> Self {
        Self {
            id: purchase.id.clone(),
            token: match &purchase.proof {
                Proof::Google { token, .. } => Some(token.clone()),
                Proof::Apple { .. } => None,
            },
            consume,
        }
    }

    /// The [`Purchase::id`].
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub const fn is_consume(&self) -> bool {
        self.consume
    }

    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<(), PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for FinishPurchase {
    const NAME: &'static str = "everyrust_purchases.finish";
    type Output = ();
}

/// What the user owns now: `Entitlements {}.request().then_send(Event::Owned)`.
///
/// These are the products bought once, the subscriptions that are active, and the consumable
/// products that are not finished yet. A subscription that ended, a refund, and a consumable
/// product after [`FinishPurchase::consume`] are not in it. Ask at each start of the app, and when
/// it comes back to the foreground, because the user can buy or cancel in the settings of the
/// store, also on another device.
///
/// It asks the user nothing. To bring purchases from another device, there is
/// [`RestorePurchases`].
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entitlements {}

impl Entitlements {
    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<Purchase>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for Entitlements {
    const NAME: &'static str = "everyrust_purchases.entitlements";
    type Output = Vec<Purchase>;
}

/// The same as [`Entitlements`], after asking the store for the newest state.
///
/// This is for a button "Restore purchases", which Apple wants in an app that sells products the
/// user keeps: `RestorePurchases {}.request().then_send(Event::Owned)`.
///
/// iOS can ask the user to sign in to the App Store for it, so do it only when the user presses
/// the button. On Android, it is the same as [`Entitlements`].
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestorePurchases {}

impl RestorePurchases {
    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<Purchase>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for RestorePurchases {
    const NAME: &'static str = "everyrust_purchases.restore";
    type Output = Vec<Purchase>;
}

/// Waits for purchases that the store completes outside of [`BuyProduct`]:
/// `PurchaseUpdates {}.request().then_send(Event::Updated)`.
///
/// These are a [`Bought::Pending`] that is paid now, a purchase that a parent agreed to, a promo
/// code that the user redeemed in the store, on iOS the renewal of a subscription, and each
/// purchase that is not finished yet, once after the start of the app, such as one that was paid
/// while the app was closed.
///
/// The answer comes when there is at least one, which can be much later. **Ask again after each
/// answer,** so that the next one comes too, and ask the first time at the start of the app. A
/// purchase that comes while the app does not wait waits for it. Give the user what they bought,
/// and say [`FinishPurchase`] for each.
///
/// The answer can be empty. Ask again then too, but not after an error.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurchaseUpdates {}

impl PurchaseUpdates {
    /// Ask the platform to do it.
    #[must_use]
    pub fn request<Effect, Event>(
        self,
    ) -> RequestBuilder<Effect, Event, impl Future<Output = Result<Vec<Purchase>, PluginError>>>
    where
        Effect: Send + From<Request<PluginOperation>> + 'static,
        Event: Send + 'static,
    {
        plugin::request(self)
    }
}

impl Call for PurchaseUpdates {
    const NAME: &'static str = "everyrust_purchases.updates";
    type Output = Vec<Purchase>;
}

#[cfg(test)]
mod tests {
    use serde_json::{from_str, json, to_value};

    use super::*;

    #[test]
    fn swift_and_kotlin_write_these() {
        assert_eq!(
            from_str::<Vec<Product>>(
                r#"[{"id":"coins","title":"Coins","description":"100","price":"0,99 €","period":null},
                    {"id":"pro","title":"Pro","description":"All","price":"$4.99","period":"P1M"}]"#
            )
            .unwrap(),
            [
                Product::new("coins", "Coins", "100", "0,99 €"),
                Product::new("pro", "Pro", "All", "$4.99").every("P1M"),
            ]
        );
        let apple = Purchase::new(
            "pro",
            "2000",
            Proof::Apple {
                jws: "e.y.J".into(),
            },
        );
        let purchase = r#"{"product_id":"pro","id":"2000","quantity":1,"finished":false,
            "proof":{"store":"apple","jws":"e.y.J"}}"#;
        assert_eq!(from_str::<Purchase>(purchase).unwrap(), apple);
        // Swift leaves out a field that is nil, and Kotlin one that has its default.
        assert_eq!(
            from_str::<Bought>(&format!(r#"{{"state":"purchased","purchase":{purchase}}}"#))
                .unwrap(),
            Bought::Purchased(apple)
        );
        assert_eq!(
            from_str::<Bought>(r#"{"state":"pending"}"#).unwrap(),
            Bought::Pending
        );
        assert_eq!(
            from_str::<Bought>(r#"{"state":"cancelled"}"#).unwrap(),
            Bought::Cancelled
        );
        assert_eq!(
            from_str::<Proof>(r#"{"store":"google","token":"tok","order_id":null}"#).unwrap(),
            Proof::Google {
                token: "tok".into(),
                order_id: None
            }
        );
    }

    #[test]
    fn finish_has_what_each_store_needs() {
        let google = Purchase::new(
            "coins",
            "GPA.1",
            Proof::Google {
                token: "tok".into(),
                order_id: Some("GPA.1".into()),
            },
        );
        assert_eq!(
            to_value(FinishPurchase::consume(&google)).unwrap(),
            json!({"id": "GPA.1", "token": "tok", "consume": true})
        );
        let apple = Purchase::new("pro", "2000", Proof::Apple { jws: "j".into() });
        assert_eq!(
            to_value(FinishPurchase::new(&apple)).unwrap(),
            json!({"id": "2000", "token": null, "consume": false})
        );
    }
}
