//! The game strip: a small see-through bar with CPU, GPU and RAM use that
//! sits in one corner of the screen while you play.
//!
//! It is a normal window on top of the others, so it shows over games in
//! windowed or borderless fullscreen only. It never hooks into a game and
//! needs no driver. This file only holds the rules: which corners exist and
//! where on the screen a corner is. The app in `src-tauri/src` opens it.

/// Strip size in logical pixels (before Windows' display scaling).
pub const WIDTH: f64 = 300.0;
pub const HEIGHT: f64 = 30.0;
/// Gap between the strip and the screen edge, in logical pixels.
pub const MARGIN: f64 = 12.0;

/// Which corner of the screen the strip sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Reads the corner name the screen sends (`topLeft`...). Anything else is
/// `None`, so a bad value can't move the strip off screen.
pub fn parse_corner(name: &str) -> Option<Corner> {
    match name {
        "topLeft" => Some(Corner::TopLeft),
        "topRight" => Some(Corner::TopRight),
        "bottomLeft" => Some(Corner::BottomLeft),
        "bottomRight" => Some(Corner::BottomRight),
        _ => None,
    }
}

/// The usable part of a screen (without the taskbar), in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Where the strip's top-left point goes, in physical pixels.
///
/// `scale` is Windows' display scaling (1.0 = 100%). The strip always stays
/// inside `area`, even on a screen smaller than the strip.
pub fn place(corner: Corner, area: Area, scale: f64) -> (i32, i32) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let w = (WIDTH * scale).round() as i64;
    let h = (HEIGHT * scale).round() as i64;
    let m = (MARGIN * scale).round() as i64;
    let (ax, ay) = (area.x as i64, area.y as i64);
    let (aw, ah) = (area.width as i64, area.height as i64);

    let left = ax + m;
    let right = ax + aw - w - m;
    let top = ay + m;
    let bottom = ay + ah - h - m;
    let (x, y) = match corner {
        Corner::TopLeft => (left, top),
        Corner::TopRight => (right, top),
        Corner::BottomLeft => (left, bottom),
        Corner::BottomRight => (right, bottom),
    };
    // Too small a screen: keep it inside, starting at the area's edge.
    let x = x.min(ax + aw - w).max(ax);
    let y = y.min(ay + ah - h).max(ay);
    (x as i32, y as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: Area = Area { x: 0, y: 0, width: 1920, height: 1040 };

    #[test]
    fn reads_the_four_corners_and_nothing_else() {
        assert_eq!(parse_corner("topLeft"), Some(Corner::TopLeft));
        assert_eq!(parse_corner("topRight"), Some(Corner::TopRight));
        assert_eq!(parse_corner("bottomLeft"), Some(Corner::BottomLeft));
        assert_eq!(parse_corner("bottomRight"), Some(Corner::BottomRight));
        for bad in ["", "TopLeft", "center", "top-left", "topRight "] {
            assert_eq!(parse_corner(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn top_right_is_the_default() {
        assert_eq!(Corner::default(), Corner::TopRight);
    }

    #[test]
    fn places_each_corner_with_a_margin() {
        assert_eq!(place(Corner::TopLeft, FHD, 1.0), (12, 12));
        assert_eq!(place(Corner::TopRight, FHD, 1.0), (1920 - 300 - 12, 12));
        assert_eq!(place(Corner::BottomLeft, FHD, 1.0), (12, 1040 - 30 - 12));
        assert_eq!(place(Corner::BottomRight, FHD, 1.0), (1608, 998));
    }

    #[test]
    fn follows_display_scaling() {
        // 150%: strip is 450 x 45, margin 18.
        assert_eq!(place(Corner::TopRight, FHD, 1.5), (1920 - 450 - 18, 18));
        assert_eq!(place(Corner::BottomLeft, FHD, 1.5), (18, 1040 - 45 - 18));
    }

    #[test]
    fn works_on_a_second_screen_left_of_the_main_one() {
        let left = Area { x: -1280, y: 100, width: 1280, height: 984 };
        assert_eq!(place(Corner::TopLeft, left, 1.0), (-1268, 112));
        assert_eq!(place(Corner::BottomRight, left, 1.0), (-312, 1042));
    }

    #[test]
    fn stays_on_a_tiny_screen() {
        let tiny = Area { x: 0, y: 0, width: 200, height: 20 };
        for c in [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight] {
            assert_eq!(place(c, tiny, 1.0), (0, 0), "{c:?}");
        }
    }

    #[test]
    fn a_broken_scale_counts_as_100_percent() {
        for s in [0.0, -2.0, f64::NAN, f64::INFINITY] {
            assert_eq!(place(Corner::TopLeft, FHD, s), (12, 12));
        }
    }
}
