# parallax-passkeys

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Passkeys in a Parallax app, with the OS's own sheet. In and out is WebAuthn's standard JSON, what every server library
speaks.

```rust
use parallax_passkeys::{Error, sign_in_with_passkey};

// In a button's on_click, with the options your server sent:
let answer = sign_in_with_passkey(&options_json, window, cx);
cx.spawn(async move |this, cx| {
    let result = answer.await;
    this.update(cx, |this, cx| match result {
        Ok(response_json) => this.send_to_server(response_json, cx), // it checks the answer
        Err(Error::CancelledByPerson) => {}
        Err(error) => this.show_error(error.to_string(), cx),
    })
})
.detach();
```

`create_passkey` is the same with the server's creation options, and `passkeys_are_supported(cx)` says whether to offer
either. iOS, macOS, Android, the web and Windows; on Linux every call answers `NotSupportedOnThisTarget`.

Your domain must name the app, and on Apple's systems the app the domain: what to serve, the entitlement and each
target's limits are in [docs/passkeys.md](https://github.com/xuckless/parallax/blob/main/docs/passkeys.md).

## Compatibility

| parallax-passkeys | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
