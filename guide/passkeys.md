# Passkeys: signing in without a password

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** one call shows the phone's or computer's own "use your face to sign in" sheet, and gives you an answer to
send to your server. No password is typed, stored or stolen.

## The story

Everyone has the same password in nine places and a sticky note for the tenth. When one of those nine gets broken into,
all of them are open. That isn't the person's fault: we keep asking them to do something people are bad at.

A passkey turns it around. Their phone makes a key that fits only your site and keeps it. To sign in, they look at the
phone or touch it, and it proves it has the key without ever showing it to anyone. There is nothing to remember, nothing
to type into a fake page, and nothing in your database worth stealing.

The sheet that asks has to be the system's own, because only the system can be trusted with the key. Each one has its own
way of opening it. Parallax gives you one call for all of them.

## Who does what

| Your server | Your app | The system |
|---|---|---|
| makes a question (the *options*) | passes it on | shows the sheet, checks the face, finger or PIN |
| checks the answer and signs the person in | sends the answer back | keeps the key, and answers |

The question and the answer are WebAuthn's standard JSON, so any server library for passkeys will do (webauthn-rs,
SimpleWebAuthn, …). You never look inside them.

## Use it

```toml
parallax-passkeys = "0.10"
```

```rust
use parallax_passkeys::{Error, passkeys_are_supported, sign_in_with_passkey};

// In a button's on_click, with the options your server sent:
let answer = sign_in_with_passkey(&options_json, window, cx);
cx.spawn(async move |this, cx| {
    let result = answer.await;
    this.update(cx, |this, cx| match result {
        Ok(response_json) => this.send_to_server(response_json, cx),      // it decides who this is
        Err(Error::CancelledByPerson) => {}                               // they changed their mind: say nothing
        Err(error) => this.show_error(error.to_string(), cx),
    })
})
.detach();
```

`create_passkey(..)` is the same call for a new passkey, with the server's creation options. Show the button only when
`passkeys_are_supported(cx)` is true, and keep another way to sign in for when it isn't.

## Tell the system your site and app belong together

Otherwise any app could ask for anyone's passkey. Until this is right the answer is `AppNotLinkedToDomain`.

| On | Your site serves | Your app has |
|---|---|---|
| iOS, macOS | `/.well-known/apple-app-site-association` | the `webcredentials:your.site` entitlement |
| Android | `/.well-known/assetlinks.json` | nothing more |
| Web | nothing | a page on that site, over https (or localhost) |
| Windows | nothing | nothing |

The files to copy, and how to sign with the entitlement: [docs/passkeys.md](../docs/passkeys.md#the-domain).

## Good to know

- **Call it from a click, tap or key press.** Browsers refuse it anywhere else.
- **Linux has no passkeys yet**: every call answers `NotSupportedOnThisTarget`.
- **`cargo parallax` can't add Apple's entitlement yet**, so on iOS and macOS you sign the app again by hand.
- **New in 0.9, and not yet tried against a real website's server.** Try it with yours before you rely on it.

Reference: [docs/passkeys.md](../docs/passkeys.md), [docs.rs/parallax-passkeys](https://docs.rs/parallax-passkeys).

Next: [Native islands](native-islands.md). Up: [Which way round?](which-way-round.md).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
