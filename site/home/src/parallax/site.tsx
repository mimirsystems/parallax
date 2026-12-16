import { every } from "@utils/preview";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type Lenis from "lenis";
import { blink, cut, hurry, idleTwitches, restrike, rng, strike, strikeAll, tempoFor, twitch } from "../flicker-load/flicker";
import { heavyScroll } from "../flicker-load/scroll";
import { Mark, Wordmark } from "./brand";
import { afterimage, driver, fly, tear } from "./fx";
import { hero } from "./hero";
import { LOGOS } from "./logos";
import { Dropdown, Slider, Switch, Tabs } from "./ui";

const GH = "https://github.com/xuckless/parallax";
const NAV = [
  { value: "platforms", label: "Platforms" },
  { value: "viewpoints", label: "How it works" },
  { value: "code", label: "Code" },
  { value: "motion", label: "Motion" },
  { value: "features", label: "Features" },
];
const TICKER = ["Desktop", "iOS", "Android", "Web", "Touch", "Apache 2.0", "Rust", "GPUI"];
const PLATFORMS = [
  { name: "Desktop", logos: ["apple", "windows", "linux"], sub: "macOS, Windows, Linux", text: "Menus, tray, windows that remember, and installers: NSIS, MSI, MSIX, .deb, AppImage and DMG." },
  { name: "iOS", logos: ["apple"], sub: "iPhone, iPad", text: "Metal, the OS's own views as inlays, home-screen widgets and Live Activities." },
  { name: "Android", logos: ["android"], sub: "Phones, tablets", text: "Vulkan with a GL fallback, Material's own views as inlays, predictive back." },
  { name: "Web", logos: ["wasm"], sub: "WebAssembly", text: "WebGPU with a WebGL2 fallback, the browser's back button, and islands in any page." },
  { name: "Touch", logos: ["touch"], sub: "Touchscreen laptops", text: "Any number of fingers at once, on touchscreen laptops, phones and the web." },
];
const LAYERS = [
  { name: "Your app", text: "Rust views made of Parallax's widgets. No platform code." },
  { name: "Parallax", text: "The framework: widgets, layout, motion, theming, the OS's own views and services, and the CLI." },
  { name: "GPUI", text: "The engine inside: drawing, layout and input, as a patched fork published beside Parallax." },
  { name: "Renderers", text: "Metal, Direct3D 11, Vulkan and WebGPU, with GL and WebGL2 to fall back on." },
];
const MOTION = [
  { name: "Slider", demo: "generic_slider", text: "The knob follows your finger, stretches with speed and rubber-bands home when you pull past an end.", hint: "Drag either knob past an end." },
  { name: "Switch", demo: "site_switch", text: "Tap it or drag the knob. It snaps to the nearer side with your speed carried, and the colour follows a beat later.", hint: "Tap a switch, or drag its knob." },
  { name: "Segments", demo: "site_segmented", text: "One indicator slides between the segments and stretches with speed. Each label's colour follows how much of it is covered.", hint: "Tap a segment, or use the arrow keys." },
  { name: "Carousel", demo: "site_carousel", text: "Pages follow your finger and snap with its speed carried, one page at a time. One marker travels along the dots.", hint: "Swipe the pages, or click a dot." },
  { name: "Toast", demo: "site_notify", text: "The banner grows from nothing and its text settles a beat later. A toast rises from the edge and swipes away.", hint: "Dismiss the banner, then press Send." },
  { name: "Publish", demo: "site_publish", text: "The label crossfades, the arrow becomes a spinner, and the spinner opens into a tick.", hint: "Press Publish, then press it again." },
];
const FEATURES = [
  { tab: "Yours", demo: "hold_button", note: "A button we don't ship: hold it and it deletes, let go and it drains back. One enum, two springs and a small shader of its own. The docs show all of it." },
  { tab: "Widgets", demo: "site_widgets", note: "A profile screen made of the generic widgets: a text field, a select, a check box, radios and a date picker. All of it is live." },
  { tab: "Glass", demo: "site_glass", note: "Drag the lens over the page, and the clean pane beside it: real refraction, no bezel. Until you take it, the lens wanders." },
];
const BOX = [
  { name: "Make your own", text: "Springs, theme, touch, shaders and screen readers are parts you get, not secrets of our widgets. Restyle ours by changing numbers, or build the control nobody ships." },
  { name: "Inlays", text: "The OS's own map, web page, video, camera, switch or pay button, set into your page like any element. None fits? Describe yours in one file and write only the SwiftUI and Kotlin." },
  { name: "Islands", text: "The other way round: a Parallax view in the Swift or Kotlin app you already have, or on a web page." },
  { name: "Phone and PC", text: "Notifications, push, home-screen widgets, Live Activities, location, purchases, sign-in, print, tray and updates: one crate each, the same call on every OS." },
  { name: "Ready-made parts", text: "Charts, data tables, a tree, a code editor, a diff viewer, rich text, dockable panels and a command palette, all on the same theme." },
  { name: "System UI", text: "The OS's own alerts, action sheets, menus, date pickers and share sheets: one call each, the same on every OS." },
  { name: "Accessibility", text: "A live accessibility tree on every target, and a semantics DOM on the web for apps drawn on a canvas." },
  { name: "One CLI", text: "cargo parallax new, run, package and publish: one parallax.toml, every target, installers, and uploads to Play and the App Store." },
];
const DEVICES = [
  { tab: "Phone", runs: "iOS, Android" },
  { tab: "Laptop", runs: "macOS, Windows, Linux, touch" },
  { tab: "Browser", runs: "Web, WebAssembly" },
];
const CODE = `use parallax::prelude::*;
use parallax::widgets::generic::{Button, Switch};

struct Hello {
    taps: u32,
    big: bool,
}

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = if self.big { 20. } else { 16. };
        let text = match self.taps {
            0 => "Hello, World!".to_string(),
            n => format!("Hello ×{n}"),
        };
        div()
            .size_full().flex().flex_col().gap_4()
            .items_center().justify_center()
            .child(div().text_size(px(size)).whitespace_nowrap().child(text))
            .child(Switch::new("big", self.big).label("Big").on_change(
                cx.listener(|this, on: &bool, _, cx| {
                    this.big = *on;
                    cx.notify();
                }),
            ))
            .child(Button::new("wave", "Say hello").on_click(cx.listener(|this, _, _, cx| {
                this.taps += 1;
                cx.notify();
            })))
    }
}

fn main() -> Result<(), parallax::Error> {
    parallax::app_fixed("Hello", |_, _| Hello { taps: 0, big: false })
}`;
const WORDS = ["Desktop", "iOS", "Android", "Web", "Touch"];
const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
const clear = (el: Element) => el.getAnimations().forEach((a) => a.cancel());

function Logo({ id, size = 34 }: { id: string; size?: number }) {
  if (id === "touch") {
    // The brand's own glyph: touch has no company mark.
    return (
      <svg viewBox="0 0 96 96" width={size} height={size} role="img" aria-label="Touch" fill="currentColor" fill-rule="evenodd">
        <path d="M12 12H84V64H12ZM19 19V57H77V19ZM2 68H94V78H2ZM34 24H62V52H34ZM38 28V48H58V28ZM44 34H52V42H44Z" />
      </svg>
    );
  }
  const l = LOGOS.find((x) => x.id === id)!;
  return <svg viewBox="0 0 24 24" width={size} height={size} role="img" aria-label={l.name} fill="currentColor"><path d={l.d} /></svg>;
}

/** Light the wordmark letter by letter, in a seeded shuffle. */
function strikeWord(el: Element, seed: string, tint?: Keyframe) {
  const letters = [...el.querySelectorAll("[data-tube]")], r = rng(seed);
  letters.map((_, i) => i).sort(() => r() - 0.5).forEach((li, k) => { clear(letters[li]); strike(letters[li], `${seed}${li}`, k * 90 + r() * 80, 1, tint); });
}

/** Wallpaper and gallery preview: the hero loop on its own, with the wordmark under the mark. */
export function Wall({ tube, preview }: { tube: string; preview: boolean }) {
  const root = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const word = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = root.current!, wd = word.current!;
    const ptr = { x: 0, y: 0 };
    const move = (e: PointerEvent) => { const b = el.getBoundingClientRect(); ptr.x = ((e.clientX - b.left) / b.width) * 2 - 1; ptr.y = ((e.clientY - b.top) / b.height) * 2 - 1; };
    el.addEventListener("pointermove", move);
    let n = 0;
    const h = hero(stage.current!, {
      tube, mode: "intro", wide: true, hold: preview ? 4200 : 8000,
      layout: (w, ht) => {
        const size = Math.min(ht * 0.42, w * 0.4);
        el.style.setProperty("--word-top", `${ht * 0.43 + size * 0.5 + ht * 0.05}px`);
        el.style.setProperty("--word-h", `${Math.max(14, size * 0.11)}px`);
        return { cx: w / 2, cy: ht * 0.43, size, top: 0, bottom: 0 };
      },
      pointer: () => ptr,
      onLock: () => { wd.removeAttribute("data-unlit"); strikeWord(wd, `w${n++}`, { color: tube }); },
      onRelease: () => wd.querySelectorAll("[data-tube]").forEach((l) => { clear(l); cut(l); }),
    });
    return () => { h.stop(); el.removeEventListener("pointermove", move); };
  }, []);
  return (
    <div ref={root} class="px px-wall" style={{ "--tube": tube }}>
      <div ref={stage} class="px-stage" />
      <div ref={word} class="px-wall-word" data-unlit=""><Wordmark tubes label /></div>
    </div>
  );
}

export function Site({ tube }: { tube: string }) {
  const root = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const lenis = useRef<Lenis | null>(null);
  const tint = { color: tube };

  useLayoutEffect(() => {
    const el = root.current!, sc = scroller.current!;
    el.querySelectorAll(".px-nav [data-tube]").forEach((t, i) => strike(t, `nav${i}`, 150 + i * 90, 1, tint));
    const drv = driver(el, sc, (v) => hurry(tempoFor(v)));
    const hs = heavyScroll(sc, content.current!);
    lenis.current = hs.lenis;

    // The hero copy stays dark until the mark locks.
    const top = el.querySelector<HTMLElement>(".px-hero")!;
    let lit = false;
    const h = hero(stage.current!, {
      tube, mode: "intro", hold: 14000,
      layout: (w, ht) => {
        const free = ht - 128;
        return w < 820
          ? { cx: w * 0.46, cy: 72 + free * 0.29, size: Math.min(w * 0.6, free * 0.36), top: 72, bottom: 56 }
          : { cx: w * 0.71, cy: 72 + free * 0.47, size: Math.min(free * 0.6, w * 0.33), top: 72, bottom: 56 };
      },
      pointer: () => drv.pointer,
      scroll: drv.scroll,
      onLock: () => {
        if (lit) return;
        lit = true;
        top.removeAttribute("data-unlit");
        strikeAll(top, "hero", 1, 90, tint);
        setTimeout(() => tear(top.querySelector<HTMLElement>("h1"), "h1"), 60);
      },
    });
    const onScroll = () => { if (sc.scrollTop > 30) h.skip(); };
    sc.addEventListener("scroll", onScroll, { passive: true });

    // Sections stay dark until they first scroll into view. Fast scrollers get shorter strikes.
    const secs = [...el.querySelectorAll<HTMLElement>(".px-section")];
    secs.forEach((s) => s.setAttribute("data-unlit", ""));
    const io = new IntersectionObserver((es) => {
      for (const e of es) {
        if (!e.isIntersecting) continue;
        const s = e.target as HTMLElement, tempo = tempoFor(drv.speed());
        s.removeAttribute("data-unlit");
        strikeAll(s, s.id, tempo, 60, tint);
        if (tempo > 0.5) setTimeout(() => tear(s.querySelector<HTMLElement>("h2"), s.id), 650);
        io.unobserve(s);
      }
    }, { root: sc, threshold: 0.12 });
    secs.forEach((s) => io.observe(s));
    const stopIdle = idleTwitches(el, "h1 [data-tube], h2[data-tube], .px-nav [data-tube], .px-plat-name, .px-foot-word [data-tube]");
    document.fonts?.ready.then(drv.measure);
    return () => { io.disconnect(); sc.removeEventListener("scroll", onScroll); h.stop(); hs.stop(); drv.stop(); stopIdle(); };
  }, []);

  const go = (id: string) => {
    const t = root.current!.querySelector<HTMLElement>(`#${id}`);
    if (t && lenis.current) lenis.current.scrollTo(t, { duration: 1.4, offset: id === "top" ? 0 : -40 });
    else t?.scrollIntoView();
  };
  const jump = (id: string) => (e: Event) => { e.preventDefault(); go(id); };

  return (
    <div ref={root} class="px" style={{ "--tube": tube }}>
      <div ref={scroller} class="px-scroller">
        <div ref={content}>
          <section class="px-hero" id="top" data-unlit="">
            <div ref={stage} class="px-stage" />
            <div class="px-hero-copy">
              <h1 class="px-display">
                <span data-tube="">One Rust app.</span>
                <span data-tube="" class="px-outline">Every platform.</span>
              </h1>
              <p class="px-lede" data-tube="">Build the interface your product needs, once, in Rust. Ship it to desktop, iOS, Android, touchscreen laptops and the web.</p>
              <div class="px-row">
                <a class="px-btn px-solid" data-tube="" href="#code" onClick={jump("code")}>Get started &rarr;</a>
                <a class="px-btn" data-tube="" href={GH}>Star on GitHub</a>
              </div>
            </div>
            <div class="px-ticker" data-tube="" aria-hidden="true">
              <div>{[0, 1].map(() => TICKER.map((t) => <span>{t}<i /></span>))}</div>
            </div>
          </section>

          <section class="px-section" id="platforms">
            <h2 class="px-display px-echo" data-tube="">Every platform</h2>
            <p class="px-lede" data-tube="">Five places to run the same app, and on each it moves, scrolls and goes back the way that place does.</p>
            <ul class="px-plats">
              {PLATFORMS.map((p, i) => (
                <li class="px-plat" onPointerEnter={(e) => blink((e.currentTarget as HTMLElement).firstElementChild!)}>
                  <span class="px-plat-name px-display" data-tube="" data-z={i % 2 ? -0.6 : 0.6}>{p.name}</span>
                  <span class="px-plat-logos" data-tube="">{p.logos.map((id) => <Logo id={id} />)}</span>
                  <span class="px-plat-text" data-tube=""><b>{p.sub}</b>{p.text}</span>
                </li>
              ))}
            </ul>
          </section>

          <Viewpoints />
          <Code />
          <Motion />
          <Features />

          <section class="px-section px-start" id="start">
            <h2 class="px-display px-echo" data-tube="">Ship it<br />everywhere</h2>
            <p class="px-lede" data-tube="">Parallax is open source under Apache 2.0. GPUI is the engine inside, as a patched fork published beside it.</p>
            <pre class="px-pre px-install" data-tube=""><code>{"cargo install cargo-parallax\ncargo parallax run android"}</code></pre>
            <div class="px-row">
              <a class="px-btn px-solid" data-tube="" href={GH}>Star on GitHub</a>
              <a class="px-btn" data-tube="" href="docs/">Read the docs</a>
              <a class="px-btn" data-tube="" href="#top" onClick={jump("top")}>Back to top</a>
            </div>
          </section>

          <footer class="px-section px-foot" id="foot">
            <div class="px-foot-word" data-tube="">
              <Wordmark class="g2" /><Wordmark class="g1" /><Wordmark tubes label />
            </div>
            <div class="px-foot-row" data-tube="">
              <span>Apache 2.0</span>
              <a href={GH}>github.com/xuckless/parallax</a>
            </div>
            <p class="px-fine" data-tube="">
              Apple, the Apple logo, iPhone, iPad and macOS are trademarks of Apple Inc. Android is a trademark of Google LLC. Windows is a trademark of the Microsoft group of companies. Linux is the registered trademark of Linus Torvalds, and Tux was drawn by Larry Ewing. WebAssembly, GPUI and all other names and logos belong to their owners. They appear here only to name the platforms Parallax targets. Parallax is an independent open-source project, not affiliated with, sponsored by or endorsed by any of them.
            </p>
          </footer>
        </div>
      </div>

      <header class="px-nav">
        <a class="px-brand" data-tube="" href="#top" aria-label="Parallax home" onClick={jump("top")}><Mark size={30} /><Wordmark height={17} /></a>
        <nav aria-label="Main">
          {NAV.map((n) => <a data-tube="" href={`#${n.value}`} onClick={jump(n.value)}>{n.label}</a>)}
          <a data-tube="" href="docs/">Docs</a>
          <a data-tube="" href={GH}>GitHub</a>
        </nav>
        <div class="px-nav-menu" data-tube=""><Dropdown label="Menu" options={NAV} onChange={go} align="right" /></div>
      </header>
    </div>
  );
}

function Viewpoints() {
  const [hot, setHot] = useState(0);
  const planes = useRef<HTMLDivElement>(null);
  const pick = (i: number) => {
    if (i === hot) return;
    setHot(i);
    const p = planes.current?.children[i];
    if (p) blink(p);
  };
  return (
    <section class="px-section" id="viewpoints">
      <h2 class="px-display px-echo" data-tube="">One scene,<br />many viewpoints</h2>
      <p class="px-lede" data-tube="">That's the name. Your app is the scene, and each platform is another place to stand and look at it.</p>
      <div class="px-view">
        <ol class="px-layers">
          {LAYERS.map((l, i) => (
            <li class={i === hot ? "hot" : ""} data-tube="" tabIndex={0} onPointerEnter={() => pick(i)} onFocus={() => pick(i)} onClick={() => pick(i)}>
              <h3>{l.name}</h3>
              <p>{l.text}</p>
            </li>
          ))}
        </ol>
        <div class="px-stack" data-tube="" data-z="1" aria-hidden="true">
          <div ref={planes} class="px-rig">
            {LAYERS.map((l, i) => (
              <div class={`px-plane${i === hot ? " hot" : ""}`} style={{ "--i": i }}><b>{l.name}</b><small>Z-{String(i * 160).padStart(2, "0")}</small></div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}

function Code() {
  const [dev, setDev] = useState(1);
  const [auto, setAuto] = useState(true);
  const runs = useRef<HTMLParagraphElement>(null);
  const show = (i: number) => {
    if (i === dev) return;
    afterimage(runs.current);
    setDev(i);
  };
  useEffect(() => (auto ? every(3400, () => show((dev + 1) % DEVICES.length)) : undefined), [auto, dev]);
  useEffect(() => { if (runs.current) blink(runs.current); }, [dev]);
  return (
    <section class="px-section" id="code">
      <h2 class="px-display px-echo" data-tube="">Write it once</h2>
      <p class="px-lede" data-tube="">Parallax's widgets in plain Rust. Nothing in the view names a platform.</p>
      <div class="px-code">
        <pre class="px-pre" data-tube="" tabIndex={0}><code>{CODE}</code></pre>
        <div class="px-devs" data-tube="">
          <Tabs items={DEVICES.map((d) => d.tab)} value={dev} onChange={(i) => { setAuto(false); show(i); }} />
          <div class={`px-dev d${dev}`}>
            <i /><i />
            <div class="px-dev-main"><parallax-island demo="site_once" data-look="neutral" data-theme="site" data-appearance="dark" style="display:block;width:100%;height:100%"><span>Hello, World!</span></parallax-island></div>
          </div>
          <p ref={runs} class="px-label">{DEVICES[dev].runs}</p>
        </div>
      </div>
    </section>
  );
}

function Motion() {
  const [hot, setHot] = useState(0);
  const hint = useRef<HTMLParagraphElement>(null);
  useEffect(() => { if (hint.current) blink(hint.current); }, [hot]);
  const m = MOTION[hot];
  return (
    <section class="px-section" id="motion">
      <h2 class="px-display px-echo" data-tube="">Made<br />to move</h2>
      <p class="px-lede" data-tube="">Every generic widget runs on springs, follows your finger and lands on the pixel grid. Point at one and try it.</p>
      <div class="px-code">
        <div class="px-devs" data-tube="">
          <div class="px-dev d1">
            <i /><i />
            <div class="px-dev-main"><parallax-island demo={m.demo} data-look="neutral" data-theme="site" data-appearance="dark" style="display:block;width:100%;height:100%"><span>{m.name}</span></parallax-island></div>
          </div>
          <p ref={hint} class="px-label">{m.hint}</p>
        </div>
        <ol class="px-layers">
          {MOTION.map((x, i) => (
            <li class={i === hot ? "hot" : ""} data-tube="" tabIndex={0} onPointerEnter={() => setHot(i)} onFocus={() => setHot(i)} onClick={() => setHot(i)}>
              <h3>{x.name}</h3>
              <p>{x.text}</p>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}

function Features() {
  const [tab, setTab] = useState(0);
  const f = FEATURES[tab];
  return (
    <section class="px-section" id="features">
      <h2 class="px-display px-echo" data-tube="">What's in<br />the box</h2>
      <p class="px-lede" data-tube="">Parts to make your own interface with, and widgets made from them. Try them live.</p>
      <div class="px-code">
        <div class="px-devs" data-tube="">
          <Tabs items={FEATURES.map((x) => x.tab)} value={tab} onChange={setTab} />
          <div class="px-dev d3">
            <i /><i />
            <div class="px-dev-main"><parallax-island demo={f.demo} data-look="neutral" data-theme="site" data-appearance="dark" style="display:block;width:100%;height:100%"><span>{f.tab}</span></parallax-island></div>
          </div>
          <p class="px-label">{f.note}</p>
        </div>
        <ol class="px-layers">
          {BOX.map((b) => (
            <li data-tube="">
              <h3>{b.name}</h3>
              <p>{b.text}</p>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
