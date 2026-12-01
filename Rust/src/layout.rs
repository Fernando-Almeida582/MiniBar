#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl Rect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }
    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub x: i32,
    pub width: i32,
}
pub fn uniform_scale(
    dpi: f64,
    maximum: f64,
    base_height: f64,
    taskbar_height: i32,
    enabled: bool,
    floating: bool,
) -> f64 {
    if !enabled || floating || dpi <= 0. || base_height <= 0. {
        return dpi.max(1.);
    }
    let mut extra = (maximum / dpi).max(1.);
    if taskbar_height > 0 {
        extra = extra.min(((taskbar_height as f64 - 4.) / (base_height * dpi)).max(1.));
    }
    dpi * extra
}
#[cfg(test)]
mod uniform_tests {
    use super::uniform_scale;
    #[test]
    fn mixed_dpi_matches_dotnet_physical_size() {
        assert_eq!(uniform_scale(1., 1.25, 35., 48, true, false), 1.25);
        assert_eq!(uniform_scale(1.25, 1.25, 35., 60, true, false), 1.25);
    }
    #[test]
    fn respects_bar_and_opt_out() {
        assert!(35. * uniform_scale(1., 2., 35., 48, true, false) <= 44.001);
        assert_eq!(uniform_scale(1., 1.25, 35., 48, false, false), 1.);
        assert_eq!(uniform_scale(1., 1.25, 35., 48, true, true), 1.);
    }
}
pub fn covers(window: Rect, screen: Rect) -> bool {
    window.width() > 0
        && window.height() > 0
        && screen.width() > 0
        && screen.height() > 0
        && window.left as i64 <= screen.left as i64 + 2
        && window.top as i64 <= screen.top as i64 + 2
        && window.right as i64 >= screen.right as i64 - 2
        && window.bottom as i64 >= screen.bottom as i64 - 2
}
pub fn choose(
    left: i32,
    right: i32,
    occupied: &[(i32, i32)],
    requested: i32,
    minimum: i32,
    margin: i32,
    dock_right: bool,
) -> Option<Slot> {
    if dock_right {
        let reflected: Vec<_> = occupied
            .iter()
            .map(|&(l, r)| (r.saturating_neg(), l.saturating_neg()))
            .collect();
        return choose(
            right.saturating_neg(),
            left.saturating_neg(),
            &reflected,
            requested,
            minimum,
            margin,
            false,
        )
        .map(|s| Slot {
            x: s.x.saturating_neg().saturating_sub(s.width),
            width: s.width,
        });
    }
    let mut blocks = occupied.to_vec();
    blocks.sort_unstable();
    let mut cursor = left;
    for (l, r) in blocks {
        let end = l.saturating_sub(margin).clamp(left, right);
        let width = end.saturating_sub(cursor);
        if width >= minimum {
            return Some(Slot {
                x: cursor,
                width: width.min(requested),
            });
        }
        cursor = cursor.max(r.saturating_add(margin).min(right));
    }
    let width = right - cursor;
    (width >= minimum).then_some(Slot {
        x: cursor,
        width: width.min(requested),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spaces() {
        assert_eq!(
            choose(0, 1200, &[(400, 900)], 600, 250, 8, false),
            Some(Slot { x: 0, width: 392 })
        );
        assert_eq!(
            choose(0, 1200, &[(400, 900)], 600, 250, 8, true),
            Some(Slot { x: 908, width: 292 })
        );
        assert!(choose(0, 1200, &[(100, 1100)], 600, 250, 8, false).is_none());
    }
    #[test]
    fn fullscreen() {
        let s = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert!(covers(
            Rect {
                left: -8,
                top: -8,
                right: 1928,
                bottom: 1088
            },
            s
        ));
        assert!(!covers(Rect { bottom: 1040, ..s }, s));
    }
    #[test]
    fn negative_monitor() {
        let s = Rect {
            left: -2560,
            top: 0,
            right: 0,
            bottom: 1440,
        };
        assert!(covers(s, s));
    }
}
