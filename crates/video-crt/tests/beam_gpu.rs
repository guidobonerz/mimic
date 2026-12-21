//! The beam stage on a real GPU (`video_crt::beam::gpu`): lines drawn
//! offscreen and read back. A diagonal line must be lit without gaps at
//! any window size (the machine's raster, scaled down, breaks up), two
//! segments that join must not leave a bright knot, the afterglow must
//! fade over the following frames, and the overlay must tint the lines.
//! `MIMIC_BEAM_PNG=<dir>` writes the pictures as PNGs for a look.
//!
//! Without a graphics adapter (headless CI) the tests print a message and
//! pass.

#![cfg(feature = "gpu")]

use mimic_core::frame::Rgb8;
use mimic_core::vector::{Segment, Style, VectorFrame};
use video_crt::beam::gpu::{BeamRenderer, PICTURE};
use video_crt::beam::BeamStage;
use video_crt::overlay::Overlay;
use video_crt::VectorColor;

const WHITE: Rgb8 = Rgb8 {
    r: 255,
    g: 255,
    b: 255,
};
/// The machine picture's size (the Vectrex's raster).
const PIC: (u32, u32) = (800, 1000);
/// Coordinate units a picture pixel.
const UNIT: i32 = 16;

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: None,
            required_features: wgpu::Features::empty(),
            required_limits:
                wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::default(),
        },
        None,
    ))
    .ok()
}

fn seg(x0: i32, y0: i32, x1: i32, y1: i32, cycles: u32) -> Segment {
    Segment {
        x0: x0 * UNIT,
        y0: y0 * UNIT,
        x1: x1 * UNIT,
        y1: y1 * UNIT,
        intensity: 255,
        color: WHITE,
        cycles,
        at: 1000,
    }
}

fn frame(segs: &[Segment], n: u64) -> VectorFrame<'_> {
    VectorFrame {
        width: PIC.0 * UNIT as u32,
        height: PIC.1 * UNIT as u32,
        segments: segs,
        phosphor: WHITE,
        cycle_hz: 1_500_000,
        frame_cycles: 30_000,
        frame: n,
        style: Style::Fine,
    }
}

/// Draw `frame` and read the picture back (RGBA rows).
fn draw(
    dev: &(wgpu::Device, wgpu::Queue),
    r: &mut BeamRenderer,
    stage: &mut BeamStage,
    f: &VectorFrame<'_>,
    tau_ms: f32,
    color: VectorColor,
    size: (u32, u32),
) -> Vec<u8> {
    let (device, queue) = dev;
    if let Some(b) = stage.prepare(f, PIC, tau_ms, color) {
        r.submit(device, queue, b);
    }
    let mut encoder = device.create_command_encoder(&Default::default());
    let row = (size.0 * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * size.1),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let texture = r
        .render(device, queue, &mut encoder, size)
        .expect("a picture");
    assert_eq!(texture.format(), PICTURE);
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(size.1),
            },
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::Maintain::Wait);
    let data = slice.get_mapped_range();
    let mut out = Vec::with_capacity((size.0 * size.1 * 4) as usize);
    for y in 0..size.1 {
        let start = (y * row) as usize;
        out.extend_from_slice(&data[start..start + (size.0 * 4) as usize]);
    }
    out
}

fn px(img: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn save(name: &str, img: &[u8], size: (u32, u32)) {
    let Some(dir) = std::env::var_os("MIMIC_BEAM_PNG") else {
        return;
    };
    let path = std::path::Path::new(&dir).join(name);
    let file = std::fs::File::create(&path).expect("png file");
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(img).unwrap();
}

/// The brightest green along the line's cross-section through (x, y).
fn across(img: &[u8], size: (u32, u32), x: u32, y: u32) -> u8 {
    (y.saturating_sub(3)..(y + 4).min(size.1))
        .map(|yy| px(img, size.0, x, yy)[1])
        .max()
        .unwrap_or(0)
}

/// A test card: a long shallow diagonal (the case that breaks up when the
/// machine's raster is scaled down), a star of lines, two joined segments,
/// a dot the beam rests on and a row of dashes.
fn card() -> Vec<Segment> {
    let mut s = vec![seg(60, 100, 740, 140, 300)];
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::PI / 6.0;
        let (x, y) = (400.0 + 200.0 * a.cos(), 450.0 + 200.0 * a.sin());
        s.push(seg(400, 450, x as i32, y as i32, 90));
    }
    s.push(seg(100, 800, 300, 800, 90));
    s.push(seg(300, 800, 500, 800, 90));
    s.push(seg(650, 800, 650, 800, 40));
    for k in 0..10 {
        s.push(seg(100 + k * 60, 900, 130 + k * 60, 900, 14));
    }
    s
}

#[test]
fn lines_are_continuous_at_every_size_and_joins_are_even() {
    let Some(dev) = device() else {
        eprintln!("no graphics adapter: beam GPU test skipped");
        return;
    };
    let segs = card();
    for size in [(800, 1000), (517, 646), (360, 450), (1200, 1500)] {
        let mut r = BeamRenderer::new(&dev.0);
        let mut st = BeamStage::new();
        let img = draw(
            &dev,
            &mut r,
            &mut st,
            &frame(&segs, 1),
            0.0,
            VectorColor::Phosphor,
            size,
        );
        save(&format!("beam-{}x{}.png", size.0, size.1), &img, size);
        let sx = size.0 as f32 / PIC.0 as f32;
        let sy = size.1 as f32 / PIC.1 as f32;
        // Along the diagonal: every column lit, evenly.
        let lit: Vec<u8> = ((80.0 * sx) as u32..(720.0 * sx) as u32)
            .map(|x| {
                let t = (x as f32 / sx - 60.0) / 680.0;
                let y = ((100.0 + 40.0 * t) * sy).round() as u32;
                across(&img, size, x, y)
            })
            .collect();
        let (lo, hi) = (*lit.iter().min().unwrap(), *lit.iter().max().unwrap());
        assert!(lo > 60, "{size:?}: a gap in the diagonal (min {lo})");
        assert!(hi - lo < 50, "{size:?}: uneven diagonal ({lo}..{hi})");
        // The join at x 300 is as bright as the lines beside it.
        let y = (800.0 * sy).round() as u32;
        let at = |x: f32| across(&img, size, (x * sx).round() as u32, y);
        let (join, left, right) = (at(300.0), at(200.0), at(400.0));
        assert!(
            join.abs_diff(left) < 25 && join.abs_diff(right) < 25,
            "{size:?}: join {join}, beside {left}/{right}"
        );
        // The dot the beam rests on glows bright.
        assert!(at(650.0) > 150, "{size:?}: dot {}", at(650.0));
        // Between the dashes it is dark, on them lit.
        let dash_y = (900.0 * sy).round() as u32;
        let dash = |x: f32| across(&img, size, (x * sx).round() as u32, dash_y);
        assert!(dash(145.0) < 40, "{size:?}: between dashes {}", dash(145.0));
        assert!(dash(115.0) > 60, "{size:?}: on a dash {}", dash(115.0));
    }
}

#[test]
fn the_afterglow_fades_and_colour_and_overlay_apply() {
    let Some(dev) = device() else {
        eprintln!("no graphics adapter: beam GPU test skipped");
        return;
    };
    let size = (400, 500);
    let segs = card();
    let mut r = BeamRenderer::new(&dev.0);
    let mut st = BeamStage::new();
    let first = draw(
        &dev,
        &mut r,
        &mut st,
        &frame(&segs, 1),
        60.0,
        VectorColor::Phosphor,
        size,
    );
    let y = 400;
    let on = across(&first, size, 100, y);
    let mut last = on;
    for n in 2..6 {
        let img = draw(
            &dev,
            &mut r,
            &mut st,
            &frame(&[], n),
            60.0,
            VectorColor::Phosphor,
            size,
        );
        if n == 2 {
            save("beam-afterglow.png", &img, size);
        }
        let now = across(&img, size, 100, y);
        assert!(now < last || now == 0, "frame {n}: {now} after {last}");
        if n == 2 {
            assert!(now > 10, "the glow shows in the next frame ({now})");
        }
        last = now;
    }
    // Paused: the same frame again gives the same picture.
    let a = draw(
        &dev,
        &mut r,
        &mut st,
        &frame(&[], 5),
        60.0,
        VectorColor::Phosphor,
        size,
    );
    let b = draw(
        &dev,
        &mut r,
        &mut st,
        &frame(&[], 5),
        60.0,
        VectorColor::Phosphor,
        size,
    );
    assert_eq!(a, b);

    // Amber lines.
    let mut r = BeamRenderer::new(&dev.0);
    let mut st = BeamStage::new();
    let amber = draw(
        &dev,
        &mut r,
        &mut st,
        &frame(&segs, 1),
        0.0,
        VectorColor::Amber,
        size,
    );
    save("beam-amber.png", &amber, size);
    let p = px(&amber, size.0, 200, 400);
    assert!(p[0] > p[1] && p[1] > p[2], "amber {p:?}");

    // A red sheet over the left half.
    let ov = Overlay {
        width: 2,
        height: 1,
        rgba: vec![255, 0, 0, 255, 0, 0, 0, 0],
    };
    let (device, queue) = (&dev.0, &dev.1);
    let mut r = BeamRenderer::new(device);
    r.set_overlay(device, queue, Some(&ov));
    let mut st = BeamStage::new();
    let img = draw(
        &dev,
        &mut r,
        &mut st,
        &frame(&segs, 1),
        0.0,
        VectorColor::Phosphor,
        size,
    );
    save("beam-overlay.png", &img, size);
    let left = px(&img, size.0, 100, 400);
    assert!(left[0] > 100 && left[1] < 10, "through red: {left:?}");
    let dark = px(&img, size.0, 20, 20);
    assert!(
        dark[0] > 0 && dark[1] == 0,
        "the sheet in the room's light: {dark:?}"
    );
    let right = px(&img, size.0, 275, 225);
    assert!(right[1] > 100, "clear: {right:?}");
}
