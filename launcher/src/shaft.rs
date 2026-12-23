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
        let z = depth + t * 1.6;
        let panel = (z.floor() as i32 + ((along + 1.0) * 2.0).floor() as i32 + wall) & 1;
        let fade = (1.0 / (1.0 + depth * 0.42)).min(1.0);
        // a lamp on every sixth ring of panels
        let lamp = (z / 6.0).fract() < 0.07 && along.abs() < 0.5;
        let near = 1.0 - ((z / 6.0).fract() - 0.03).abs().min(1.0);
        let (r, g, b) = if lamp { (255.0, 176.0, 72.0) } else { (74.0 + 52.0 * near, 62.0 + 26.0 * near, 78.0) };
        let k = fade * if lamp { 1.0 } else { [0.62, 0.9][panel as usize] * [0.95, 1.0, 0.8, 0.6][wall as usize] };
        // steps of six: fewer colours change, so fewer bytes are sent
        let q = |v: f32| ((v * k / 6.0).round() * 6.0).min(255.0) as u8;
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
