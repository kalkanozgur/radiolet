//! The broadcasting tower, drawn by code for the tray, the panel and (from `build.rs`) the exe,
//! so there is no image file. Coordinates are on a 32 x 32 grid, as `[red, green, blue]`.

const WHITE: [u8; 3] = [255, 255, 255];
const BADGE: [u8; 3] = [32, 32, 36];
const BADGE_WAVES: [u8; 3] = [52, 199, 89];

#[derive(Clone, Copy)]
pub enum Style {
    /// One colour on nothing: the tray and the panel. No waves while stopped, so the state does
    /// not hang on colour alone.
    State { color: [u8; 3], waves: bool },
    /// White tower and green waves on a dark square: the exe and its shortcuts.
    #[allow(dead_code)] // only the build script draws it
    Badge,
}

fn distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Inside the mast: the dot on top, two legs and, when there is room, a crossbar.
fn tower(p: (f32, f32), small: bool) -> bool {
    let (dot, foot, half) = if small {
        (4.0, 8.0, 1.6)
    } else {
        (3.0, 9.0, 1.25)
    };
    (p.0 - 16.0).hypot(p.1 - 10.0) <= dot
        || [foot, 32.0 - foot]
            .iter()
            .any(|x| distance(p, (16.0, 12.0), (*x, 30.0)) <= half)
        || !small && distance(p, (12.0, 22.0), (20.0, 22.0)) <= half
}

/// Inside the arcs on both sides of the dot: 45 degrees up and down, with round ends.
fn waves(p: (f32, f32), small: bool) -> bool {
    let (radii, half): (&[f32], f32) = if small {
        (&[10.0], 1.6)
    } else {
        (&[7.0, 12.0], 1.25)
    };
    let (x, y) = ((p.0 - 16.0).abs(), (p.1 - 10.0).abs());
    radii.iter().any(|r| {
        if y <= x {
            (x.hypot(y) - r).abs() <= half
        } else {
            let end = r * std::f32::consts::FRAC_1_SQRT_2;
            (x - end).hypot(y - end) <= half
        }
    })
}

fn colour_at(p: (f32, f32), small: bool, style: Style) -> Option<[u8; 3]> {
    match style {
        Style::State { color, waves: on } => {
            (tower(p, small) || on && waves(p, small)).then_some(color)
        }
        Style::Badge => {
            // A square from 1 to 31 with corners of radius 7.
            let corner = |v: f32| ((v - 16.0).abs() - 8.0).max(0.0);
            if corner(p.0).hypot(corner(p.1)) > 7.0 {
                return None;
            }
            let inner = ((p.0 - 3.2) / 0.8, (p.1 - 4.0) / 0.8);
            Some(if tower(inner, small) {
                WHITE
            } else if waves(inner, small) {
                BADGE_WAVES
            } else {
                BADGE
            })
        }
    }
}

/// Top-down BGRA pixels of a `size` x `size` picture, smoothed with 4 x 4 samples a pixel.
/// The exe's badge below 24 pixels loses its crossbar and second wave; the tray icon keeps the
/// shape the panel shows.
pub fn draw(size: usize, style: Style) -> Vec<u8> {
    const N: usize = 4;
    let small = size < 24 && matches!(style, Style::Badge);
    let step = 32.0 / (size * N) as f32;
    let mut pixels = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (mut sum, mut hits) = ([0u32; 3], 0u32);
            for i in 0..N * N {
                let p = (
                    ((x * N + i % N) as f32 + 0.5) * step,
                    ((y * N + i / N) as f32 + 0.5) * step,
                );
                if let Some(c) = colour_at(p, small, style) {
                    hits += 1;
                    for (s, c) in sum.iter_mut().zip(c) {
                        *s += c as u32;
                    }
                }
            }
            let [r, g, b] = sum.map(|s| (s / hits.max(1)) as u8);
            pixels.extend([b, g, r, (hits * 255 / (N * N) as u32) as u8]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tower_and_waves() {
        let color = [255, 0, 0];
        let stopped = draw(
            32,
            Style::State {
                color,
                waves: false,
            },
        );
        let playing = draw(32, Style::State { color, waves: true });
        let alpha = |p: &[u8], x: usize, y: usize| p[(y * 32 + x) * 4 + 3];
        // The dot, a corner, and the outer wave on either side.
        assert_eq!(alpha(&stopped, 16, 10), 255);
        assert_eq!(alpha(&playing, 0, 0), 0);
        assert_eq!((alpha(&stopped, 28, 10), alpha(&playing, 28, 10)), (0, 255));
        assert_eq!(alpha(&playing, 3, 10), 255);
        assert_eq!(draw(16, Style::Badge).len(), 16 * 16 * 4);
        // The tray's 16 pixels have both waves too.
        let tray = draw(16, Style::State { color, waves: true });
        let at = |x: usize| tray[(5 * 16 + x) * 4 + 3];
        assert!(at(14) > 0 && at(11) > 0);
    }
}
