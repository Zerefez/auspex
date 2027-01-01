![Zervitor, a small system monitor for Windows that hides in the screen edge](docs/banner.png)

# Zervitor

[![Downloads](https://img.shields.io/github/downloads/Zerefez/zervitor/zervitor.exe?displayAssetName=false&label=downloads&color=008f84)](https://github.com/Zerefez/zervitor/releases)

See the temperatures, load, fans, RAM and power of your PC in a widget that auto-hides in the screen edge, and suspend (pause) or close background programs to free up RAM. For Windows and Linux. One small native Rust file (~1.5 MB), free and open source.

Try the interactive preview at [zervitor.app](https://zervitor.app), read the [CPU temperature and RAM guide](https://zervitor.app/windows-11-cpu-temperature-and-ram), or see [how Zervitor compares to HWiNFO, Task Manager and LibreHardwareMonitor](https://zervitor.app/compare).

## Install

1. Download Zervitor from the [latest release](https://github.com/Zerefez/zervitor/releases/latest) and open it. Most PCs need `zervitor.exe`.
2. Windows may warn you, because the program isn't signed. If you trust it, pick **More info**, then **Run anyway**.
3. Say yes to administrator rights and to PawnIO, a free driver. Windows has no other way to read CPU temperature and fans.

| Your Windows | File | What works |
|---|---|---|
| 64-bit, Intel or AMD | `zervitor.exe` | Everything |
| ARM, such as Snapdragon | `zervitor-arm64.exe` | No CPU temperature, CPU fan or pump. CPU power only on some PCs |
| 32-bit | `zervitor-x86.exe` | The same as on ARM |

Pausing programs needs Windows 11.

**On Linux**, paste this into a terminal:

```
mkdir -p ~/.local/bin && cd ~/.local/bin && wget -O zervitor https://github.com/Zerefez/zervitor/releases/latest/download/zervitor-linux-x64 && chmod +x zervitor && setsid -f ./zervitor
```

That is all. Zervitor opens, and from then on it is in your apps menu. It does the same as on Windows, and runs without administrator rights. Only the CPU power needs your password, once, if you want to see it. The [guide](docs/guide.md#on-linux) has the few differences.

Linux is new in 0.7.0. It was tested on Ubuntu in virtual machines, which have no real sensors. If a temperature, fan or graphics card is missing or wrong on your PC, please [open an issue](https://github.com/Zerefez/zervitor/issues).

**With [Scoop](https://scoop.sh)**, which picks the right file by itself:

```
scoop install https://github.com/Zerefez/zervitor/releases/latest/download/zervitor.json
```

Or add Zervitor as a bucket, so `scoop search` finds it too:

```
scoop bucket add zervitor https://github.com/Zerefez/zervitor
scoop install zervitor
```

For a newer version, quit Zervitor and run `scoop update zervitor`.

**With [Chocolatey](https://community.chocolatey.org/packages/zervitor):**

```
choco install zervitor
```

For a newer version, run `choco upgrade zervitor`.

## How to use it

![Hidden, with the mouse on it, and open](docs/steps.png)

1. Zervitor waits as a thin strip at the screen edge.
2. Rest the mouse on it to see the main numbers.
3. Click to open everything. Click the pin to keep it open.

Drag it up or down to move it. Right-click it for the menu. Teal is normal, orange is warm, red is too hot.

## Free up RAM

![The Programs page and the settings](docs/pages.png)

Click the RAM to open **Programs**, and pick what should happen to each one:

- **Keep:** nothing changes. This is how every program starts.
- **Pause:** it stops completely and gives back most of its RAM. It wakes when you go back to it. Until then it can't notify you, sync or download.
- **Close:** it closes and no longer starts when you sign in. **Undo** brings it back.

The system, security, drivers and cheat protection are left alone. Don't pause an online game.

## Uninstall

Open **Settings** and click **Uninstall**. With Scoop, run `scoop uninstall zervitor`, or with Chocolatey, run `choco uninstall zervitor`.

All of them also remove the settings, and let the programs you closed start by themselves again. On Windows, the driver PawnIO stays, since other tools such as Fan Control may use it. You can remove it in Windows, under **Installed apps**.

## Good to know

- **Settings** has the theme, the size, which numbers to show, starting with Windows, updates, and uninstalling.
- Zervitor only reads your hardware. It never changes clocks, voltages or fan speeds.
- On Windows, it uses PawnIO (a modern, signed driver) instead of WinRing0, which Windows Defender flags on older monitoring tools.
- No account, no ads, no tracking.
- Releases aren't signed yet. The [code signing policy](docs/code-signing-policy.md) says how to check where a file comes from, who approves a release, and when Zervitor goes online.

More: [full guide](docs/guide.md) · [build and change it](docs/development.md) · [contribute](CONTRIBUTING.md)

## License

[MIT](LICENSE). The parts from others are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
