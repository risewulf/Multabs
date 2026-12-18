//! Where each pane sits. The app places the web views with it and the interface draws around them,
//! so the two can never disagree.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub const TITLEBAR: f64 = 48.0;
pub const PANE_BAR: f64 = 36.0;
pub const GAP: f64 = 8.0;
pub const SIDEBAR_OPEN: f64 = 228.0;
pub const SIDEBAR_CLOSED: f64 = 64.0;
pub const ASSISTANT: f64 = 380.0;
/// Height of the assistant's own header, above its web view.
pub const ASSISTANT_BAR: f64 = 44.0;
const MIN_RATIO: f64 = 0.25;

pub fn clamp_ratio(ratio: f64) -> f64 {
    if ratio.is_finite() { ratio.clamp(MIN_RATIO, 1.0 - MIN_RATIO) } else { 0.5 }
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub width: f64,
    pub height: f64,
    pub panes: usize,
    pub ratio: f64,
    pub sidebar_open: bool,
    pub assistant_open: bool,
}

impl Layout {
    fn area(&self) -> Rect {
        let x = if self.sidebar_open { SIDEBAR_OPEN } else { SIDEBAR_CLOSED };
        let right = if self.assistant_open { ASSISTANT + GAP } else { 0.0 };
        Rect {
            x,
            y: TITLEBAR,
            width: (self.width - x - GAP - right).max(0.0),
            height: (self.height - TITLEBAR - GAP).max(0.0),
        }
    }

    pub fn panes(&self) -> Vec<Rect> {
        let Rect { x, y, width, height } = self.area();
        let half = |length: f64| ((length - GAP) / 2.0).floor().max(0.0);
        match self.panes {
            2 => {
                let left = ((width - GAP) * clamp_ratio(self.ratio)).round().max(0.0);
                vec![
                    Rect { x, y, width: left, height },
                    Rect { x: x + left + GAP, y, width: (width - GAP - left).max(0.0), height },
                ]
            }
            3 => {
                let each = ((width - GAP * 2.0) / 3.0).floor().max(0.0);
                let at = |i: f64| x + i * (each + GAP);
                vec![
                    Rect { x, y, width: each, height },
                    Rect { x: at(1.0), y, width: each, height },
                    Rect { x: at(2.0), y, width: (width - 2.0 * (each + GAP)).max(0.0), height },
                ]
            }
            4 => {
                let (left, top) = (half(width), half(height));
                let (right, bottom) = ((width - GAP - left).max(0.0), (height - GAP - top).max(0.0));
                let (x2, y2) = (x + left + GAP, y + top + GAP);
                vec![
                    Rect { x, y, width: left, height: top },
                    Rect { x: x2, y, width: right, height: top },
                    Rect { x, y: y2, width: left, height: bottom },
                    Rect { x: x2, y: y2, width: right, height: bottom },
                ]
            }
            _ => vec![Rect { x, y, width, height }],
        }
    }

    pub fn assistant(&self) -> Option<Rect> {
        let area = self.area();
        self.assistant_open.then_some(Rect { x: area.x + area.width + GAP, y: area.y, width: ASSISTANT, height: area.height })
    }
}

impl Rect {
    /// What is left above a bar of the given height.
    pub fn above(self, bar: f64) -> Self {
        Self { height: (self.height - bar).max(0.0), ..self }
    }

    /// What is left under a bar of the given height.
    pub fn below(self, bar: f64) -> Self {
        Self { y: self.y + bar, height: (self.height - bar).max(0.0), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn panes_fill_the_window_without_overlapping() {
        for panes in 1..=4 {
            for (sidebar_open, assistant_open) in [(true, false), (false, true), (true, true)] {
                let layout = Layout { width: 1281.0, height: 803.0, panes, ratio: 0.4, sidebar_open, assistant_open };
                let mut rects = layout.panes();
                assert_eq!(rects.len(), panes);
                rects.extend(layout.assistant());
                let right = rects.iter().map(|r| r.x + r.width).fold(0.0, f64::max);
                let bottom = rects.iter().map(|r| r.y + r.height).fold(0.0, f64::max);
                assert_eq!((right, bottom), (1281.0 - GAP, 803.0 - GAP));
                for (i, a) in rects.iter().enumerate() {
                    for b in &rects[i + 1..] {
                        assert!(!overlap(*a, *b), "{panes} panes: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn tiny_windows_and_bad_ratios_are_safe() {
        let layout = Layout { width: 10.0, height: 10.0, panes: 4, ratio: f64::NAN, sidebar_open: true, assistant_open: true };
        assert!(layout.panes().iter().all(|r| r.width >= 0.0 && r.height >= 0.0));
        assert_eq!(clamp_ratio(9.0), 0.75);
    }
}
