//! Where each text goes inside the strip that Timy draws on the taskbar. All values are pixels.

use crate::config::Position;

/// Measured text widths of one clock. `name` is 0 when the clock has no name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Widths {
    pub name: i32,
    pub time: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metrics {
    pub bar_height: i32,
    pub line_height: i32,
    /// Space between the name and the time when they share a line.
    pub space: i32,
    /// Space at both ends of the strip, and half of the space between two clocks.
    pub padding: i32,
}

/// Top left corners of the two texts of one clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub name: (i32, i32),
    pub time: (i32, i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub width: i32,
    pub places: Vec<Place>,
}

/// Puts the clocks side by side. The name goes above the time when the taskbar is high enough for two
/// lines of this font, and in front of the time otherwise.
pub fn arrange(clocks: &[Widths], m: Metrics) -> Layout {
    // A line has some empty space above and below its letters, so two lines may overlap by a tenth.
    let stacked = m.line_height * 18 <= m.bar_height * 10;
    let pitch = m.line_height.min(m.bar_height / 2);
    let middle = (m.bar_height - m.line_height) / 2;

    let mut x = 0;
    let mut places = Vec::with_capacity(clocks.len());
    for clock in clocks {
        let left = x + m.padding;
        let (place, width) = if clock.name == 0 {
            (Place { name: (left, middle), time: (left, middle) }, clock.time)
        } else if stacked {
            let width = clock.name.max(clock.time);
            let top = (m.bar_height - pitch - m.line_height) / 2;
            let place = Place {
                name: (left + (width - clock.name) / 2, top),
                time: (left + (width - clock.time) / 2, top + pitch),
            };
            (place, width)
        } else {
            let time = left + clock.name + m.space;
            (Place { name: (left, middle), time: (time, middle) }, clock.name + m.space + clock.time)
        };
        places.push(place);
        x = left + width + m.padding;
    }
    Layout { width: x, places }
}

/// The parts of the taskbar that decide where the strip can go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub width: i32,
    /// Left edge of the notification area.
    pub tray_left: Option<i32>,
    /// Free space at the left end, in front of the Start button.
    pub free_left: i32,
}

/// Left edge of the strip, kept inside the taskbar.
pub fn strip_x(width: i32, bar: Bar, position: Position, margin: i32) -> i32 {
    let at_left = match position {
        Position::Left => true,
        Position::Tray => false,
        Position::Auto => margin + width + margin <= bar.free_left,
    };
    if at_left { margin } else { (bar.tray_left.unwrap_or(bar.width) - width - margin).max(0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: Metrics = Metrics { bar_height: 48, line_height: 16, space: 4, padding: 8 };

    #[test]
    fn name_goes_above_the_time_on_a_normal_taskbar() {
        let layout = arrange(&[Widths { name: 20, time: 40 }, Widths { name: 50, time: 40 }], NORMAL);
        assert_eq!(layout.width, 8 + 40 + 8 + 8 + 50 + 8);
        assert_eq!(layout.places[0], Place { name: (18, 8), time: (8, 24) });
        assert_eq!(layout.places[1], Place { name: (64, 8), time: (69, 24) });
    }

    #[test]
    fn name_goes_in_front_when_two_lines_do_not_fit() {
        let layout = arrange(&[Widths { name: 20, time: 40 }], Metrics { line_height: 30, ..NORMAL });
        assert_eq!(layout.width, 8 + 20 + 4 + 40 + 8);
        assert_eq!(layout.places[0], Place { name: (8, 9), time: (32, 9) });
    }

    #[test]
    fn two_lines_stay_inside_a_small_taskbar() {
        let m = Metrics { bar_height: 40, line_height: 22, ..NORMAL };
        let place = arrange(&[Widths { name: 20, time: 40 }], m).places[0];
        assert!(place.name.1 < place.time.1);
        assert!(place.name.1 >= -1 && place.time.1 + m.line_height <= m.bar_height + 1);
    }

    #[test]
    fn a_clock_without_a_name_is_centred() {
        let layout = arrange(&[Widths { name: 0, time: 40 }], NORMAL);
        assert_eq!(layout, Layout { width: 56, places: vec![Place { name: (8, 16), time: (8, 16) }] });
    }

    const BAR: Bar = Bar { width: 1920, tray_left: Some(1600), free_left: 500 };

    #[test]
    fn strip_goes_where_the_user_wants() {
        assert_eq!(strip_x(200, BAR, Position::Tray, 4), 1396);
        assert_eq!(strip_x(200, Bar { tray_left: None, ..BAR }, Position::Tray, 4), 1716);
        assert_eq!(strip_x(200, Bar { free_left: 0, ..BAR }, Position::Left, 4), 4);
        assert_eq!(strip_x(200, Bar { tray_left: Some(90), ..BAR }, Position::Tray, 4), 0);
    }

    #[test]
    fn automatic_position_uses_the_left_end_only_when_there_is_room() {
        assert_eq!(strip_x(492, BAR, Position::Auto, 4), 4);
        assert_eq!(strip_x(493, BAR, Position::Auto, 4), 1103);
        assert_eq!(strip_x(200, Bar { free_left: 0, ..BAR }, Position::Auto, 4), 1396);
    }
}
