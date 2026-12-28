# Auspex

A small system monitor for Windows that hides in the screen edge. It shows CPU, GPU, RAM, fans and power.

## Use it

Download `auspex.exe` from the [latest release](https://github.com/Zerefez/auspex/releases/latest). It is one file, with nothing to install beforehand. It asks for administrator rights, and on the first start it offers to install PawnIO, a free driver from https://pawnio.eu. Windows has no other way to read CPU temperature and motherboard fans.

| Reading | Works on |
|---|---|
| CPU load, RAM | Every PC |
| CPU temperature, power, clock | AMD Ryzen and Intel Core, with PawnIO |
| GPU | NVIDIA, AMD and Intel. With several, the separate one with the most memory. Its own memory (VRAM) is shown beside the RAM. Built-in graphics besides it (iGPU) can be turned on in Settings; its power is part of the CPU's. Intel gives no power, and built-in Intel graphics often no temperature |
| CPU fan and pump | Many Nuvoton and ITE sensor chips, with PawnIO. The pump only on boards listed in `features/fans/board.rs` |
| Whole system power | An estimate for desktop PCs: CPU and GPU, plus typical values for the other parts and the losses, without the screen. The values are in `features/power/mod.rs` |

HWiNFO and Fan Control are not needed.

| Do this | To |
|---|---|
| Rest the mouse on the strip at the screen edge | See the main numbers |
| Click | Open the full panel |
| Click the pin | Keep the panel open |
| Click the sliders, or right-click and pick Settings | Start with Windows, choose a dark or light theme and a small, medium or large size, pick which readings to show, see the version, update, restart |
| Drag up or down | Move the widget along the edge |
| Right-click the widget or its icon by the clock | Open settings, change edge, start with Windows, restart, quit |

The last reading can't be turned off. A reading that is off still warns in the panel's title when it runs hot, except the iGPU, which is not read while it is off.

Colour shows status: teal is normal, orange is warm, and a filled red block is too hot. The CPU turns orange at 76 °C and red at 89 °C, the GPU at 76 and 85 °C (built-in graphics at 76 and 89 °C), and RAM at 80 and 92 %.

The widget disappears while a full-screen app is in front, so it can't slow a game down. The menu can turn that off.

It follows the display scaling of Windows, and gets smaller if the screen is too low for it, as on some laptops.

## Structure

Each layer may only use the ones below it.

```
src/
  app/              the window, the sensor thread, settings, dragging and sliding
  widget/           the hidden, peek, open and settings states, put together from features
  features/         one folder per reading or action
    cpu/ gpu/ memory/ fans/ power/    sensor + reading + its part of the panel
    tray/ startup/ driver/ update/
  design_system/    tokens (colours, sizes, text styles), tones, icons, components
  platform/         small safe wrappers around Windows
  bin/sensor_test/  compares the sensors with HWiNFO
examples/preview.rs saves every state as a picture
```

**Change the look:** `design_system/tokens.rs`.

**Change the icon:** `design_system/mark.rs`, then `cargo run --example icon`.

**Add a reading:** make a folder in `features/`, implement `Section` for it, and list it in `widget/shown.rs` and `widget/snapshot.rs`.

**Add your motherboard:** list its fan headers in `features/fans/board.rs`.

## Build

```
cargo build --release
cargo test
cargo run --example preview -- <folder>
```

GitHub checks the formatting, lints, tests and the build on every push to `main` and every pull request, and keeps the programs from each run for two weeks.

**Release a version:** set `version` in `Cargo.toml`, build once so `Cargo.lock` follows, and commit. Then push a tag with the same number. GitHub tests it again and publishes the programs with their checksums:

```
git tag v0.1.0
git push origin v0.1.0
```

## Check the accuracy

Open HWiNFO, turn on **Shared Memory Support** in its settings, and run `sensor_test.exe`. It compares every reading for a minute, puts full load on the CPU for the middle third, and saves `report.txt`. If the widget is running, the report also shows its RAM and CPU use.

## Safety

- It only reads. It never changes clocks, voltages, limits or fan speeds. On some Nuvoton chips it clears one lock bit that hides the fan readings, as HWiNFO does.
- It installs PawnIO only when you say yes. The installer comes from PawnIO's release page and runs only if its checksum is the one in `features/driver/mod.rs`.
- It looks for a new version on GitHub when you open Settings, at most once an hour, or when you click **Check**. It installs one only when you click **Update**. The download must match the checksum of that release.
- It uses the same system-wide locks as other monitoring tools, so they don't disturb each other.
- A failed reading shows as a dash, never as an old or made-up number.
- **Start with Windows** runs a copy in Program Files, where only an administrator can change it. The **Update** button updates that copy too. After building a version yourself, turn the option off and on again.

## Third-party parts

- `modules/*.bin`: signed modules from PawnIO.Modules 0.2.11 by namazso, LGPL-2.1 (`modules/COPYING`). Source: https://github.com/namazso/PawnIO.Modules
- `assets/*.ttf`: Geist by The Geist Project Authors, SIL Open Font License (`assets/Geist-OFL.txt`), trimmed to the characters used here.
- Register details were checked against LibreHardwareMonitor (MPL-2.0) and the Linux drivers.
