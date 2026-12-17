# Tiny

One to four clocks for other time zones on the Windows 11 taskbar. One small native program in Rust, without a runtime or a UI framework.

```text
 NYC    LON    BLR    TYO
18:26  23:26  04:56  08:26
```

- One to four clocks, each with its own time zone and an optional short name
- Free choice of time format, for example `HH:mm`, `h:mm tt` or `ddd HH:mm`
- Font size from 6 to 18 points. The name is above the time, or in front of it when two lines do not fit
- Follows the light or dark taskbar, its size, its DPI and auto-hide
- Daylight saving rules come from Windows, so Windows Update keeps them current

There is also a [Windhawk mod](windhawk/README.md) with pill badges and more font choices, for which the taskbar makes room.

## Use

Start `tiny.exe`. The first start opens the settings.

- **Double-click** the clocks to open the settings, or **right-click** them for Settings and Exit.
- Starting `tiny.exe` again also opens the settings. `tiny.exe --quit` ends Tiny.
- To start Tiny with Windows, put `tiny.exe` in the folder where it will stay, then tick **Start with Windows**.

Settings are in `%APPDATA%\Tiny\tiny.ini`. To remove Tiny, untick **Start with Windows**, exit, and delete `tiny.exe` and that folder.

### Time format

| Pattern | Shows | Pattern | Shows |
| --- | --- | --- | --- |
| `H`, `HH` | hour, 0–23 | `d`, `dd` | day of the month |
| `h`, `hh` | hour, 1–12 | `ddd`, `dddd` | weekday, short or full |
| `m`, `mm` | minutes | `M`, `MM` | month number |
| `s`, `ss` | seconds | `MMM`, `MMMM` | month name, short or full |
| `t`, `tt` | A/P, AM/PM | `yy`, `yyyy` | year |

Text in single quotes is shown as it is: `HH'h'mm` gives `18h26`.

### Position

Windows 11 lets no program reserve space on the taskbar, so the clocks lie on top of it.

- **Automatic** uses the left end of the taskbar when the Start button leaves enough room there and Widgets are off. Otherwise it puts the clocks next to the system tray.
- If the taskbar is so full that the clocks cover task buttons, **Solid background** keeps them readable.

## Limits

- The clocks are on the main taskbar only, not on those of other monitors.
- They are hidden on a vertical taskbar.
- The strip is a child window of the taskbar, which Windows does not officially support. A Windows update can break it.

## Cost

Measured on Windows 11 with four clocks: 1 to 3 MB of private memory, and a few milliseconds of CPU time per minute. Tiny wakes up once a minute, or once a second when the format shows seconds, and when the taskbar changes. With seconds it uses about 0.1 % of one CPU core.

## Develop

On Windows, you need [Rust](https://rustup.rs) with the MSVC toolchain, and Visual Studio Build Tools with the "Desktop development with C++" workload.

```powershell
cargo run -p tiny
cargo test --workspace
cargo build --release     # target\release\tiny.exe
```

```text
core/                  settings file, time formats, layout: no Windows calls, tested on any system
app/src/controller.rs  hidden main window: timers, changes in Windows, menu
app/src/strip.rs       the clocks on the taskbar
app/src/settings.rs    the settings window
app/src/zones.rs       time zones and day names from Windows
app/src/store.rs       settings file and autostart
```

On Linux or WSL, `cargo test -p tiny-core` works. To build `tiny.exe` there, put [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) on `PATH` and run:

```sh
rustup target add x86_64-pc-windows-gnullvm
CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang \
  cargo build --release --target x86_64-pc-windows-gnullvm
```

## Release

Set `version` in the root `Cargo.toml`, then push a matching tag, such as `v0.1.0`. GitHub Actions tests, builds and publishes `tiny.exe`. It is not code-signed, so Windows may show "Unknown publisher" on the first start.

## License

[MIT](LICENSE)
