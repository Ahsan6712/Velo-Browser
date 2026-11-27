// Perceptual OKLab / sRGB Color Space, WCAG 2.1 Contrast & Liquid-Glass Theme Engine in Rust.
// Powers adaptive accent palettes, accessible text foreground selection, and workspace surface tokens.

use std::fmt::Write as _;

use crate::json::write_escaped_json_string;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct OkLab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

#[inline]
fn parse_hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[inline]
fn parse_hex_byte(hi: u8, lo: u8) -> Option<u8> {
    Some((parse_hex_nibble(hi)? << 4) | parse_hex_nibble(lo)?)
}

/// Parses CSS hex (`#RGB`, `#RRGGBB`, `#RRGGBBAA`), `rgb(...)`, `rgba(...)`, or named Chrome group colors.
pub fn parse_css_color(input: &str) -> Option<Rgba> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    if let Some(hex) = s.strip_prefix('#') {
        let bytes = hex.as_bytes();
        return match bytes.len() {
            3 => {
                let r = parse_hex_nibble(bytes[0])?;
                let g = parse_hex_nibble(bytes[1])?;
                let b = parse_hex_nibble(bytes[2])?;
                Some(Rgba {
                    r: (r << 4) | r,
                    g: (g << 4) | g,
                    b: (b << 4) | b,
                    a: 255,
                })
            }
            6 => Some(Rgba {
                r: parse_hex_byte(bytes[0], bytes[1])?,
                g: parse_hex_byte(bytes[2], bytes[3])?,
                b: parse_hex_byte(bytes[4], bytes[5])?,
                a: 255,
            }),
            8 => Some(Rgba {
                r: parse_hex_byte(bytes[0], bytes[1])?,
                g: parse_hex_byte(bytes[2], bytes[3])?,
                b: parse_hex_byte(bytes[4], bytes[5])?,
                a: parse_hex_byte(bytes[6], bytes[7])?,
            }),
            _ => None,
        };
    }

    let lower = s.to_ascii_lowercase();
    match lower.as_str() {
        "accentcolor" | "blue" => return Some(Rgba { r: 26, g: 115, b: 232, a: 255 }),
        "red" => return Some(Rgba { r: 217, g: 48, b: 37, a: 255 }),
        "yellow" => return Some(Rgba { r: 249, g: 171, b: 0, a: 255 }),
        "green" => return Some(Rgba { r: 24, g: 128, b: 56, a: 255 }),
        "pink" => return Some(Rgba { r: 208, g: 24, b: 132, a: 255 }),
        "purple" => return Some(Rgba { r: 147, g: 52, b: 230, a: 255 }),
        "cyan" => return Some(Rgba { r: 0, g: 123, b: 131, a: 255 }),
        "orange" => return Some(Rgba { r: 232, g: 113, b: 10, a: 255 }),
        "gray" | "grey" => return Some(Rgba { r: 95, g: 99, b: 104, a: 255 }),
        _ => {}
    }

    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let r = parts[0].parse::<f32>().ok()?.clamp(0.0, 255.0).round() as u8;
            let g = parts[1].parse::<f32>().ok()?.clamp(0.0, 255.0).round() as u8;
            let b = parts[2].parse::<f32>().ok()?.clamp(0.0, 255.0).round() as u8;
            let a = if parts.len() >= 4 {
                let raw_a = parts[3];
                if let Some(pct) = raw_a.strip_suffix('%') {
                    (pct.parse::<f32>().ok()?.clamp(0.0, 100.0) * 2.55).round() as u8
                } else {
                    let v = raw_a.parse::<f32>().ok()?;
                    if v <= 1.0 {
                        (v.clamp(0.0, 1.0) * 255.0).round() as u8
                    } else {
                        v.clamp(0.0, 255.0).round() as u8
                    }
                }
            } else {
                255
            };
            return Some(Rgba { r, g, b, a });
        }
    }

    None
}

#[inline]
fn srgb_to_linear(c: u8) -> f32 {
    let x = (c as f32) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(x: f32) -> u8 {
    let clamped = x.clamp(0.0, 1.0);
    let encoded = if clamped <= 0.0031308 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

impl Rgba {
    pub fn to_oklab(self) -> OkLab {
        let r = srgb_to_linear(self.r);
        let g = srgb_to_linear(self.g);
        let b = srgb_to_linear(self.b);

        let l = (0.41222147 * r + 0.53633255 * g + 0.051445995 * b).cbrt();
        let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
        let s = (0.08830246 * r + 0.28171885 * g + 0.6299787 * b).cbrt();

        OkLab {
            l: 0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
            a: 1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
            b: 0.025904037 * l + 0.78277177 * m - 0.80867577 * s,
        }
    }

    /// WCAG 2.1 relative luminance in `[0.0, 1.0]`.
    pub fn relative_luminance(self) -> f32 {
        0.2126 * srgb_to_linear(self.r)
            + 0.7152 * srgb_to_linear(self.g)
            + 0.0722 * srgb_to_linear(self.b)
    }

    pub fn contrast_ratio(self, other: Self) -> f32 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (bright + 0.05) / (dark + 0.05)
    }

    pub fn to_hex_rgb(self) -> String {
        let mut s = String::with_capacity(7);
        let _ = write!(s, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b);
        s
    }
}

impl OkLab {
    pub fn to_rgba(self, alpha: u8) -> Rgba {
        let l_ = self.l + 0.39633778 * self.a + 0.21580376 * self.b;
        let m_ = self.l - 0.105561346 * self.a - 0.06385417 * self.b;
        let s_ = self.l - 0.08948418 * self.a - 1.2914855 * self.b;

        let l = l_ * l_ * l_;
        let m = m_ * m_ * m_;
        let s = s_ * s_ * s_;

        let r = 4.0767417 * l - 3.3077116 * m + 0.23096994 * s;
        let g = -1.268438 * l + 2.6097574 * m - 0.34131938 * s;
        let b = -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s;

        Rgba {
            r: linear_to_srgb(r),
            g: linear_to_srgb(g),
            b: linear_to_srgb(b),
            a: alpha,
        }
    }

    pub fn with_lightness_and_chroma_scale(self, target_l: f32, chroma_scale: f32) -> Self {
        Self {
            l: target_l.clamp(0.0, 1.0),
            a: self.a * chroma_scale,
            b: self.b * chroma_scale,
        }
    }
}

/// Computes harmonious light/dark theme tokens and WCAG-accessible foreground colors in OKLab space.
pub fn compute_theme_tokens_json_str(accent_str: &str, is_dark: bool) -> String {
    let base = parse_css_color(accent_str).unwrap_or(Rgba {
        r: 26,
        g: 115,
        b: 232,
        a: 255,
    });
    let lab = base.to_oklab();

    let primary = if is_dark {
        lab.with_lightness_and_chroma_scale(lab.l.max(0.72), 0.92)
            .to_rgba(255)
    } else {
        lab.with_lightness_and_chroma_scale(lab.l.clamp(0.45, 0.58), 1.0)
            .to_rgba(255)
    };

    let surface_tint = if is_dark {
        lab.with_lightness_and_chroma_scale(0.20, 0.28).to_rgba(255)
    } else {
        lab.with_lightness_and_chroma_scale(0.96, 0.18).to_rgba(255)
    };

    let border_tint = if is_dark {
        lab.with_lightness_and_chroma_scale(0.36, 0.45).to_rgba(255)
    } else {
        lab.with_lightness_and_chroma_scale(0.84, 0.35).to_rgba(255)
    };

    let white = Rgba { r: 255, g: 255, b: 255, a: 255 };
    let near_black = Rgba { r: 32, g: 33, b: 36, a: 255 };
    let on_primary = if primary.contrast_ratio(near_black) >= primary.contrast_ratio(white) {
        near_black
    } else {
        white
    };
    let contrast = primary.contrast_ratio(on_primary);

    let mut out = String::with_capacity(160);
    out.push_str("{\"primary\":");
    write_escaped_json_string(&mut out, &primary.to_hex_rgb());
    out.push_str(",\"onPrimary\":");
    write_escaped_json_string(&mut out, &on_primary.to_hex_rgb());
    out.push_str(",\"surfaceTint\":");
    write_escaped_json_string(&mut out, &surface_tint.to_hex_rgb());
    out.push_str(",\"borderTint\":");
    write_escaped_json_string(&mut out, &border_tint.to_hex_rgb());
    let _ = write!(out, ",\"contrastRatio\":{:.2}}}", contrast);
    out
}
