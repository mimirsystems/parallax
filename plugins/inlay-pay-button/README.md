# parallax-inlay-pay-button

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Apple Pay and Google Pay buttons in a Parallax app. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-pay-button = "0.10"
```

```rust
use parallax_inlay::Inlay;
use parallax_inlay_pay_button::{PayButton, PayButtonInlayExt as _, PayButtonText, PaymentCardNetwork, PaymentLineItem,
    PaymentRequest};

let request = PaymentRequest::new("merchant.com.example", "Example Coffee", "EUR", "PT",
    [PaymentLineItem::new("Example Coffee", "3.50")], [PaymentCardNetwork::Visa, PaymentCardNetwork::Mastercard]);
Inlay::new("pay", PayButton::new(request).button_text(PayButtonText::Buy))
    .placeholder("Card payment") // Windows, Linux and the web have no such button
    .on_payment_authorized(cx.listener(|this, token: &SharedString, _, cx| {
        this.charge_on_our_server(token.clone(), cx); // then send the inlay `FinishPayment`
    }))
```

Apple Pay needs the app's own merchant ID: the `com.apple.developer.in-app-payments` entitlement, with that ID, in the
app's provisioning profile (on macOS too, where a build without it says `wallet_unavailable`). The last item of a
request is the total, and Apple's sheet shows `merchant_name` as its label.

Google Pay needs `google_pay_gateway_parameters_json`, the parameters the app's payment provider gives out
(`{"gateway": "…", "gatewayMerchantId": "…"}`), and, outside Google's test environment (`google_pay_test_environment`), the merchant ID Google gives an approved app.

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-pay-button | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
