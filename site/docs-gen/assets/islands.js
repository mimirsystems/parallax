// <parallax-island demo="id">: a live Parallax demo (a guide-demos id) anywhere in a page. Each island is its own
// GPUI window on its own canvas; one wasm app serves them all. The API is stable; other pages use it
// (docs/web-islands.md):
//
//   <script type="module" src="/parallax/docs/islands.js"></script>
//   <parallax-island demo="slider" style="height:160px">optional poster</parallax-island>
//
// - demo: which demo; changing it switches the island's demo in place. Changing data-look or data-appearance mounts
//   it again too (the demo host reads them off the element).
// - pointer-input: who has the wheel and a finger's drags over the island (POINTER_INPUTS below). "shared-with-page"
//   (the default): the demo keeps what it uses (an inner list while it can still scroll that way, a vertical slider),
//   decided once per gesture; the page scrolls by the rest. "page-only": the page scrolls by all of them.
//   "island-only": the demo has them all. Taps, clicks and mouse drags are always the demo's. Read as each gesture
//   starts, so a change applies at once.
// - touch="demo": the old spelling of "island-only", for fingers: the demo keeps every touch. The wheel stays shared.
// - The page gives the island its size (reserve it: nothing shifts when it mounts), and `display: block` in its own
//   CSS, so the size holds before this script runs. Children are a poster, hidden once the island draws.
// - data-island is "waiting", "loading", "live" or "failed" (no WebGPU or WebGL2, or the demo would not start),
//   for CSS; "island-live" and "island-failed" events bubble from the element.
//
// The bundle (pkg/guide_demos.js next to this file) loads when the first island nears the viewport; each island
// mounts as it nears. Mounted islands out of view sleep: gpui_web draws them no frames until they return. A page
// holds at most `live` windows, ones still opening included: past it, the island out of view longest goes back to its
// poster ("waiting") and mounts again when it nears. The page sets both in its <head>:
//
//   <meta name="parallax-islands" content="margin=120px, live=8">
//
// - margin: how near the viewport an island mounts (default 120px: the first screen stays free of wasm).
// - live: the most windows at once (default 8; on WebGL2 each holds a context, and browsers allow few, Chromium 16).

const BUNDLE = new URL("./pkg/guide_demos.js", import.meta.url);
const SETTINGS = Object.fromEntries(
  (document.querySelector('meta[name="parallax-islands"]')?.content ?? "")
    .split(",")
    .map((pair) => pair.split("=").map((part) => part.trim()))
    .filter(([key, value]) => key && value),
);
// A page's numbers are the page's: a typo falls back to the default instead of making every island share one NaN.
const positiveInteger = (value, fallback, name) => {
  const number = Number(value);
  if (Number.isInteger(number) && number > 0) return number;
  console.warn(`Parallax islands: ${name}="${value}" is not a positive integer; using ${fallback}`);
  return fallback;
};
// rootMargin takes a length or a percentage; a wider unit would make the observer throw and take every island with it.
const CSS_LENGTH = /^-?(?:0|(?:\d+|\d*\.\d+)(?:px|%))$/;
const margin = SETTINGS.margin ?? "120px";
if (!CSS_LENGTH.test(margin)) {
  console.warn(`Parallax islands: margin="${margin}" is not a px or % length; using 120px`);
}
const NEAR = `${CSS_LENGTH.test(margin) ? margin : "120px"} 0px`;
const LIVE = positiveInteger(SETTINGS.live ?? 8, 8, "live");

// pointer-input → the drags the browser may take at all (it reads this as the finger goes down; of those it may take,
// gpui_web keeps the ones the demo uses, gestures_shared_with_page.rs). The same names as its data-gpui-pointer-input.
const POINTER_INPUTS = {
  "page-only": "pan-x pan-y pinch-zoom",
  "shared-with-page": "pan-y pinch-zoom",
  "island-only": "none",
};
const DEFAULT_POINTER_INPUT = "shared-with-page";

// Shared by every island: the canvas fills its island; a GPUI canvas waiting in <body> for its island stays off
// screen.
const STYLE = `
parallax-island { display: block; position: relative; overflow: hidden; }
parallax-island > canvas { position: absolute; inset: 0; }
${Object.entries(POINTER_INPUTS)
  .map(([input, action]) => `parallax-island[data-gpui-pointer-input="${input}"] > canvas { touch-action: ${action} !important; }`)
  .join("\n")}
parallax-island[touch="demo"]:not([pointer-input]) > canvas { touch-action: none !important; }
body > canvas[data-gpui-window] { position: fixed !important; left: -10000px; top: 0; width: 320px !important; height: 160px !important; }
`;

// An island's life: state × event → [next state, action]. An event a state has no row for changes nothing. To add
// a case, add its row. "new" is before the first connect, "gone" while out of the document.
const STEPS = {
  new: { connect: ["waiting", "watch"] },
  waiting: { near: ["loading", "mount"], disconnect: ["gone", "unmount"] },
  loading: {
    mounted: ["live", "unveil"],
    failed: ["failed", "release"],
    demo: ["loading", "mount"],
    evict: ["waiting", "evict"],
    disconnect: ["gone", "unmount"],
  },
  live: { demo: ["loading", "mount"], evict: ["waiting", "evict"], disconnect: ["gone", "unmount"] },
  failed: { demo: ["loading", "mount"], disconnect: ["gone", "unmount"] },
  gone: { connect: ["waiting", "watch"] },
};
const step = (state, event) => STEPS[state][event] ?? [state, "none"];

// The states that hold a window (still opening, or shown).
const SHOWING = new Set(["loading", "live"]);

// The DOM event an island fires on entering a state. Add a row to announce another.
const EVENTS = { live: "island-live", failed: "island-failed" };

const states = new WeakMap(); // Island → its state.
const windows = new Set(); // Islands holding a window (mounting or mounted).
const lastSeen = new Map(); // Island holding a window → when it was last within `margin` of the view (Infinity while it is).
const posters = new WeakMap(); // Island → the poster wrapping its children, made at its first connect.
// Island → its latest mount. An async mount whose number is no longer this one is stale: a demo switch, an eviction or
// a disconnect superseded it, so it must not settle the island's state or leave a window behind.
const mountTokens = new WeakMap();
const beginMount = (island) => {
  const token = (mountTokens.get(island) ?? 0) + 1;
  mountTokens.set(island, token);
  return token;
};
const isCurrentMount = (island, token) => mountTokens.get(island) === token;
let bundle = null; // Promise of the module, once loading started.
const load = () =>
  (bundle ??= import(BUNDLE.href).then(async (module) => {
    await module.default();
    return module;
  }));

// What each action does to an island.
const ACTIONS = {
  none: () => {},
  watch: (island) => near.observe(island),
  mount: async (island) => {
    const token = beginMount(island);
    makeRoom(island);
    windows.add(island);
    seen.observe(island);
    let module;
    try {
      if (!("gpu" in navigator || typeof WebGL2RenderingContext !== "undefined")) {
        throw new Error("this browser has neither WebGPU nor WebGL2");
      }
      module = await load();
      if (!isCurrentMount(island, token)) return;
      await module.mount(island.getAttribute("demo"), island);
      if (!isCurrentMount(island, token)) {
        // Released while its window opened: close it. Superseded by another mount: that one owns the island.
        if (!windows.has(island)) module.unmount(island);
        return;
      }
      send(island, "mounted");
    } catch (error) {
      if (!isCurrentMount(island, token)) {
        if (module && !windows.has(island)) module.unmount(island);
        return;
      }
      console.warn("Parallax island could not start:", error);
      send(island, "failed", String(error));
    }
  },
  release: (island) => release(island),
  unveil: (island) => {
    const poster = posters.get(island);
    if (poster) poster.hidden = true;
  },
  unmount: (island) => {
    near.unobserve(island);
    release(island);
  },
  evict: (island) => {
    release(island);
    near.observe(island);
  },
};

// Closes an island's window, if it has one: its poster shows again until it mounts.
const release = (island) => {
  beginMount(island);
  windows.delete(island);
  lastSeen.delete(island);
  seen.unobserve(island);
  const poster = posters.get(island);
  if (poster) poster.hidden = false;
  bundle?.then((module) => module.unmount(island), () => {});
};

// At the cap, sends the showing island out of view longest back to its poster. None out of view: over the cap.
const makeRoom = (island) => {
  if (windows.has(island) || windows.size < LIVE) return;
  const [oldest] = [...lastSeen]
    .filter(([other, when]) => when !== Infinity && SHOWING.has(states.get(other)))
    .sort(([, a], [, b]) => a - b)[0] ?? [];
  if (oldest) send(oldest, "evict");
  else console.warn(`Parallax islands: more than ${LIVE} windows, none out of view to close`);
};

// Runs `event` through STEPS for `island`: its new state, its action, the DOM event of a state it entered.
const send = (island, event, detail) => {
  const before = states.get(island) ?? "new";
  const [state, action] = step(before, event);
  states.set(island, state);
  if (state !== "new" && state !== "gone") island.dataset.island = state;
  ACTIONS[action](island);
  if (EVENTS[state] && state !== before) {
    island.dispatchEvent(new CustomEvent(EVENTS[state], { bubbles: true, detail }));
  }
};

const near = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      near.unobserve(entry.target);
      send(entry.target, "near");
    }
  },
  { rootMargin: NEAR },
);

// When each island holding a window was last near the viewport, for makeRoom. As near as `near` mounts: one that is
// evicted can then not mount again at once and evict the next.
const seen = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (windows.has(entry.target)) {
        lastSeen.set(entry.target, entry.isIntersecting ? Infinity : performance.now());
      }
    }
  },
  { rootMargin: NEAR },
);

// Tells gpui_web who has the gestures over this island's canvas.
const sharePointerInput = (island) => {
  const asked = island.getAttribute("pointer-input") ?? DEFAULT_POINTER_INPUT;
  const known = Object.hasOwn(POINTER_INPUTS, asked);
  if (!known) console.warn(`Parallax island: pointer-input="${asked}" is none of ${Object.keys(POINTER_INPUTS).join(", ")}`);
  island.dataset.gpuiPointerInput = known ? asked : DEFAULT_POINTER_INPUT;
};

class ParallaxIsland extends HTMLElement {
  static observedAttributes = ["demo", "data-look", "data-appearance", "pointer-input"];

  connectedCallback() {
    if (!document.getElementById("parallax-island-style")) {
      const style = document.createElement("style");
      style.id = "parallax-island-style";
      style.textContent = STYLE;
      document.head.append(style);
    }
    sharePointerInput(this);
    // The poster is the island's children as the page wrote them (text too), wrapped once.
    if (!states.has(this) && this.childNodes.length > 0) {
      const poster = document.createElement("span");
      poster.append(...this.childNodes);
      this.append(poster);
      posters.set(this, poster);
    }
    send(this, "connect");
  }

  disconnectedCallback() {
    send(this, "disconnect");
  }

  attributeChangedCallback(name, before, after) {
    if (name === "pointer-input") sharePointerInput(this);
    else if (before !== null && before !== after) send(this, "demo");
  }
}

customElements.define("parallax-island", ParallaxIsland);
