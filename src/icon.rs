//! A faceted aperture at every icon scale. Coordinates are in a 2 × 2 square.
use iced::window;
use std::f32::consts::TAU;
fn pixel(x: f32, y: f32) -> [u8; 4] {
    let edge = ((x.abs() - 0.61).max(0.).hypot((y.abs() - 0.61).max(0.)) - 0.30)
        .max(x.abs().max(y.abs()) - 0.91);
    if edge > 0. {
        return [0; 4];
    }
    let angle = y.atan2(x) / TAU + 1.;
    let k = angle * 12.;
    let u = k.fract();
    let r = x.hypot(y) * ((u - 0.5) * TAU / 12.).cos();
    let mut color = [13., 24., 40.];
    let base = [
        [97., 239., 213.],
        [85., 182., 253.],
        [159., 149., 253.],
        [251., 167., 105.],
    ];
    if (0.27..0.72).contains(&r) && u > 0.026 {
        let i = k as usize % 12;
        let f = 0.62 + 0.43 * r + if u < (r - 0.27) / 0.45 { 0.12 } else { -0.08 };
        color = base[i / 3].map(|n| (n * f + 8.).min(255.));
    } else if edge > -0.014 {
        color = [51., 69., 80.]
    }
    [color[0] as u8, color[1] as u8, color[2] as u8, 255]
}
fn pixels(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let norm = |p: u32| (p as f32 + 0.5) * 2. / size as f32 - 1.;
            out.extend(pixel(norm(x), norm(y)))
        }
    }
    out
}
pub fn window_icon() -> Option<window::Icon> {
    window::icon::from_rgba(pixels(128), 128, 128).ok()
}
pub fn write(path: std::path::PathBuf) {
    let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), 1024, 1024);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&pixels(1024))
        .unwrap();
}
