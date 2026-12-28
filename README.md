# Auspex

A small system monitor for Windows that hides in the screen edge. It shows CPU, GPU, RAM, fans and power, and can pause or close programs that you don't need right now.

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
| Click the RAM, or right-click and pick Programs | See what each program costs, and pause or close it |
| Click the sliders, or right-click and pick Settings | Start with Windows, choose a dark or light theme and a small, medium or large size, pick which readings to show, see the version, update, restart |
| Drag up or down | Move the widget along the edge |
| Right-click the widget or its icon by the clock | Open programs or settings, change edge, start with Windows, restart, quit |

The last reading can't be turned off. A reading that is off still warns in the panel's title when it runs hot, except the iGPU, which is not read while it is off.

Colour shows status: teal is normal, orange is warm, and a filled red block is too hot. The CPU turns orange at 76 °C and red at 89 °C, the GPU at 76 and 85 °C (built-in graphics at 76 and 89 °C), and RAM at 80 and 92 %.

The widget disappears while a full-screen app is in front, so it can't slow a game down. The menu can turn that off.

It follows the display scaling of Windows, and gets smaller if the screen is too low for it, as on some laptops.

## Pause and close programs

The **Programs** page lists what runs, the most expensive first, counting RAM and CPU alike. Every program starts on **Keep**, and nothing changes until you pick something else.

| Pick | What happens |
|---|---|
| Keep | Nothing. This also wakes a paused program, and lets a closed one start with Windows again |
| Pause | The program stops completely: no CPU, and nearly no RAM. It wakes as soon as you go to the taskbar or back to its window, and is paused again a minute after you left it |
| Close | It is asked to close, as when Windows shuts down, so it can save first. Whatever starts it together with Windows is switched off. **Undo** switches that on again and opens the program |

Good to know:

- A paused program can't do anything: no notifications, no sync, no downloads, no hotkeys. Pick **Close** or **Keep** for chat and mail if you want to hear from them.
- **Pause** takes effect as soon as the mouse and the keyboard rest for a moment and nothing is full screen, even if the program is busy. Later, when you have used the program again, it also waits until the program has nothing to do.
- Each time Auspex pauses a program, it moves the mouse one pixel and back, to see that the mouse and the keyboard don't wait for that program. While something is full screen or nobody is at the PC, it does that later.
- A program that is on the screen, plays sound, runs commands or is needed by another one is not paused until it is done, and can't be closed here.
- Closing gives back all of the RAM. Pausing gives back about two thirds of it, since Windows keeps a compressed copy to wake the program quickly.
- If Auspex ends for any reason, Windows wakes everything that is paused.
- If a closed program runs again, the page says what started it. Auspex doesn't fight it.
- Left alone and not listed: Windows itself, security and cheat protection, drivers and hardware tools, everything that serves sound, mouse or keyboard, and whatever runs as administrator or as a service. The list is in `features/programs/rules.rs`.
- Programs that show files from elsewhere, such as Google Drive, can only be closed. File Explorer would hang while they are paused.
- Don't pause an online game. It loses its connection, and its cheat protection may take the pause for cheating.
- Pausing needs Windows 11. Before that, only **Keep** and **Close** work.

## Structure

Each layer may only use the ones below it.

```
src/
  app/              the window, the sensor thread, settings, dragging and sliding
  widget/           the hidden and peek states and the pages, put together from features
  features/         one folder per reading or action
    cpu/ gpu/ memory/ fans/ power/    sensor + reading + its part of the panel
    programs/                         what runs, the rules, pausing, closing and keeping closed
    tray/ startup/ driver/ update/
  design_system/    tokens (colours, sizes, text styles), tones, icons, components
  platform/         small safe wrappers around Windows
  bin/sensor_test/  compares the sensors with HWiNFO
examples/preview.rs   saves every state as a picture
examples/programs.rs  lists the programs of this PC and what Auspex would do with them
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
cargo run --example programs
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

- It only reads the hardware. It never changes clocks, voltages, limits or fan speeds. On some Nuvoton chips it clears one lock bit that hides the fan readings, as HWiNFO does.
- It pauses or closes a program only if you pick that for it. To keep a program closed, it uses the same switches as the **Startup apps** page of Task Manager, and for tasks that of Task Scheduler. It deletes nothing, and writes down how everything was before it changes it.
- What you picked is in `programs-<user>.txt` in Program Files, where only an administrator can change it.
- It installs PawnIO only when you say yes. The installer comes from PawnIO's release page and runs only if its checksum is the one in `features/driver/mod.rs`.
- It looks for a new version on GitHub when you open Settings, at most once an hour, or when you click **Check**. It installs one only when you click **Update**. The download must match the checksum of that release.
- It uses the same system-wide locks as other monitoring tools, so they don't disturb each other.
- A failed reading shows as a dash, never as an old or made-up number.
- **Start with Windows** runs a copy in Program Files, where only an administrator can change it. The **Update** button updates that copy too. After building a version yourself, turn the option off and on again.

## Third-party parts

- `modules/*.bin`: signed modules from PawnIO.Modules 0.2.11 by namazso, LGPL-2.1 (`modules/COPYING`). Source: https://github.com/namazso/PawnIO.Modules
- `assets/*.ttf`: Geist by The Geist Project Authors, SIL Open Font License (`assets/Geist-OFL.txt`), trimmed to the characters used here.
- Register details were checked against LibreHardwareMonitor (MPL-2.0) and the Linux drivers.
