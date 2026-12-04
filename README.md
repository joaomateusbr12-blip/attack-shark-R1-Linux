# Attack Shark R1 — Native Linux Driver, CLI & GUI Configurator

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: Linux](https://img.shields.io/badge/Platform-Linux-informational.svg)](#installation-linux)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](Cargo.toml)

An independent native Rust implementation for Linux, reverse-engineered from `AttackShark.exe` (`MS_3` / `CMS_3_Page`) and `hiddriver_1.dll` using **REA + Ghidra 12.1.4**.

The project provides a Linux CLI and native desktop GUI for configuring the Attack Shark R1 through HID. The CLI includes advanced device operations; the GUI focuses on practical mouse configuration without macro or lighting controls.

---

## Capabilities Comparison

| Capability | Support |
| :--- | :---: |
| **Polling rate: 125 / 250 / 500 / 1000 Hz** | Yes |
| **Custom DPI values and stages 1–6 in GUI** | Yes |
| **Button configuration through HID** | Yes |
| **Sleep timers and device profile settings** | Yes |
| **TOML profile export, apply, and read-back** | Yes |
| **Native desktop GUI (`egui` / `eframe`)** | Yes |
| **CLI for scripting and diagnostics** | Yes |
| **HIDRAW transport with USB fallback** | Yes |

---

## Supported Hardware

- **Wired USB mode**: `1d57:fa61` (USB Interface `2`) — live read/write validated on firmware `0x1000`
- **2.4 GHz Wireless Dongle**: `1d57:fa60` (USB Interface `2`)

> **Transport safety & zero cursor interruption:** Normal configuration reads and writes (`<= 64` bytes) use Linux `hidraw` (`hidapi` `linux-native`), keeping `usbhid` attached so your cursor and clicks never stall. For transfers exceeding the 64-byte descriptor (`131`-byte Report `0x09` macro read-backs and `128`-byte legacy `0x0A`), `Auto` mode transparently upgrades to raw `libusb` (`rusb` vendored) control transfers on Interface `2` and immediately re-attaches `usbhid` on `Drop`.

---

## Installation (Linux)

### Quick Install (Prebuilt Binaries — Recommended)

Install the latest prebuilt `x86_64` binaries (`attack-shark-r1` + `attack-shark-r1-gui`), desktop launcher, and `udev` non-root permissions in one command:

```bash
curl -fsSL https://raw.githubusercontent.com/joaomateusbr12-blip/attack-shark-R1-Linux/main/install.sh | bash
```

Or download `attack-shark-r1-linux-x86_64.tar.gz` from [GitHub Releases](https://github.com/joaomateusbr12-blip/attack-shark-R1-Linux/releases/latest), extract it, and run:

```bash
./install.sh
```

Useful installer flags:
- `--system` — install to `/usr/local/bin` instead of `~/.local/bin`
- `--no-udev` — skip installing `/etc/udev/rules.d/70-attack-shark-r1.rules`
- `--from-source` — compile locally with `cargo` instead of downloading prebuilt binaries

To uninstall later, run `./uninstall.sh` (or `curl -fsSL https://raw.githubusercontent.com/joaomateusbr12-blip/attack-shark-R1-Linux/main/uninstall.sh | bash`).

### Build and install automatically

Download or clone this repository, then run:

```bash
chmod +x setup.sh
./setup.sh
```

`setup.sh` installs build dependencies, Rust/Cargo, compiles the CLI and GUI, installs them to `~/.local/bin`, installs the `udev` rule, and starts the GUI.

Compile and install without starting the GUI:

```bash
./setup.sh --no-run
```

Skip udev installation:

```bash
./setup.sh --no-udev
```

### Install via Cargo (Rust users)

```bash
cargo install --git https://github.com/joaomateusbr12-blip/attack-shark-R1-Linux r1-cli r1-gui
```

Then install the `udev` rule for non-root USB/hidraw access (see below).

<details>
<summary>Build from Source & Manual Setup (Developers)</summary>

### System dependencies
- Rust toolchain (`cargo` / `rustc`, edition 2021)
- `libudev` development headers for `hidapi` (`linux-native`)
- Display/OpenGL/Wayland/X11 runtime libraries if running `attack-shark-r1-gui`

```bash
# Fedora / Nobara
sudo dnf install systemd-devel

# Debian / Ubuntu
sudo apt install libudev-dev pkg-config

# Arch Linux
sudo pacman -S systemd-libs pkgconf
```

> `rusb` builds with `features = ["vendored"]`, so a system `libusb-1.0.pc` is not required.

### Build & install release binaries

```bash
cargo build --workspace --release
```

Binaries are written to:
- `target/release/attack-shark-r1` (CLI)
- `target/release/attack-shark-r1-gui` (Desktop GUI)

Optionally install both binaries into `~/.local/bin` (ensure `~/.local/bin` is in your `PATH`):

```bash
install -Dm755 target/release/attack-shark-r1 ~/.local/bin/attack-shark-r1
install -Dm755 target/release/attack-shark-r1-gui ~/.local/bin/attack-shark-r1-gui
```

### Install `udev` permissions (non-root access)

The rule uses priority `70-` so `TAG+="uaccess"` runs **before** `/usr/lib/udev/rules.d/73-seat-late.rules`:

```bash
sudo install -m 644 udev/70-attack-shark-r1.rules /etc/udev/rules.d/70-attack-shark-r1.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=usb
```

(On KDE desktop environments without an interactive TTY, `pkexec` also works, or print the rule anytime with `attack-shark-r1 udev`.)

</details>

---

## CLI Quickstart (`attack-shark-r1`)

```bash
# Inspect firmware, polling rate, DPI stages, timers, battery, and button map
./target/release/attack-shark-r1 status
./target/release/attack-shark-r1 status --json

# Check wireless battery (2.4G dongle)
./target/release/attack-shark-r1 --mode wireless battery --timeout-ms 500

# Preview exact USB HID hex packets safely without touching hardware
./target/release/attack-shark-r1 --dry-run remap back --shortcut "ctrl+shift+c"

# Polling rate (125 | 250 | 500 | 1000 Hz)
./target/release/attack-shark-r1 polling 1000

# DPI stages and sensor helpers
./target/release/attack-shark-r1 dpi --stages 800,1600,3200 --active 2
./target/release/attack-shark-r1 sensor --ripple true --angle-snap false

# Sleep timers and debounce
./target/release/attack-shark-r1 power --sleep 2.5 --deep-sleep 15 --debounce 8

# Remap physical buttons (safe read-modify-write preserves reserved firmware slots)
./target/release/attack-shark-r1 remap back --shortcut "ctrl+c"
./target/release/attack-shark-r1 remap forward --action mute
./target/release/attack-shark-r1 remap middle --action double-click

# Export, apply, or reset complete TOML profiles
./target/release/attack-shark-r1 profile export ~/.config/attack-shark-r1/fps.toml
./target/release/attack-shark-r1 profile apply ~/.config/attack-shark-r1/fps.toml
./target/release/attack-shark-r1 profile reset
```

Useful global flags: `--mode <auto|wired|wireless>`, `--backend <auto|hidraw|usb>`, `--dry-run`, `--json`.

---

## Native Desktop GUI (`attack-shark-r1-gui`)

Launch the `egui`/`eframe` configurator directly:

```bash
./target/release/attack-shark-r1-gui
```

To add it to your Linux application launcher (update `Exec=` if installing the binary into `/usr/local/bin/` or `~/.local/bin/`):

```bash
install -Dm755 target/release/attack-shark-r1-gui ~/.local/bin/attack-shark-r1-gui
install -Dm644 packaging/attack-shark-r1.desktop ~/.local/share/applications/attack-shark-r1.desktop
```

Tabs included:
1. **Buttons & Remapping** — interactive R1 mouse diagram and button configuration.
2. **DPI & Sensor** — DPI stages 1–6, custom DPI values, active stage selection, Ripple Control, and Angle Snap.
3. **Performance & Power** — polling rate selector (`125`–`1000` Hz), sleep/deep-sleep timers, and debounce settings.

The GUI intentionally excludes macro and lighting controls.

---

## Workspace Structure & Protocol Reference

- [`crates/r1-protocol`](crates/r1-protocol) — HID report codecs, 16-bit checksums, PAW3311 DPI lookup table, keymap handling, TOML profile serialization, and `proptest` suites.
- [`crates/r1-hid`](crates/r1-hid) — Linux `hidraw` + `rusb` Interface `2` fallback transport with RAII `usbhid` re-attach, `0xA0` query handshakes, write ACK retries, and `MockTransport` integration tests.
- [`crates/r1-cli`](crates/r1-cli) — `attack-shark-r1` CLI binary.
- [`crates/r1-gui`](crates/r1-gui) — `attack-shark-r1-gui` native desktop application.
- [`docs/protocol.md`](docs/protocol.md) — Complete reverse-engineered protocol specification (including firmware quirks observed on live `1d57:fa61` hardware).

> **Safety Notice:** All outgoing reports validate enums, bounds, and 16-bit checksums in `r1-protocol` before transmission. Report `0xA0` is strictly restricted to verified read-query preambles, and single-button remaps always use read-modify-write so reserved firmware slots (`4`, `5`, `8`) are preserved intact.

---

## Credits and References

- `xb-bx` Linux driver used as protocol reference and comparison.
- Device behavior researched with REA and Ghidra.
- GUI built with `egui` and `eframe`.
- HID communication uses `hidapi` and `rusb`.
- Other dependencies are listed in `Cargo.toml` and remain licensed by their respective authors.

This project is an independent implementation. It does not claim ownership of Attack Shark trademarks, firmware, or official Windows software.

## License

Licensed under the [MIT License](LICENSE).
