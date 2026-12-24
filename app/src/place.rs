//! Where the window goes. Kept apart from Windows so it can be tested with any set of screens:
//! `rustc --edition 2021 --test app/src/place.rs -o place && ./place`

/// `[x, y, width, height]` in pixels: against the right edge of a screen's work area, centred in height.
/// `work` is `[left, top, right, bottom]`; screens left of or above the main one have negative numbers.
pub fn at_right_edge([left, top, right, bottom]: [i32; 4], scale: f64, width: f64, height: f64) -> [i32; 4] {
    let w = ((width * scale).round() as i32).min(right - left);
    let h = ((height * scale).round() as i32).min(bottom - top);
    [right - w, top + (bottom - top - h) / 2, w, h]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_on_its_own_screen() {
        // Main, left of it, right of it, above it, below it, turned upright, small; at every usual scale
        let screens = [[0, 0, 1920, 1040], [-2560, -200, 0, 1200], [1920, 0, 5760, 2120], [0, -1080, 1920, -40], [300, 1080, 1666, 1808], [-1080, -400, 0, 1480], [0, 0, 1024, 728]];
        for k in screens {
            for s in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
                let [x, y, w, h] = at_right_edge(k, s, 384.0, 584.0);
                assert_eq!(x + w, k[2], "right edge {k:?} {s}");
                assert!(x >= k[0] && y >= k[1] && y + h <= k[3], "inside {k:?} {s}");
                assert!(((y - k[1]) - (k[3] - y - h)).abs() <= 1, "centred {k:?} {s}");
            }
        }
    }
}
