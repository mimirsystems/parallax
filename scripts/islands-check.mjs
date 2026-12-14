// The docs site's islands in a browser (docs/web-islands.md), on a Chromium started with --remote-debugging-port:
// every <parallax-island> on a page becomes its own live GPUI window at once, and islands out of view draw nothing.
// Frames are counted per canvas where they reach the screen: WebGL2's present (`blitFramebuffer`) and WebGPU's
// `getCurrentTexture`, one each per frame.
//
// Usage: node scripts/islands-check.mjs <page url> <port> [<id of an island that animates> | --many]
//   all: every island turns live with its own canvas and window, all drawn at once in a viewport tall enough for all.
//   with an animating island: it draws while in view (its frames per second are printed), then, with every island
//   out of view, no canvas draws, the page runs no animation frame, and its main-thread time is printed.
//   --many: a page with more islands than a browser allows WebGL contexts, scrolled top to bottom and back: at most
//   the page's live-window cap (8) are open at once, islands past it go back to waiting and mount again when near,
//   no context of a canvas in the page is lost and Chromium never warns of too many contexts.
// Prints each check and the numbers; exits 1 if a check fails. islands-check.sh builds the site and runs it.
import { RAF_COUNTER, connect, sleep, until } from "./cdp.mjs";

const [url, port, mode] = process.argv.slice(2);
if (!url || !port) {
  console.error("usage: node scripts/islands-check.mjs <page url> <port> [<animating island id> | --many]");
  process.exit(2);
}
const many = mode === "--many";
const animating = many ? undefined : mode;
// docs/web-islands.md's default live-window cap.
const LIVE = 8;

const counter = `${RAF_COUNTER}
(() => {
  // Contexts lost while their canvas is in the page: closing a window loses its context after its canvas left.
  let lostInPage = 0;
  window.addEventListener("webglcontextlost", (event) => { if (event.target.isConnected) lostInPage += 1; }, true);
  const frames = new Map();
  let backend = "none yet";
  const count = (canvas, api) => { backend = api; frames.set(canvas, (frames.get(canvas) ?? 0) + 1); };
  const gl = window.WebGL2RenderingContext?.prototype;
  if (gl) {
    const blit = gl.blitFramebuffer;
    gl.blitFramebuffer = function (...args) { count(this.canvas, "WebGL2"); return blit.apply(this, args); };
  }
  const gpu = window.GPUCanvasContext?.prototype;
  if (gpu) {
    const current = gpu.getCurrentTexture;
    gpu.getCurrentTexture = function (...args) { count(this.canvas, "WebGPU"); return current.apply(this, args); };
  }
  window.islandsCheck = {
    rafs: () => window.rafCount.ran(),
    lostInPage: () => lostInPage,
    // Windows open now: canvases naming their window.
    windows: () => [...document.querySelectorAll("canvas[data-gpui-window]")].filter((c) => c.dataset.gpuiWindow).length,
    backend: () => backend,
    // Frames per island id since the last reset.
    frames: () => Object.fromEntries([...document.querySelectorAll("parallax-island")].map((island) => {
      const canvas = island.querySelector("canvas");
      return [island.getAttribute("demo"), canvas ? frames.get(canvas) ?? 0 : null];
    })),
    reset: () => { frames.clear(); window.rafCount.reset(); },
  };
})();`;

const results = [];
const check = (name, ok, detail = "") => {
  results.push(ok);
  console.log(`${ok ? "ok" : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`);
};

let tooMany = 0;
const { send, evaluate, close } = await connect(port, (text) => {
  if (text.includes("Too many active WebGL contexts")) tooMany += 1;
});
await send("Page.enable");
await send("Runtime.enable");
await send("Log.enable");
await send("Performance.enable");
await send("Emulation.setFocusEmulationEnabled", { enabled: true });
await send("Page.addScriptToEvaluateOnNewDocument", { source: counter });

const resize = (width, height) =>
  send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
// A viewport tall enough for every island at once, but for --many, which scrolls.
await resize(1280, many ? 900 : 6000);
await send("Page.navigate", { url });
await until("the page", () => evaluate(`location.href === ${JSON.stringify(url)} && document.readyState === "complete"`));
const count = await evaluate("document.querySelectorAll('parallax-island').length");
check("the page has islands", count > 0, `${count}`);

if (many) {
  // Every island whose box is in the viewport is live.
  const shownLive = `[...document.querySelectorAll("parallax-island")].filter((i) => {
    const r = i.getBoundingClientRect();
    return r.bottom > 0 && r.top < innerHeight;
  }).every((i) => i.dataset.island === "live")`;
  const height = await evaluate("document.documentElement.scrollHeight");
  let most = 0;
  let stuck = 0;
  for (let y = 0; y <= height; y += 450) {
    await evaluate(`scrollTo(0, ${y})`);
    await until(`the islands shown at ${y} px`, () => evaluate(shownLive), 60_000).catch(() => (stuck += 1));
    most = Math.max(most, await evaluate("window.islandsCheck.windows()"));
  }
  check("islands in view turn live while scrolling", stuck === 0, `${stuck} positions timed out`);
  check(`at most ${LIVE} windows at once`, most <= LIVE, `${most} at most, ${count} islands`);
  const waiting = await evaluate(`document.querySelector("parallax-island").dataset.island`);
  check("an island out of view longest went back to waiting", waiting === "waiting", waiting);
  await evaluate("scrollTo(0, 0)");
  const back = await until("the first island live again", () => evaluate(shownLive), 60_000).then(() => true, () => false);
  check("it mounts again when near", back);
  const lost = await evaluate("window.islandsCheck.lostInPage()");
  check("no context of a canvas in the page lost", lost === 0, `${lost} lost`);
  check("no 'too many WebGL contexts' warning", tooMany === 0, `${tooMany} warnings`);
  console.log(`backend: ${await evaluate("window.islandsCheck.backend()")}`);
  close();
  process.exit(results.every(Boolean) ? 0 : 1);
}

await until(
  "every island live",
  () => evaluate("[...document.querySelectorAll('parallax-island')].every((i) => i.dataset.island === 'live')"),
  120_000,
).catch((error) => console.log(String(error)));
const islands = await evaluate(`[...document.querySelectorAll('parallax-island')].map((island) => ({
  demo: island.getAttribute("demo"),
  state: island.dataset.island,
  window: island.querySelector("canvas")?.dataset.gpuiWindow ?? null,
}))`);
check("every island is live", islands.every((island) => island.state === "live"), JSON.stringify(islands));
const windows = new Set(islands.map((island) => island.window).filter(Boolean));
check("each island is its own window", windows.size === count, `${windows.size} windows for ${count} islands`);
check("no canvas waits in <body>", (await evaluate("document.querySelectorAll('body > canvas').length")) === 0);
// A mount a newer one superseded settles nothing: an invalid demo switched to a valid one at once must not fail the
// island or leave its window closed (islands.js's mount token).
const race = await evaluate(`(async () => {
  const island = document.querySelector("parallax-island");
  const valid = island.getAttribute("demo");
  island.setAttribute("demo", "no_such_demo");
  island.setAttribute("demo", valid);
  const during = island.dataset.island;
  await new Promise((done) => {
    const settled = () => island.dataset.island !== "loading";
    if (settled()) return done();
    island.addEventListener("island-live", done, { once: true });
    island.addEventListener("island-failed", done, { once: true });
    setTimeout(done, 30_000);
  });
  return {
    during,
    state: island.dataset.island,
    demo: island.getAttribute("demo"),
    valid,
    canvases: island.querySelectorAll("canvas[data-gpui-window]").length,
  };
})()`);
check(
  "a superseded mount does not settle its island",
  race.during === "loading" && race.state === "live" && race.demo === race.valid && race.canvases === 1,
  JSON.stringify(race),
);
// A switch that fails closes the window and brings the poster back; the next valid demo hides it again.
const recovery = await evaluate(`(async () => {
  const island = document.querySelector("parallax-island");
  const valid = island.getAttribute("demo");
  const poster = () => [...island.children].find((child) => child.tagName === "SPAN");
  const wait = (state, event) => new Promise((done) => {
    if (island.dataset.island === state) return done();
    island.addEventListener(event, done, { once: true });
    setTimeout(done, 30_000);
  });
  island.setAttribute("demo", "no_such_demo");
  await wait("failed", "island-failed");
  const failed = { state: island.dataset.island, poster: poster()?.hidden ?? null };
  island.setAttribute("demo", valid);
  await wait("live", "island-live");
  const live = { state: island.dataset.island, poster: poster()?.hidden ?? null };
  return { failed, live };
})()`);
check(
  "a failed mount brings the poster back",
  recovery.failed.state === "failed" && recovery.failed.poster !== true,
  JSON.stringify(recovery.failed),
);
check(
  "a recovered mount hides it again",
  recovery.live.state === "live" && recovery.live.poster !== false,
  JSON.stringify(recovery.live),
);
// Each window's semantics tree is in the DOM, with ids unique across windows (parallax-web's DomIds).
const ids = await evaluate(`(() => {
  const ids = [...document.querySelectorAll("px-semantics-host [id]")].map((e) => e.id);
  return { count: ids.length, unique: new Set(ids).size, hosts: document.querySelectorAll("parallax-island > px-semantics-host").length };
})()`);
check("a semantics tree in each island, ids unique", ids.hosts === count && ids.count > 0 && ids.unique === ids.count, JSON.stringify(ids));
// A vertical swipe scrolls the page, except over islands with touch="demo".
const touch = await evaluate(`[...document.querySelectorAll("parallax-island")].map((island) => [
  island.getAttribute("touch") === "demo" ? "none" : "pan-y pinch-zoom",
  getComputedStyle(island.querySelector("canvas")).touchAction,
])`);
check("touch-action per island", touch.every(([want, got]) => want === got), JSON.stringify(touch));
// `pointer-input` on an island that is live already: the drags its canvas leaves the browser, and whether the window takes
// a wheel (its listener answers within the dispatch). What `shared-with-page` does with one is the content's answer:
// patches 0205 and 0206 have its rows. `manipulation` is how Chromium reads back `pan-x pan-y pinch-zoom`.
for (const [input, action, taken] of [["page-only", "manipulation", false], ["island-only", "none", true]]) {
  const got = await evaluate(`(() => {
    const island = document.querySelector("parallax-island"), canvas = island.querySelector("canvas");
    const before = island.getAttribute("pointer-input");
    island.setAttribute("pointer-input", "${input}");
    const { left, top } = canvas.getBoundingClientRect();
    const wheel = new WheelEvent("wheel", { deltaY: 20, clientX: left + 5, clientY: top + 5, bubbles: true, cancelable: true });
    canvas.dispatchEvent(wheel);
    const got = [getComputedStyle(canvas).touchAction, wheel.defaultPrevented];
    before === null ? island.removeAttribute("pointer-input") : island.setAttribute("pointer-input", before);
    return got;
  })()`);
  check(`pointer-input="${input}"`, got[0] === action && got[1] === taken, JSON.stringify(got));
}

// All in view: a resize redraws every window in the same moment.
await evaluate("window.islandsCheck.reset()");
await resize(1200, 6000);
await sleep(1500);
const together = await evaluate("window.islandsCheck.frames()");
check("every island draws at once", Object.values(together).every((frames) => frames > 0), JSON.stringify(together));
console.log(`backend: ${await evaluate("window.islandsCheck.backend()")}`);

if (animating) {
  const phone = { width: 412, height: 915 };
  await resize(phone.width, phone.height);
  await evaluate(`document.querySelector('parallax-island[demo="${animating}"]').scrollIntoView({ block: "center" })`);
  await sleep(1500);
  await evaluate("window.islandsCheck.reset()");
  await sleep(3000);
  const inView = (await evaluate("window.islandsCheck.frames()"))[animating];
  check(`${animating} draws in view`, inView > 0, `${(inView / 3).toFixed(1)} frames/s`);

  // Every island out of view (64 px wake margin included): the top of the page, else past the last one.
  const scroll = await evaluate(`(() => {
    const margin = 64 + 8;
    const rects = [...document.querySelectorAll("parallax-island")].map((i) => i.getBoundingClientRect());
    const top = Math.min(...rects.map((r) => r.top + scrollY));
    if (top > innerHeight + margin) return 0;
    return Math.max(...rects.map((r) => r.bottom + scrollY)) + margin;
  })()`);
  await evaluate(`document.body.style.minHeight = "${scroll + 2 * phone.height}px"; scrollTo(0, ${scroll})`);
  await sleep(1500);
  const metric = async (name) => (await send("Performance.getMetrics")).metrics.find((m) => m.name === name).value;
  await evaluate("window.islandsCheck.reset()");
  const [taskBefore, scriptBefore] = [await metric("TaskDuration"), await metric("ScriptDuration")];
  const idle = 5;
  await sleep(idle * 1000);
  const [taskAfter, scriptAfter] = [await metric("TaskDuration"), await metric("ScriptDuration")];
  const asleep = await evaluate("window.islandsCheck.frames()");
  const rafs = await evaluate("window.islandsCheck.rafs()");
  check("out of view, no island draws", Object.values(asleep).every((frames) => frames === 0), JSON.stringify(asleep));
  check("out of view, no animation frames", rafs === 0, `${rafs} rAF callbacks in ${idle} s`);
  const busy = ((taskAfter - taskBefore) / idle) * 100;
  console.log(`main thread with every island out of view: ${busy.toFixed(2)}% busy (script ${(((scriptAfter - scriptBefore) / idle) * 100).toFixed(2)}%)`);

  await evaluate(`document.querySelector('parallax-island[demo="${animating}"]').scrollIntoView({ block: "center" })`);
  await sleep(1000);
  const awake = (await evaluate("window.islandsCheck.frames()"))[animating];
  check(`${animating} wakes in view`, awake > 0, `${awake} frames`);
}

close();
process.exit(results.every(Boolean) ? 0 : 1);
