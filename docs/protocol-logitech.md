# Logitech HID++ 2.0 notes

What LightGear uses, verified on a **Logitech G915 TKL** behind its LIGHTSPEED receiver (`046D:C547`). The byte layouts were cross-checked with [Solaar](https://github.com/pwr-Solaar/Solaar) and [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB), and against the keyboard's own effect tables.

## Transport

LightGear opens the receiver's vendor collection with **usage page `FF00`, usage `0002`**: the HID++ *long* report, 20 bytes, report id `0x11`. Requests are written with `WriteFile` and answers are read with overlapped `ReadFile`. The queue is flushed before each request so that a late answer or a notification is never taken for the reply.

```
11  dev  featIdx  (func << 4 | swId)  params[16]
```

- `dev`: device index behind the receiver (1–6; the G915 TKL is 1), or `0xFF` over the USB cable.
- `featIdx`: index of the feature in the device's feature table, found with the root feature `0x0000` (`fn0 [featureId BE]` → index).
- `swId`: any non-zero nibble identifies our requests. Notifications use 0.

**Errors:**
- HID++ 2.0: `11 dev FF featIdx (func|swId) code`. Code `05` = not allowed, which is what lighting writes return until software control is claimed.
- HID++ 1.0, from the receiver, for example when the keyboard is off: `10 dev 8F …`.

## Features

| Id | Name | Use |
|---|---|---|
| `0x0000` | ROOT | feature id → index |
| `0x0005` | DEVICE_NAME | `fn0` → length; `fn1 [offset]` → characters |
| `0x1001` | BATTERY_VOLTAGE | `fn0` → mV `p[0..2]` BE, flags `p[2]` (bit 7 = charging) |
| `0x8040` | BRIGHTNESS_CONTROL | `fn1` → brightness `p[1]` (0–100); `fn2 [0, value]` |
| `0x8071` | RGB_EFFECTS | effects, software control, power mode, activity |

The battery percentage comes from the voltage, using Solaar's discharge curve with linear interpolation (`logi::voltage_percent`).

## RGB_EFFECTS (0x8071)

### Discovery: `fn0`
- `[FF FF 00]` → device info, including the number of zones.
- `[zone FF 00]` → zone info, including the number of effects.
- `[zone effect 00]` → effect info. The effect **id** is in `p[2..4]`.

G915 TKL:

| Zone | Effects, in list order (ids) |
|---|---|
| 0 (logo) | off `00`, static `01`, cycle `03`, breathe `0A` |
| 1 (keys) | off `00`, static `01`, breathe `0A`, cycle `03`, wave `04`, ripple `0B`, `0C` |

The **position in the list** goes on the wire, not the id. LightGear reads the list at runtime.

### Set effect: `fn1`

```
[zone, effectListIndex, params[10], 0x01]
```

| Effect | Parameters |
|---|---|
| static | `p0..2` = R G B, `p3` = `0x02` (no fade-in) |
| cycle | `p5..6` = period ms (BE), `p7` = intensity (100) |
| wave | `p6` = period ms (low byte), `p7` = direction (`01` horizontal), `p8` = intensity, `p9` = period (high byte) |

The logo has no wave, so LightGear shows the cycle there instead.

### Software control: `fn5`
- `[00]` → current `[?, mode, flags]`. Mode `3` means a host has control.
- `[01 03 flags]`: claim. **Every write is refused (`05`) without it.**
  - `flags = 4`: the firmware reports *inactivity*. Used while the user is typing.
  - `flags = 2`: the firmware reports *activity*. Used while dimmed.
- `[01 00 00]`: release. The keyboard falls back to its on-board effect (colour cycle).

### Timers: `fn7`
`[00]` → idle timeout `p[3..5]` and sleep timeout `p[5..7]`, in seconds, big-endian (60 s / 300 s here).

### Power mode: `fn8`
`[01 mode 00]`: `3` = sleep (the firmware fades the LEDs out), `1` = wake.

### Activity notification
`11 dev featIdx 10 state …`: function 1, swId 0. `state` = 0 means idle, non-zero means active. The keyboard repeats each notification a few times with a back-off.

## Power saving is done by the host

The firmware **never dims by itself**. It only reports activity, and the host software does the rest. This is what G HUB did, and what `kworker.rs` does:

1. **Idle notification** (60 s without a key press): claim with flags `2`, then halve the brightness (`0x8040`). Halving the brightness keeps colours true. Scaling the colour down instead shifts the hue on these LEDs, so white turns purple.
2. **240 s later**: `fn8 [01 03 00]`, and the LEDs fade out.
3. **Activity notification**: `fn8 [01 01 00]` if the keyboard was sleeping, claim with flags `4`, restore the brightness, re-apply the effect.

On exit, LightGear restores the brightness, wakes the lighting and releases software control.

## Windows Dynamic Lighting

Windows Update installs a Logitech *LampArray* driver and service for this receiver, which serve Windows 11 Dynamic Lighting. It does nothing while Dynamic Lighting is off (*Settings → Personalization → Dynamic Lighting*). If Dynamic Lighting is on, Windows and LightGear will both drive the LEDs.
