# Guide

Everything Zervitor does, in detail. The short version is in the [readme](../README.md).

## What it reads

| Reading | Works on |
|---|---|
| CPU load, RAM | Every PC |
| CPU temperature | AMD Ryzen and Intel Core, with PawnIO on 64-bit Windows |
| CPU clock | AMD Ryzen and Intel Core with PawnIO. Without it, the clock that Windows reports |
| CPU power | AMD Ryzen and Intel Core with PawnIO. Without it, PCs where Windows has an energy meter |
| GPU | NVIDIA, AMD and Intel. With several, the separate one with the most memory. Its own memory (VRAM) is shown beside the RAM. Built-in graphics besides it (iGPU) can be turned on in Settings; its power is part of the CPU's. Intel gives no power, and built-in Intel graphics often no temperature |
| CPU fan and pump | Many Nuvoton and ITE sensor chips, with PawnIO on 64-bit Windows. The pump only on boards listed in `features/fans/board.rs` |
| Whole system power | An estimate for desktop PCs: CPU and GPU, plus typical values for the other parts and the losses, without the screen. Not on ARM. The values are in `features/power/mod.rs` |

HWiNFO and Fan Control are not needed.

PawnIO has no 32-bit version, and its sensors don't work on ARM. There, Zervitor doesn't offer to install it, and the title says "No CPU temperature". What Windows calls thermal zones is left out, since they can be any place inside the PC. The 32-bit version only runs on 32-bit Windows, because a 64-bit Windows would hide from it what starts with Windows.

## Controls

| Do this | To |
|---|---|
| Rest the mouse on the strip at the screen edge | See the main numbers |
| Click | Open the full panel |
| Click the pin | Keep the panel open |
| Click the RAM, or right-click and pick Programs | See what each program costs, and pause or close it |
| Click the sliders, or right-click and pick Settings | Start with Windows, choose a dark or light theme and a small, medium or large size, pick which readings to show, see the version, update, restart, uninstall |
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
- Each time Zervitor pauses a program, it moves the mouse one pixel and back, to see that the mouse and the keyboard don't wait for that program. While something is full screen or nobody is at the PC, it does that later.
- A program that is on the screen, plays sound, runs commands or is needed by another one is not paused until it is done, and can't be closed here.
- Closing gives back all of the RAM. Pausing gives back about two thirds of it, since Windows keeps a compressed copy to wake the program quickly.
- If Zervitor ends for any reason, Windows wakes everything that is paused.
- If a closed program runs again, the page says what started it. Zervitor doesn't fight it.
- Left alone and not listed: Windows itself, security and cheat protection, drivers and hardware tools, everything that serves sound, mouse or keyboard, and whatever runs as administrator or as a service. The list is in `features/programs/rules.rs`.
- Programs that show files from elsewhere, such as Google Drive, can only be closed. File Explorer would hang while they are paused.
- Don't pause an online game. It loses its connection, and its cheat protection may take the pause for cheating.
- Pausing needs Windows 11. Before that, only **Keep** and **Close** work.

## Coming from Auspex

Up to version 0.5.1, Zervitor was called Auspex. Press **Update** in its settings. If that finds nothing, download the [latest release](https://github.com/Zerefez/zervitor/releases/latest) and start it once. Zervitor closes Auspex and takes over your settings, the programs you closed or paused, and **Start with Windows**. Don't uninstall Auspex first: that lets the programs you closed start with Windows again, and Zervitor could not know about them.

If you got Auspex from Scoop, install Zervitor with Scoop, start it once, and then run `scoop uninstall auspex`.

## On Linux

The Linux version is new, and you build it yourself: `cargo build --release`, then start `target/release/zervitor`. Put the file where it can stay before you turn on **Start at sign-in**. It needs X11. On Wayland it runs through XWayland, which most desktops have.

The strip, the peek, the panel, the settings and the menu work as on Windows. This is different:

- There is no **Programs** page, so nothing can be paused or closed.
- There is no icon by the clock. Right-click the widget for the menu.
- Nothing looks for new versions. Settings show where to find them.
- It doesn't ask for administrator rights and installs no driver. It reads what the kernel offers every user.
- On Wayland, it can't see when an app that doesn't use X11 is in full screen, so it may stay above it. Clicks on the clear corners of the widget don't reach what is behind them, and a click in such an app doesn't close the menu, which goes away by itself once the mouse has left it.

| Reading | Where it comes from |
|---|---|
| CPU temperature | The drivers `k10temp`, `zenpower`, `coretemp` or `cpu_thermal` |
| CPU power | The energy counters under `/sys/class/powercap`. Most distributions let only root read them, and then Zervitor shows a dash |
| GPU | NVIDIA through its own driver, AMD and Intel through the kernel. Intel gives no load. A laptop's separate card is not woken up, and is read only every 15 seconds while it has nothing to do, so it can fall asleep |
| CPU fan and pump | Fans that the kernel has a name for. Otherwise Nuvoton and ITE chips, as on Windows. Many boards first need the module `nct6775` or `it87` |

To see CPU power, you can let every user read the counters. Other programs can then read them too, and [in theory guess secrets from them](https://platypusattack.com), which is why it is off:

```
sudo chmod o+r /sys/class/powercap/intel-rapl:*/energy_uj
```

That lasts until the next restart.

The settings are in `~/.config/zervitor`. **Uninstall** removes them, the start at sign-in, and the program itself if it is in your home folder.

## Safety

- It only reads the hardware. It never changes clocks, voltages, limits or fan speeds. On some Nuvoton chips it clears one lock bit that hides the fan readings, as HWiNFO does.
- It pauses or closes a program only if you pick that for it. To keep a program closed, it uses the same switches as the **Startup apps** page of Task Manager, and for tasks that of Task Scheduler. It deletes nothing, and writes down how everything was before it changes it.
- What you picked is in `programs-<user>.txt` in Program Files, where only an administrator can change it.
- It installs PawnIO only when you say yes. The installer comes from PawnIO's release page and runs only if its checksum is the one in `features/driver/windows.rs`.
- It looks for a new version on GitHub when you open Settings, at most once an hour, or when you click **Check**. It installs one only when you click **Update**. The download must match the checksum of that release.
- It uses the same system-wide locks as other monitoring tools, so they don't disturb each other.
- A failed reading shows as a dash, never as an old or made-up number.
- **Start with Windows** runs a copy in Program Files, where only an administrator can change it. The **Update** button updates that copy too, always with the version for your kind of Windows. A copy from Scoop, Chocolatey or winget shows the command for a newer version instead, since these check their files. That command doesn't reach the copy in Program Files, which has its own **Update** button. After building a version yourself, turn the option off and on again.
- **Uninstall** removes this copy, the task that starts it, the settings, what you picked for programs, and the program itself. It switches on again whatever starts the programs you closed, but doesn't open them. `scoop uninstall zervitor` and `choco uninstall zervitor` do the same through `zervitor.exe --uninstall`. It always needs administrator rights. What another user of the PC picked stays, and so does PawnIO. For a copy from winget, run `winget uninstall zervitor` afterwards.
