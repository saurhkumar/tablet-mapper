//! The app icon, drawn in code so the repository has no opaque image blobs.
//! Same picture as packaging/tablet-mapper.svg (64x64 units): two monitors
//! above a tablet with a pen.

/// A colour as 0xRRGGBB.
type Rgb = u32;

/// How a shape is filled.
#[derive(Clone, Copy)]
enum Fill {
    /// One colour.
    Solid(Rgb),
    /// Top-to-bottom gradient across the shape.
    Vertical {
        /// Colour at the top edge.
        top: Rgb,
        /// Colour at the bottom edge.
        bottom: Rgb,
    },
}

/// One shape of the icon, in 64x64 icon units.
enum Shape {
    /// Rounded rectangle.
    RoundRect {
        /// Left, top, width, height.
        rect: [f32; 4],
        /// Corner radius.
        radius: f32,
        /// How it is filled.
        fill: Fill,
    },
    /// Filled polygon.
    Polygon {
        /// Corner points, in order.
        points: &'static [[f32; 2]],
        /// Fill colour.
        color: Rgb,
    },
}

const fn rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: Rgb) -> Shape {
    Shape::RoundRect { rect: [x, y, w, h], radius, fill: Fill::Solid(color) }
}

/// Same shapes as packaging/tablet-mapper.svg, bottom to top.
const SHAPES: &[Shape] = &[
    // Tile.
    Shape::RoundRect {
        rect: [4.0, 4.0, 56.0, 56.0],
        radius: 13.0,
        fill: Fill::Vertical { top: 0x5fa58c, bottom: 0x3a7491 },
    },
    // Mapping beam: tablet area to the chosen monitor.
    Shape::Polygon { points: &[[12.5, 25.0], [29.5, 25.0], [48.0, 39.0], [16.0, 39.0]], color: 0x9fd0c0 },
    // Monitors: chosen (bright) and other (dim).
    rect(11.0, 12.0, 20.0, 13.0, 2.0, 0xffffff),
    rect(34.0, 12.0, 20.0, 13.0, 2.0, 0xbfdcd6),
    // Tablet and its active area.
    rect(11.0, 36.0, 42.0, 19.0, 3.5, 0x1d2a30),
    rect(15.0, 39.0, 34.0, 13.0, 1.5, 0x2f4650),
    // Pen: body, wooden tip, lead.
    Shape::Polygon { points: &[[36.0, 49.0], [48.0, 30.0], [52.0, 32.5], [40.0, 51.5]], color: 0xffca28 },
    Shape::Polygon { points: &[[36.0, 49.0], [40.0, 51.5], [34.2, 55.0]], color: 0xf4f1ea },
    Shape::Polygon { points: &[[35.3, 53.3], [36.4, 54.0], [34.2, 55.0]], color: 0x1d2a30 },
];

impl Shape {
    /// Colour of the shape at height `y`.
    fn color_at(&self, y: f32) -> Rgb {
        match self {
            Shape::Polygon { color, .. } | Shape::RoundRect { fill: Fill::Solid(color), .. } => *color,
            Shape::RoundRect { rect: [_, top_y, _, h], fill: Fill::Vertical { top, bottom }, .. } => {
                let t = ((y - top_y) / h).clamp(0.0, 1.0);
                let mix = |shift: u32| {
                    let (a, b) = (((top >> shift) & 0xff) as f32, ((bottom >> shift) & 0xff) as f32);
                    ((a + (b - a) * t).round() as u32) << shift
                };
                mix(16) | mix(8) | mix(0)
            }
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
                        let c = shape.color_at(y);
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
        assert_eq!(at(20, 18), [0xff, 0xff, 0xff, 0xff]); // chosen monitor
        assert_eq!(at(25, 50)[..3], [0x2f, 0x46, 0x50]); // tablet active area
        let (top, bottom) = (at(32, 6), at(32, 58)); // gradient tile
        assert!(top[1] > bottom[1] && top[2] < bottom[2], "{top:?} {bottom:?}");
    }
}
