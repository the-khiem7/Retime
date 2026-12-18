//! The first window size: the preferred size of the layout, but never larger than the screen the
//! window opens on. At a large display scale (175 percent on a 1920x1080 screen) the preferred
//! 1380x720 logical pixels and even the 1300x600 minimum are larger than the screen.

/// Logical pixels kept free for the taskbar and the window frame below and above the window.
pub const VERTICAL_MARGIN: f32 = 80.0;
/// Logical pixels kept free at the left and right of the window.
pub const HORIZONTAL_MARGIN: f32 = 24.0;

/// The size and the minimum size the window should use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub width: f32,
    pub height: f32,
    pub min_width: f32,
    pub min_height: f32,
    /// True when the screen is smaller than the preferred size and the window was made smaller.
    pub shrunk: bool,
}

/// Fits `preferred` and `minimum` (logical pixels) into a screen of `screen` logical pixels.
/// The minimum only goes down as far as the screen needs; it never grows above the given minimum.
pub fn fit(preferred: (f32, f32), minimum: (f32, f32), screen: (f32, f32)) -> Fit {
    let avail_w = (screen.0 - HORIZONTAL_MARGIN).max(320.0);
    let avail_h = (screen.1 - VERTICAL_MARGIN).max(240.0);
    let width = preferred.0.min(avail_w);
    let height = preferred.1.min(avail_h);
    Fit {
        width,
        height,
        min_width: minimum.0.min(width),
        min_height: minimum.1.min(height),
        shrunk: width < preferred.0 || height < preferred.1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREF: (f32, f32) = (1380.0, 720.0);
    const MIN: (f32, f32) = (1300.0, 600.0);

    /// A 1920x1080 screen at a scale factor, in logical pixels.
    fn screen(scale: f32) -> (f32, f32) {
        (1920.0 / scale, 1080.0 / scale)
    }

    #[test]
    fn a_large_screen_keeps_the_preferred_size() {
        let f = fit(PREF, MIN, screen(1.0));
        assert_eq!(
            (f.width, f.height, f.min_width, f.min_height),
            (1380.0, 720.0, 1300.0, 600.0)
        );
        assert!(!f.shrunk);
    }

    #[test]
    fn at_175_percent_the_window_fits_the_screen() {
        let s = screen(1.75);
        let f = fit(PREF, MIN, s);
        assert!(f.shrunk);
        assert!(
            f.width <= s.0 - HORIZONTAL_MARGIN && f.height <= s.1 - VERTICAL_MARGIN,
            "{f:?}"
        );
        assert!(f.min_width <= f.width && f.min_height <= f.height, "{f:?}");
        // In physical pixels the window stays inside the 1920x1080 screen.
        assert!(f.width * 1.75 <= 1920.0 && f.height * 1.75 <= 1080.0, "{f:?}");
    }

    #[test]
    fn at_125_percent_the_preferred_size_still_fits() {
        // 1536x864 logical pixels hold 1380x720 with the margins.
        let f = fit(PREF, MIN, screen(1.25));
        assert!(!f.shrunk, "{f:?}");
        assert_eq!((f.width, f.height), PREF);
    }

    #[test]
    fn at_150_percent_both_sides_shrink_and_the_minimum_follows() {
        let f = fit(PREF, MIN, screen(1.5));
        assert!(f.shrunk);
        assert!(f.width * 1.5 <= 1920.0 && f.height * 1.5 <= 1080.0, "{f:?}");
        assert!(f.min_width < 1300.0 && f.min_height <= f.height, "{f:?}");
    }

    #[test]
    fn a_tiny_screen_never_gives_a_negative_or_zero_size() {
        let f = fit(PREF, MIN, (200.0, 100.0));
        assert!(f.width >= 320.0 && f.height >= 240.0, "{f:?}");
    }
}
