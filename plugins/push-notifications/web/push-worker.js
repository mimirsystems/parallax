// Ported from Prism's crates/prism-web/src/sw.js (the `push` and `notificationclick` handlers, `pages`, `inMount`,
// `destination`) @ d8dad48. Copyright (c) 2026 Prism contributors. MIT, see LICENSE-PRISM.
// Dropped: the click that opened a new window telling it (`prismReady`), which needs Prism's socket. Changed: the message to
// pages is `{ parallaxPush: payload }`, which parallax-push-notifications reads.

// parallax-push-notifications' service worker: serve this file from your app's own origin (WEB_PUSH_WORKER is its text), at a
// path whose scope covers the app. It shows each Web Push message as a notification while no page of the app is visible
// (browsers insist on one for every push), tells the app's open pages, and focuses or opens the app when one is clicked.
// Payloads are the JSON the app's server sends: title, subtitle, body, link, id, data, silent.
const SCOPE = new URL(self.registration.scope);
const BASE = SCOPE.pathname.replace(/\/$/, "");

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

// Inside the app's mount: same origin, `<base>` or under `<base>/` (never a sibling such as `<base>le/`).
const inMount = (href) => {
  try {
    const url = new URL(href, SCOPE);
    return url.origin === SCOPE.origin && (url.pathname === BASE || url.pathname.startsWith(`${BASE}/`));
  } catch {
    return false;
  }
};

// The app's open pages: windows this worker controls, inside the mount.
const pages = async () => (await self.clients.matchAll({ type: "window" })).filter((c) => inMount(c.url));

// Where a click opens: the push's link under the mount, else the app's start.
const destination = (link) => {
  if (typeof link === "string" && link.startsWith("/")) {
    try {
      const url = new URL(BASE + link, SCOPE);
      if (inMount(url.href)) return url.href;
    } catch {
      // Not a URL: the start.
    }
  }
  return SCOPE.href;
};

self.addEventListener("push", (event) => {
  let payload = {};
  try {
    payload = event.data ? event.data.json() : {};
  } catch {
    payload = { body: event.data ? event.data.text() : "" };
  }
  event.waitUntil((async () => {
    const open = await pages();
    for (const c of open) c.postMessage({ parallaxPush: payload });
    if (open.some((c) => c.visibilityState === "visible")) return;
    const title = payload.title || (payload.silent ? self.registration.scope : "");
    const body = [payload.subtitle, payload.body].filter(Boolean).join("\n");
    await self.registration.showNotification(title || body || " ", {
      body: title ? body : "",
      tag: payload.id || undefined,
      data: payload,
      silent: !!payload.silent,
    });
  })());
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const payload = event.notification.data || {};
  event.waitUntil((async () => {
    const [page] = await pages();
    if (page) return page.focus();
    await self.clients.openWindow(destination(payload.link));
  })());
});
