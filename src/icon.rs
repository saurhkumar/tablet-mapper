//! The app icon, drawn in code so the repository has no opaque image blobs.
//! Same picture as packaging/tablet-mapper.svg (64x64 units): two monitors
//! above a tablet with a pen.

/// A colour as 0xRRGGBB.
type Rgb = u32;

/// One shape of the icon, in 64x64 icon units.
enum Shape {
    /// Rounded rectangle.
    RoundRect {
        /// Left, top, width, height.
        rect: [f32; 4],
        /// Corner radius.
        radius: f32,
        /// Fill colour.
        color: Rgb,
    },
    /// Filled polygon.
    Polygon {
        /// Corner points, in order.
        points: &'static [[f32; 2]],
        /// Fill colour.
        color: Rgb,
    },
}

const SHAPES: &[Shape] = &[
    Shape::RoundRect { rect: [4.0, 6.0, 56.0, 32.0], radius: 3.0, color: 0x3d5afe },
    Shape::RoundRect { rect: [8.0, 10.0, 22.0, 24.0], radius: 1.5, color: 0xffffff },
    Shape::RoundRect { rect: [34.0, 10.0, 22.0, 24.0], radius: 1.5, color: 0xc5cae9 },
    Shape::RoundRect { rect: [10.0, 44.0, 44.0, 16.0], radius: 3.0, color: 0x263238 },
    Shape::RoundRect { rect: [14.0, 47.0, 36.0, 10.0], radius: 1.5, color: 0x455a64 },
    Shape::Polygon { points: &[[40.0, 56.0], [52.0, 42.0], [55.0, 45.0], [43.0, 59.0]], color: 0xffca28 },
    Shape::Polygon { points: &[[40.0, 56.0], [43.0, 59.0], [38.5, 60.5]], color: 0x263238 },
];

impl Shape {
    fn color(&self) -> Rgb {
        match self {
            Shape::RoundRect { color, .. } | Shape::Polygon { color, .. } => *color,
        }
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        match self {
            Shape::RoundRect { rect: [rx, ry, w, h], radius, .. } => {
                let dx = (rx + radius - x).max(x - (rx + w - radius)).max(0.0);
                let dy = (ry + radius - y).max(y - (ry + h - radius)).max(0.0);
                x >= *rx && x <= rx + w && y >= *ry && y <= ry + h && dx * dx + dy * dy <= radius * radius
            }
            Shape::Polygon { points, .. } => {
                // Even-odd ray casting.
                let mut inside = false;
                let mut j = points.len() - 1;
                for i in 0..points.len() {
                    let ([xi, yi], [xj, yj]) = (points[i], points[j]);
                    if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                        inside = !inside;
                    }
                    j = i;
                }
                inside
            }
        }
    }
}

/// Render the icon as `size` x `size` RGBA pixels (anti-aliased).
pub fn rgba(size: u32) -> Vec<u8> {
    const SAMPLES: u32 = 4; // 4x4 supersampling per pixel
    let scale = 64.0 / size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4]; // premultiplied r, g, b, a
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = (px as f32 + (sx as f32 + 0.5) / SAMPLES as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / SAMPLES as f32) * scale;
                    // Topmost shape wins (shapes are opaque).
                    if let Some(shape) = SHAPES.iter().rev().find(|s| s.contains(x, y)) {
                        let c = shape.color();
                        acc[0] += ((c >> 16) & 0xff) as f32;
                        acc[1] += ((c >> 8) & 0xff) as f32;
                        acc[2] += (c & 0xff) as f32;
                        acc[3] += 1.0;
                    }
                }
            }
            if acc[3] == 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let n = (SAMPLES * SAMPLES) as f32;
                out.extend_from_slice(&[
                    (acc[0] / acc[3]).round() as u8,
                    (acc[1] / acc[3]).round() as u8,
                    (acc[2] / acc[3]).round() as u8,
                    (acc[3] / n * 255.0).round() as u8,
                ]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_has_expected_pixels() {
        let px = super::rgba(64);
        assert_eq!(px.len(), 64 * 64 * 4);
        let at = |x: usize, y: usize| &px[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4];
        assert_eq!(at(0, 0), [0, 0, 0, 0]); // transparent corner
        assert_eq!(at(20, 20), [0xff, 0xff, 0xff, 0xff]); // left screen
        assert_eq!(at(5, 20), [0x3d, 0x5a, 0xfe, 0xff]); // monitor frame
    }
}
