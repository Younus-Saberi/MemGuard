//! Tray icon rendering (ports New-TrayIcon): 32x32 solid color + white RAM% text.
//!
//! Hand-coded 3x5 pixel font so no font-rendering dependency is needed.

/// RGB colors matching the PS version.
pub fn color_for_pressure(p: crate::pressure::Pressure) -> (u8, u8, u8) {
    match p {
        crate::pressure::Pressure::Low => (46, 139, 87), // SeaGreen
        crate::pressure::Pressure::Medium => (255, 140, 0), // DarkOrange
        crate::pressure::Pressure::High => (178, 34, 34), // Firebrick
    }
}

fn glyph(c: char) -> [u8; 5] {
    // Each entry = one row of 3 pixels, MSB-first (e.g. 0b111 = all lit).
    match c {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '%' => [0b101, 0b001, 0b010, 0b100, 0b101],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        _ => [0, 0, 0, 0, 0],
    }
}

/// Render 32x32 RGBA. Returns raw RGBA bytes.
pub fn render_rgba(text: &str, rgb: (u8, u8, u8)) -> Vec<u8> {
    const W: usize = 32;
    const H: usize = 32;
    let mut px = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) * 4;
            px[i] = rgb.0;
            px[i + 1] = rgb.1;
            px[i + 2] = rgb.2;
            px[i + 3] = 255;
        }
    }

    let chars: Vec<char> = text.chars().collect();
    let n = chars.len().max(1);
    // scale so the whole string fits: each glyph 3px + 1px gap.
    let scale: usize = if n <= 2 { 4 } else { 3 };
    let total_w = n * 3 * scale + (n.saturating_sub(1)) * scale;
    let mut cx = (W.saturating_sub(total_w)) / 2;
    let top = (H.saturating_sub(5 * scale)) / 2 + 1;

    for c in chars {
        let g = glyph(c);
        for (row, bits) in g.iter().enumerate() {
            for col in 0..3 {
                if (bits >> (2 - col)) & 1 == 1 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let x = cx + col * scale + dx;
                            let y = top + row * scale + dy;
                            if x < W && y < H {
                                let i = (y * W + x) * 4;
                                px[i] = 255;
                                px[i + 1] = 255;
                                px[i + 2] = 255;
                                px[i + 3] = 255;
                            }
                        }
                    }
                }
            }
        }
        cx += 3 * scale + scale;
    }
    px
}

pub fn make_icon(text: &str, rgb: (u8, u8, u8)) -> Option<tray_icon::Icon> {
    let rgba = render_rgba(text, rgb);
    tray_icon::Icon::from_rgba(rgba, 32, 32).ok()
}
