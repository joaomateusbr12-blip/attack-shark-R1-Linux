# Attack Shark R1 USB HID Protocol Specification

Reverse-engineered via **REA + Ghidra 12.1.4** from `AttackShark.exe` (`CMS_3_Page` / `MS_3`) and `hiddriver_1.dll`, cross-checked against live Linux `hidraw` report descriptors on connected hardware.

---

## 1. USB Devices & Interfaces

| Mode | VID | PID | Control Interface | Input Report | Feature Reports |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Wireless 2.4G Dongle** | `0x1d57` | `0xfa60` | Interface `2` (`UsagePage 0x0a` / `0x0b`) | `0x03` (4B + ID = 5B) | `0x04`..`0x0C`, `0x10`, `0xA0`, `0x22`..`0x2E` |
| **Wired USB** | `0x1d57` | `0xfa61` | Interface `2` (`UsagePage 0x0a` / `0x0b`) | `0x03` (4B + ID = 5B) | `0x04`..`0x0C`, `0x10`, `0xA0`, `0x22`..`0x2E` |

### Report Length Differences (Including Leading Report ID Byte)
| Report ID | Purpose | Wireless (`fa60`) | Wired (`fa61`) | Notes |
| :--- | :--- | :--- | :--- | :--- |
| `0x03` | Input ACK / Battery / Device Event | 5 bytes | 5 bytes | Interrupt IN `0x83` |
| `0x04` | DPI Stages, Colors, Ripple, Angle Snap | 56 bytes (`0x38`) | 52 bytes (`0x34`) | `buf[1]` echoes `0xA0[2]` (`0x38` or `0x34`); checksum ends at `51` |
| `0x05` | Sleep, Deep Sleep, Debounce, Lighting | 15 bytes (`0x0F`) | 13 bytes (`0x0D`) | `buf[1]` echoes `0xA0[2]` (`0x0F` or `0x0D`); checksum ends at `12` |
| `0x06` | Polling Rate | 9 bytes (`0x09`) | 9 bytes (`0x09`) | No 16-bit sum; uses `!rate` complement |
| `0x08` | Button Key Remapping (18 slots) | 59 bytes (`0x3B`) | 59 bytes (`0x3B`) | 18 × 3B actions + 2B BE checksum |
| `0x09` | Macro Write Chunk / Read Back | 64B write / 131B read | 64B write / 131B read | Descriptor declares `0x3F+1 = 64B`; `fa61` duplicates `0x23` |
| `0x0A` | Legacy Full Config Dump | 128 bytes (`0x80`) | 128 bytes (`0x80`) | Used if `(fw_ver & 0xFF00) != 0x1000` |
| `0x0B` | Firmware Version | 8 bytes (`0x08`) | 8 bytes (`0x08`) | `u16::from_be_bytes([buf[2], buf[3]])` |
| `0x0C` | Sync Preamble | 10 bytes (`0x0A`) | 6 bytes (`0x06`) | `[0x0C, 0x0A, 0x01, 0xFE, 0x01, 0xFE, ...]` |
| `0xA0` | Read Query Prep | 8 bytes (`0x08`) | 8 bytes (`0x08`) | Strictly read-query prep (`FUN_00499220`) |

---

## 2. Checksums & Write Synchronization

- **16-bit Big-Endian Byte Sum**: For Reports `0x04`, `0x05`, `0x08`, and logical `0x09`, checksum is the 16-bit unsigned sum of bytes `buf[3 .. checksum_offset]`, written as **big-endian** `[ (sum >> 8) as u8, (sum & 0xFF) as u8 ]`.
- **Wired Write (`FUN_004969f0`)**: `SetFeature`, wait `200 ms`, retry up to 5 times on transport failure.
- **Wireless Write (`FUN_004969f0`)**: `SetFeature`, read Input Report `0x03` waiting for `buf[0] == 0x03 && buf[1] == 0x10 && buf[2] == 0x50 && buf[3] == 0x00` (retry up to 10 times with `300 ms` intervals).

---

## 3. Input Report `0x03` (`FUN_00413fe0`, `FUN_00496710`)

5-byte packet `[0x03, tag, kind, arg0, arg1]`:
- `tag == 0x10` identifies the Attack Shark R1 (`MS_3`).
- `kind == 0x50`: Write ACK (`arg0 == 0x00` means success).
- `kind == 0x40`: Battery / Charging state:
  - `arg0 == 0x02` => Full (`100%`)
  - `arg0 == 0x03` => Charging
  - otherwise => Discharging; battery level = `arg1 * 10`% (`0..=10`).
- `kind == 0x60`: Battery level (`arg0` in `1..=10` => `arg0 * 10`%).
- `kind == 0x10`: Active DPI stage changed on mouse (`arg0` in `1..=8`).
- `kind == 0x20`: Polling rate changed on mouse.
- `kind == 0x70`: Lighting mode changed (`(arg0 >> 4) & 0x0F`).

---

## 4. Read-Back Query Sequence (`Report 0xA0`, `FUN_00499220`, `FUN_004989f0`)

1. Send Feature Report `0xA0` (8 bytes): `[0xA0, target_id, target_len, 0x00, arg, 0x00, 0x00, 0x00]`.
   - `arg = 0` for `0x0B` (firmware version)
   - `arg = 1` for `0x04`, `0x05`, `0x06`, `0x08`, `0x0A`
   - `arg = slot_1_based` (`1..=18`) for macro read-back `0x09` (`target_len = 0x83 = 131`)
2. Sleep `100 ms` (wired) or `500 ms` (wireless).
3. `GetFeature(0xA0, 8)`: verify `buf[1] == 0x01`.
4. `GetFeature(target_id, target_len)`.

---

## 5. Report `0x06` — Polling Rate (9 bytes)

`[0x06, 0x09, 0x01, rate_code, !rate_code, 0x00, 0x00, 0x00, 0x00]`

| Rate | `rate_code` | `!rate_code` |
| :--- | :--- | :--- |
| 125 Hz | `0x08` | `0xF7` |
| 250 Hz | `0x04` | `0xFB` |
| 500 Hz | `0x02` | `0xFD` |
| 1000 Hz | `0x01` | `0xFE` |

---

## 6. Report `0x05` — Sleep, Deep Sleep, Debounce & Lighting (`15B` wireless / `13B` wired)

| Offset | Field | Encoding / Range |
| :--- | :--- | :--- |
| `0..3` | Header | `[0x05, 0x0F, 0x01]` |
| `3` | Light Mode | `(light_mode & 0x0F) << 4` (modes `0..=11`) |
| `4` | Deep Sleep high nibble + Breath Speed | `(deep_sleep_min & 0xF0) \| ((9 - breath_speed) & 0x0F)` (`deep_sleep_min` `1..=60` min, `breath_speed` `4..=8`) |
| `5` | Deep Sleep low nibble + Brightness | `((deep_sleep_min & 0x0F) << 4) \| (if mode in [1, 5] { brightness & 0x0F } else { 0x08 })` (`brightness` `1..=8`) |
| `6..9` | Light RGB | `[R, G, B]` |
| `9` | Sleep / Light-off Timer | `sleep_half_min` (`1..=60` => `0.5..=30.0` min) |
| `10` | Key Response Time (Debounce) | `ms / 2` (`2..=25` => `4..=50` ms in 2ms steps) |
| `11..13` | Checksum | `u16::to_be_bytes(sum(buf[3..=10]))` |
| `13..15` | Trailing Padding | `[0x00, 0x00]` (wireless `fa60` only) |

---

## 7. Report `0x04` — DPI, Colors, Ripple & Angle Snap (`56B` wireless / `52B` wired)

| Offset | Field | Encoding |
| :--- | :--- | :--- |
| `0..3` | Header | `[0x04, 0x38, 0x01]` |
| `3` | Angle Snap | `0` = off, `1` = on |
| `4` | Ripple Control | `0` = off, `1` = on |
| `5` | Enabled DPI Stages Bitmask | Bit `i` = stage `i+1` enabled (default `0x3F` = 6 stages) |
| `6` | Over-12K Bitmask A | Bit `i` = stage `i+1` DPI > 12000 |
| `7` | Over-12K Bitmask B | Duplicate of byte `6` |
| `8..16` | Stage Register Values | `reg[0..8]` from `PAW3311_DPI_TABLE[220]` (`0` if stage disabled) |
| `16..24` | Mid-Range Flags (`10100..=12000`) | `1` if `10100 <= dpi <= 12000`, else `0` |
| `24` | Active DPI Stage | `1..=8` (1-based) |
| `25..49` | Stage LED Colors | 8 × `[R, G, B]` |
| `49` | Constant | `0x02` |
| `50..52` | Checksum | `u16::to_be_bytes(sum(buf[3..=49]))` |
| `52..56` | Trailing Padding | `[0; 4]` (wireless `fa60` only) |

---

## 8. Report `0x08` — Key Remapping (59 bytes)

- Header: `[0x08, 0x3B, 0x01]`
- Payload: `18` button slots × `3` bytes `[w0, w1, w2]` at `buf[3..57]`
- Checksum: `buf[57..59] = u16::to_be_bytes(sum(buf[3..=56]))`

### Button Slots (0-based)
- `0`: Left Click (default `[0x02, 0x00, 0x00]`)
- `1`: Right Click (default `[0x03, 0x00, 0x00]`)
- `2`: Middle Click (default `[0x04, 0x00, 0x00]`)
- `3`: DPI Cycle Button (default `[0x0D, 0x00, 0x00]`)
- `4`, `5`, `8`: Reserved firmware slots (`[0x3C,0,0]`, `[0x0F,0,0]`, `[0x3C,0,0]`) — preserved via `Raw` passthrough
- `6`: Side Forward (default `[0x06, 0x00, 0x00]`)
- `7`: Side Backward (default `[0x05, 0x00, 0x00]`)
- `9..=15`: Unused slots (default `[0x01, 0x00, 0x00]`)
- `16`: Scroll Up (default `[0x09, 0x00, 0x00]`)
- `17`: Scroll Down (default `[0x0A, 0x00, 0x00]`)

### Action Codes `[w0, w1, w2]`
- Mouse/DPI: `0x01` Disabled, `0x02` Left, `0x03` Right, `0x04` Middle, `0x05` Back, `0x06` Forward, `0x07` DoubleClick, `0x08` FireButton, `0x09` ScrollUp, `0x0A` ScrollDown, `0x0B` TiltLeft, `0x0C` TiltRight, `0x0D` DpiCycle, `0x0E` DpiUp, `0x0F` DpiDown, `[0x10, 0x00, 0x03]` EasyAim, `[0x29, 0x00, 0x03]` LedLoop.
- Keyboard Shortcut: `[0x11, modifier_mask, hid_usage_07]` (`modifier_mask`: bit0=LCtrl, bit1=LShift, bit2=LAlt, bit3=LSuper, bit4=RCtrl, bit5=RShift, bit6=RAlt, bit7=RSuper).
- Macro Binding: `[0x12, 0x00, slot_1_based]` (`1..=18`).
- Multimedia: `0x15` MediaPlayer, `0x16` PrevTrack, `0x17` NextTrack, `0x18` PlayPause, `0x19` Stop, `0x1A` Mute, `0x1B` VolUp, `0x1C` VolDown.
- Browser/System: `0x1D` Calc, `0x1E` Email, `0x20` BrowserFwd, `0x21` BrowserBack, `0x22` BrowserStop, `0x23` MyComputer, `0x24` BrowserRefresh, `0x25` BrowserHome, `0x26` BrowserSearch.

---

## 9. Report `0x09` — Onboard Macros (`131B` logical -> `3 × 64B` chunks)

- Logical buffer `L[0..131]`:
  - `L[0..3] = [0x09, 0x83, slot_1_based]` (`1..=18`)
  - `L[3] = loop_mode` (`0` = play `loop_count` times, `1` = toggle/any key stops, `2` = play while held)
  - `L[4..7] = [0, 0, 0]`, `L[7] = loop_count.clamp(1, 255)`
  - `L[28] = pair_count` (`<= 50`), `L[29..129]` = 2-byte pairs `[delay_dir, code]`
  - `code`: USB HID Usage `0x07` keycode or Mouse (`0xF1`=L, `0xF2`=R, `0xF3`=M, `0xF4`=Fwd, `0xF5`=Back)
  - Delays `< 1271 ms`: 1 pair `[(delay_ms.max(1) / 10).round().clamp(1, 127) | dir, code]` where `dir = 0x01` (press) or `0x81` (release).
  - Delays `>= 1271 ms`: base pair with `rem = (delay_ms % 200).max(1)` + extension pair `[(delay_ms / 200).min(255), 0x03]`.
  - Checksum: `L[129..131] = u16::to_be_bytes(sum(L[3..=128]))` on write (`FUN_004974b0`); note that wired `1d57:fa61` (FW `0x1000`) returns `[sum_lo, sum_hi]` (little-endian) at `L[129..131]` on `GetFeature(0x09, 131)` read-back, while erased/unwritten flash slots return `L[3..131]` filled with `0xFF` (`0xFFFF`).
- Wire upload: 3 × 64-byte Feature Reports (`0x09`):
  - Chunk 0: `[0x09, 0x40, slot_1_based, 0x00, L[3..63]]`
  - Chunk 1: `[0x09, 0x40, slot_1_based, 0x01, L[63..123]]`
  - Chunk 2: `[0x09, if wireless { 0x0C } else { 0x40 }, slot_1_based, 0x02, L[123..131], [0; 52]]`
