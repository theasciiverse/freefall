//! The mineshaft behind the menu: a square shaft turning slowly as you
//! fall, two half-block pixels to a cell.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

pub fn draw(area: Rect, buf: &mut Buffer, t: f32) {
    let (w, h) = (area.width as f32, area.height as f32 * 2.0);
    let (sin, cos) = (t * 0.12).sin_cos();
    // where the bottom of the shaft is, wandering a little
    let (cx, cy) = (w / 2.0 + (t * 0.31).sin() * w * 0.06, h / 2.0 + (t * 0.23).cos() * h * 0.08);
    let pixel = |px: f32, py: f32| {
        let (x, y) = ((px - cx) / h, (py - cy) / h);
        let (x, y) = (x * cos - y * sin, x * sin + y * cos);
        let r = x.abs().max(y.abs()).max(0.004);
        let depth = 0.5 / r;
        // the wall, and how far along it
        let (wall, along) = if x.abs() > y.abs() { (if x > 0.0 { 0 } else { 2 }, y / r) } else { (if y > 0.0 { 1 } else { 3 }, x / r) };
        let z = depth + t * 0.6;
        // Soft-edged panels, as wide an edge as a pixel covers, and none at
        // all far down: hard ones blink on and off as they go by.
        let blur = (depth * depth * 4.0 / h).max(0.04);
        let wave = |v: f32, e: f32| ((v * std::f32::consts::PI).sin() / (e * std::f32::consts::PI)).clamp(-1.0, 1.0);
        let detail = (1.0 - blur).clamp(0.0, 1.0);
        let panel = wave(z, blur) * wave((along + 1.0) * 2.0, 0.08) * detail * if wall & 1 == 0 { 1.0 } else { -1.0 };
        let fade = (1.0 / (1.0 + depth * 0.42)).min(1.0);
        // a lamp on every sixth ring of panels
        let ring = z - (z / 6.0).round() * 6.0;
        let soft = |v: f32, e: f32| (v / e + 0.5).clamp(0.0, 1.0);
        let lamp = soft(0.21 - ring.abs(), blur.max(0.08)) * soft(0.5 - along.abs(), 0.06) * detail;
        // its light on the walls, brightest beside it
        let near = (1.0 - ring.abs() / 3.0).powi(2);
        let k = fade * (0.76 + 0.09 * panel) * [0.95, 1.0, 0.8, 0.6][wall as usize];
        let mix = |stone: f32, light: f32| stone * k * (1.0 - lamp) + light * fade * lamp;
        let (r, g, b) = (mix(74.0 + 52.0 * near, 200.0), mix(62.0 + 26.0 * near, 138.0), mix(78.0, 56.0));
        // steps of six: fewer colors change, so fewer bytes are sent
        let q = |v: f32| ((v / 6.0).round() * 6.0).min(255.0) as u8;
        Color::Rgb(q(r), q(g), q(b))
    };
    for cy in 0..area.height {
        for cx in 0..area.width {
            let c = &mut buf[(area.x + cx, area.y + cy)];
            let x = cx as f32 + 0.5;
            c.set_char('▀').set_fg(pixel(x, cy as f32 * 2.0 + 0.5)).set_bg(pixel(x, cy as f32 * 2.0 + 1.5));
        }
    }
}
