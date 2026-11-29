use anyhow::bail;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

impl Rgba {
    pub fn parse(s: &str) -> anyhow::Result<Self> {
        let hex = s.strip_prefix('#').unwrap_or("");
        if !matches!(hex.len(), 6 | 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            bail!("\"{s}\" is not a color; use #rrggbb or #rrggbbaa");
        }
        let byte =
            |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).expect("checked hex") as f64 / 255.0;
        Ok(Self {
            r: byte(0),
            g: byte(2),
            b: byte(4),
            a: if hex.len() == 8 { byte(6) } else { 1.0 },
        })
    }

    pub fn to_hex(self) -> String {
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut s = format!(
            "#{:02x}{:02x}{:02x}",
            byte(self.r),
            byte(self.g),
            byte(self.b)
        );
        if byte(self.a) != 255 {
            s.push_str(&format!("{:02x}", byte(self.a)));
        }
        s
    }
}

pub fn mix(a: &str, b: &str, t: f64) -> anyhow::Result<String> {
    let (a, b) = (Rgba::parse(a)?, Rgba::parse(b)?);
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: f64, y: f64| x + (y - x) * t;
    Ok(Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
    .to_hex())
}

pub fn lighten(c: &str, amount: f64) -> anyhow::Result<String> {
    shift_lightness(c, amount)
}

pub fn darken(c: &str, amount: f64) -> anyhow::Result<String> {
    shift_lightness(c, -amount)
}

pub fn alpha(c: &str, a: f64) -> anyhow::Result<String> {
    Ok(Rgba {
        a: a.clamp(0.0, 1.0),
        ..Rgba::parse(c)?
    }
    .to_hex())
}

/// WCAG relative luminance, 0 for black and 1 for white.
pub fn luminance(c: &str) -> anyhow::Result<f64> {
    let c = Rgba::parse(c)?;
    let lin = |v: f64| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Ok(0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b))
}

fn shift_lightness(c: &str, delta: f64) -> anyhow::Result<String> {
    let c = Rgba::parse(c)?;
    let (h, s, l) = to_hsl(c.r, c.g, c.b);
    let (r, g, b) = from_hsl(h, s, (l + delta).clamp(0.0, 1.0));
    Ok(Rgba { r, g, b, a: c.a }.to_hex())
}

fn to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn from_hsl(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (r + m, g + m, b + m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_halfway_is_mid_gray() {
        assert_eq!(mix("#000000", "#ffffff", 0.5).unwrap(), "#808080");
    }

    #[test]
    fn alpha_adds_channel() {
        assert_eq!(alpha("#ff0000", 0.5).unwrap(), "#ff000080");
        assert_eq!(alpha("#ff000080", 1.0).unwrap(), "#ff0000");
    }

    #[test]
    fn lighten_and_darken() {
        assert_eq!(lighten("#000000", 0.5).unwrap(), "#808080");
        assert_eq!(darken("#ffffff", 1.0).unwrap(), "#000000");
        assert_eq!(lighten("#336699", 0.0).unwrap(), "#336699");
        assert_eq!(darken("#ff000080", 0.0).unwrap(), "#ff000080");
    }

    #[test]
    fn luminance_extremes() {
        assert_eq!(luminance("#000000").unwrap(), 0.0);
        assert!((luminance("#ffffff").unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn invalid_color_is_named() {
        let err = lighten("red", 0.1).unwrap_err().to_string();
        assert!(err.contains("\"red\""), "{err}");
        assert!(Rgba::parse("#12345").is_err());
        assert!(Rgba::parse("#gggggg").is_err());
    }
}
