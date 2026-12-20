//! The twin: the same harness view in a headless GPUI app on the wgpu headless renderer, so the harness can read the
//! pixels it draws (the loupe, shot.png). The Wayland window has no readback.

use std::sync::Arc;

use parallax::gpui::{AppContext as _, HeadlessAppContext, Pixels, Size, WindowHandle};
use parallax::widgets::{Appearance, Theme};

use crate::harness::{Data, Harness, Page};
use crate::subject::Model;

#[derive(Default)]
pub struct Twin {
    app: Option<(HeadlessAppContext, WindowHandle<Harness>, Size<Pixels>, f32)>,
}

impl Twin {
    pub fn render(
        &mut self,
        data: Data,
        page: Page,
        model: Model,
        viewport: Size<Pixels>,
        scale: f32,
    ) -> anyhow::Result<image::RgbaImage> {
        if !matches!(&self.app, Some((_, _, size, s)) if *size == viewport && *s == scale) {
            // Same text system as the Linux platform's.
            let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("IBM Plex Sans"));
            let mut cx = HeadlessAppContext::with_platform(
                text,
                Arc::new(()),
                gpui_platform::current_headless_renderer,
            );
            cx.update(|cx| {
                if let Ok(behaviour) = parallax::platform::behaviour::current_behaviour() {
                    Theme::neutral(Appearance::Dark, &behaviour).set(cx);
                }
            });
            let window = cx.open_window(viewport, |window, cx| {
                cx.new(|cx| Harness::new(true, window, cx))
            })?;
            cx.simulate_window_scale_factor_change(window.into(), scale);
            self.app = Some((cx, window, viewport, scale));
        }
        let Some((cx, window, ..)) = &mut self.app else {
            anyhow::bail!("no twin");
        };
        let appearance = if data.dark {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        cx.update(|cx| {
            if let Ok(behaviour) = parallax::platform::behaviour::current_behaviour() {
                Theme::neutral(appearance, &behaviour).set(cx);
            }
        });
        let handle = *window;
        cx.update(|cx| {
            handle.update(cx, |h, _, cx| {
                h.show_frozen(data.clone(), page, model.clone(), cx);
            })
        })?;
        // Two draws: the first lays out and lets the parts hook report, the second paints the bounds overlay from it.
        for _ in 0..2 {
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        }
        rgba(cx.capture_screenshot(handle.into())?)
    }
}

/// A screenshot (straight-alpha BGRA, as GPUI's renderers read back) as an RGBA image.
fn rgba(shot: parallax::gpui::BgraImage) -> anyhow::Result<image::RgbaImage> {
    let size = shot.size();
    let mut bytes = shot.into_bytes();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, bytes)
        .ok_or_else(|| anyhow::anyhow!("the screenshot's size and pixels disagree"))
}

/// Renders the Glass page offscreen at `scale` once its word is built and its glass has arrived, and saves it.
pub fn glass_shot(path: &str, scale: f32) -> anyhow::Result<()> {
    let text = Arc::new(gpui_wgpu::CosmicTextSystem::new("IBM Plex Sans"));
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    let viewport = parallax::gpui::size(parallax::gpui::px(1720.), parallax::gpui::px(1060.));
    let window = cx.open_window(viewport, |window, cx| {
        cx.new(|cx| crate::glass_page::GlassPage::new(window, cx))
    })?;
    cx.simulate_window_scale_factor_change(window.into(), scale);
    let began = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
        let ready = cx.update(|cx| window.read(cx).map(|p| p.ready()).unwrap_or(false));
        if ready && began.elapsed().as_secs_f32() > 1.5 {
            break;
        }
        if began.elapsed().as_secs() > 60 {
            anyhow::bail!("the word shape never arrived");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
    rgba(cx.capture_screenshot(window.into())?)?.save(path)?;
    Ok(())
}
