# Razer protocol notes

What LightGear uses, verified on a **Razer Viper V3 HyperSpeed** (`1532:00B8`) through its HyperSpeed dongle. The layout comes from [OpenRazer](https://github.com/openrazer/openrazer).

## Transport

The commands are 90-byte HID **feature reports** (report id 0), sent with `HidD_SetFeature` and read back with `HidD_GetFeature` on the collection whose feature report length is 91 (90 bytes + id).

| Offset | Field |
|---|---|
| 0 | status (request: 0x00) |
| 1 | transaction id |
| 2–3 | remaining packets |
| 4 | protocol type |
| 5 | data size |
| 6 | command class |
| 7 | command id |
| 8–87 | arguments (80 bytes) |
| 88 | CRC: XOR of bytes 2..87 |
| 89 | reserved |

(Offsets exclude the report id byte.)

**Response status:** `0x02` = success, `0x01` = busy, `0x03` = failure, `0x04` = timeout, `0x05` = not supported. Wireless devices need a few milliseconds: LightGear polls `GetFeature` every 2–6 ms, up to 10 times, and resends on timeout.

**Transaction id:** it depends on the model. LightGear tries `0x1F`, `0xFF`, `0x3F` and `0x9F`, and keeps the first one that answers a battery query.

## Commands

| Class/Id | Size | Direction | Arguments → reply |
|---|---|---|---|
| `07/80` | 2 | get | battery: `a[1]` 0–255 |
| `07/84` | 2 | get | charging: `a[1] != 0` |
| `07/83` | 2 | get | sleep delay, seconds, big-endian `a[0..2]` |
| `07/03` | 2 | set | sleep delay, seconds, big-endian |
| `07/81` | 1 | get | low-battery threshold (read-only use) |
| `04/85` | 7 | get | `[0x00]` → DPI X `a[1..3]`, Y `a[3..5]` (BE) |
| `04/05` | 7 | set | `[0x00, X(BE), Y(BE), 0, 0]` |
| `04/86` | 0x26 | get | `[0x01]` → active stage `a[1]`, count `a[2]`, then 7 bytes per stage: `id, X(BE), Y(BE), 0, 0` |
| `04/06` | 0x26 | set | `[0x01, active (1-based), count, stages…]`, written to on-board memory |
| `00/85` | 1 | get | polling rate code `a[0]` |
| `00/05` | 1 | set | `0x01` = 1000 Hz, `0x02` = 500 Hz, `0x08` = 125 Hz |

## DPI button lock

The DPI button cycles through the on-board stages. To "lock" it, LightGear saves the stages (`04/86`, kept in the config) and writes a single stage equal to the current DPI. Each later DPI change rewrites that stage, and unlocking restores the saved stages.

## Lighting

The Viper V3 HyperSpeed has no RGB. Every lighting command (`03/xx`, `0F/xx`) answers `0x05` (not supported). The DPI indicator LED is driven by the firmware only.
