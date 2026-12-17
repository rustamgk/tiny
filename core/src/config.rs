//! Settings, and the small text file they are kept in.

pub const MAX_CLOCKS: usize = 4;
pub const MAX_NAME_CHARS: usize = 12;
pub const MAX_FORMAT_CHARS: usize = 40;
pub const FONT_SIZES: std::ops::RangeInclusive<u32> = 6..=18;
pub const DEFAULT_FORMAT: &str = "HH:mm";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clock {
    /// Windows time zone key, such as `Eastern Standard Time`. Empty means the time zone of this PC.
    pub zone: String,
    /// Short name shown with the time. May be empty.
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// At the left end when the Start button leaves enough room there, otherwise next to the tray.
    Auto,
    /// Next to the notification area.
    Tray,
    /// At the left end of the taskbar.
    Left,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub clocks: Vec<Clock>,
    pub format: String,
    /// In points.
    pub font_size: u32,
    pub position: Position,
    /// Hides what is behind the clocks, for a taskbar so full that they cover task buttons.
    pub background: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            clocks: vec![Clock { zone: "UTC".into(), name: "UTC".into() }],
            format: DEFAULT_FORMAT.into(),
            font_size: 9,
            position: Position::Auto,
            background: false,
        }
    }
}

impl Config {
    /// Brings every value into its allowed range: one to four clocks, short names, a usable format.
    pub fn normalized(mut self) -> Self {
        self.clocks.truncate(MAX_CLOCKS);
        if self.clocks.is_empty() {
            self.clocks = Self::default().clocks;
        }
        for clock in &mut self.clocks {
            clock.zone = clean(&clock.zone, usize::MAX);
            clock.name = clean(&clock.name, MAX_NAME_CHARS);
        }
        self.format = clean(&self.format, MAX_FORMAT_CHARS);
        if self.format.is_empty() {
            self.format = DEFAULT_FORMAT.into();
        }
        self.font_size = self.font_size.clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        self
    }

    /// Reads a settings file. Lines that make no sense are skipped, so a damaged file still loads.
    pub fn parse(text: &str) -> Self {
        let mut config = Self { clocks: Vec::new(), ..Self::default() };
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "clock" => {
                    let (zone, name) = value.split_once('|').unwrap_or((value, ""));
                    config.clocks.push(Clock { zone: zone.trim().into(), name: name.trim().into() });
                }
                "format" => config.format = value.into(),
                "font_size" => config.font_size = value.parse().unwrap_or(config.font_size),
                "position" => {
                    config.position = match value {
                        "tray" => Position::Tray,
                        "left" => Position::Left,
                        _ => Position::Auto,
                    }
                }
                "background" => config.background = value == "yes",
                _ => {}
            }
        }
        config.normalized()
    }

    pub fn serialize(&self) -> String {
        let position = match self.position {
            Position::Auto => "auto",
            Position::Tray => "tray",
            Position::Left => "left",
        };
        let background = if self.background { "yes" } else { "no" };
        let mut out = format!(
            "; Tiny settings. clock = <Windows time zone, empty for this PC> | <short name>\r\n\
             format = {}\r\nfont_size = {}\r\nposition = {position}\r\nbackground = {background}\r\n",
            self.format, self.font_size
        );
        for clock in &self.clocks {
            out.push_str(&format!("clock = {} | {}\r\n", clock.zone, clock.name));
        }
        out
    }
}

/// One trimmed line without control characters, at most `max` characters long.
fn clean(text: &str, max: usize) -> String {
    let line: String = text.trim().chars().filter(|c| !c.is_control()).take(max).collect();
    line.trim_end().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(zone: &str, name: &str) -> Clock {
        Clock { zone: zone.into(), name: name.into() }
    }

    #[test]
    fn survives_a_round_trip() {
        let config = Config {
            clocks: vec![clock("Eastern Standard Time", "NYC"), clock("", "Home|A=B"), clock("UTC", "")],
            format: "ddd h:mm tt".into(),
            font_size: 11,
            position: Position::Left,
            background: true,
        };
        assert_eq!(Config::parse(&config.serialize()), config);
        assert_eq!(Config::parse(&Config::default().serialize()), Config::default());
    }

    #[test]
    fn empty_or_damaged_files_give_defaults() {
        assert_eq!(Config::parse(""), Config::default());
        assert_eq!(Config::parse("garbage\nfont_size = big\nposition = up\nformat =\n"), Config::default());
    }

    #[test]
    fn limits_are_enforced() {
        let text = "clock = UTC | a very long name indeed\n".repeat(6) + "font_size = 500";
        let config = Config::parse(&text);
        assert_eq!(config.clocks.len(), MAX_CLOCKS);
        assert_eq!(config.clocks[0].name, "a very long");
        assert_eq!(config.font_size, *FONT_SIZES.end());
        assert_eq!(Config { font_size: 1, ..config }.normalized().font_size, *FONT_SIZES.start());
    }
}
