//! `--glass`: glass over a native view and over live images (docs/live-images.md). Two live images, 8-bit and linear
//! light up to four times SDR white, get a new frame 60 times a second; the panes over them and over the view bend and
//! blur those. `--glass still` shows one frame and no more: an idle window, to compare its cost with.
//!
//! The view's own picture comes from its target (wayland.rs), which is told when glass reaches it and how big a picture
//! is enough.

use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, BackdropMaterial, DevicePixels, LiveImage, LiveImageError, LiveImageFrame,
    Size, div, f16, live_image, prelude::*, px, rgb, size,
};

/// The view's corner radius, in logical pixels: a pane lies over a corner.
pub const VIEW_RADIUS: f32 = 48.;
/// The live images' size, in pixels.
const PICTURE: (i32, i32) = (320, 200);
/// The brightest light of the linear one, over SDR white.
const PEAK: f32 = 4.;

/// A pane of glass: where it is in the window, its material, and what it says.
struct Pane {
    rect: [f32; 4],
    material: BackdropMaterial,
    label: &'static str,
}

/// The panes, in paint order. The view lies at 110, 80 and is 640 by 400 (wayland.rs); the live images are in its lower
/// right corner and beside it.
const PANES: [Pane; 5] = [
    Pane {
        rect: [80., 60., 220., 130.],
        material: BackdropMaterial::clear().bezel(26.).depth(34.),
        label: "clear, over the view's corner",
    },
    Pane {
        rect: [380., 110., 160., 120.],
        material: BackdropMaterial::frosted(3.),
        label: "frost 3",
    },
    Pane {
        rect: [560., 110., 160., 120.],
        material: BackdropMaterial::frosted(24.),
        label: "frost 24",
    },
    Pane {
        rect: [420., 300., 220., 110.],
        material: BackdropMaterial::clear().bezel(26.).depth(34.),
        label: "clear, over the view and a live image",
    },
    Pane {
        rect: [760., 330., 120., 90.],
        material: BackdropMaterial::frosted(6.),
        label: "frost 6, linear light",
    },
];

pub struct Glass {
    encoded: LiveImage,
    linear: LiveImage,
}

impl Glass {
    pub fn new(still: bool, cx: &mut App) -> Self {
        let glass = Self {
            encoded: LiveImage::new(),
            linear: LiveImage::new(),
        };
        let (encoded, linear) = (glass.encoded.clone(), glass.linear.clone());
        // A thread of the app's own would do as well: any may show a frame.
        cx.spawn(async move |cx| {
            for frame in 0u32.. {
                match frames(frame) {
                    Ok((bgra, light)) => {
                        encoded.show(bgra);
                        linear.show(light);
                    }
                    Err(error) => return log::error!("native-view: live image: {error}"),
                }
                if still {
                    return;
                }
                let next = Duration::from_micros(16_667);
                cx.background_executor().timer(next).await;
            }
        })
        .detach();
        glass
    }

    /// The live images and the panes, painted after the view.
    pub fn render(&self) -> impl Iterator<Item = AnyElement> + use<> {
        let picture = |image: &LiveImage, [left, top, width, height]: [f32; 4]| {
            live_image(image)
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .rounded(px(18.))
                .into_any_element()
        };
        let panes = PANES.iter().map(|pane| {
            let [left, top, width, height] = pane.rect;
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .rounded(px(28.))
                .p_3()
                .text_sm()
                .text_color(rgb(0xffffff))
                .backdrop(pane.material)
                .child(pane.label)
                .into_any_element()
        });
        [
            picture(&self.encoded, [510., 340., 224., 140.]),
            picture(&self.linear, [770., 370., 120., 75.]),
        ]
        .into_iter()
        .chain(panes)
    }
}

/// Frame `frame` of both pictures: a checkerboard of drifting hues that a bright disc crosses.
fn frames(frame: u32) -> Result<(LiveImageFrame, LiveImageFrame), LiveImageError> {
    let (width, height) = PICTURE;
    let extent: Size<DevicePixels> = size(DevicePixels(width), DevicePixels(height));
    let disc = ((frame * 3) as i32 % width, height / 2);
    let pixel = |x: i32, y: i32| -> [f32; 3] {
        if (x - disc.0).pow(2) + (y - disc.1).pow(2) < 40 * 40 {
            return [1., 1., 1.];
        }
        let drift = (frame % 300) as f32 / 300.;
        match (x / 20 + y / 20) % 2 {
            0 => [0.1 + 0.8 * x as f32 / width as f32, 0.25, 0.9 - 0.8 * drift],
            _ => [0.05, 0.6 * y as f32 / height as f32 + 0.2, 0.35],
        }
    };
    let positions = || (0..height).flat_map(move |y| (0..width).map(move |x| (x, y)));
    let encoded = positions().flat_map(|(x, y)| {
        let [r, g, b] = pixel(x, y).map(|channel| (channel * 255.) as u8);
        [b, g, r, 255]
    });
    // The disc at the peak, the rest at most SDR white.
    let linear = positions().map(|(x, y)| {
        let light = pixel(x, y).map(|channel| {
            if channel == 1. {
                PEAK
            } else {
                channel * channel
            }
        });
        [light[0], light[1], light[2], 1.].map(f16::from_f32)
    });
    Ok((
        LiveImageFrame::bgra8(extent, width as u32 * 4, encoded.collect())?,
        LiveImageFrame::linear_f16(extent, linear.collect(), PEAK)?,
    ))
}
