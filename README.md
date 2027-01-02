![Zervitor, a small system monitor for Windows that hides in the screen edge](docs/banner.png)

# Zervitor

[![Downloads](https://img.shields.io/github/downloads/Zerefez/zervitor/zervitor.exe?displayAssetName=false&label=downloads&color=008f84)](https://github.com/Zerefez/zervitor/releases)

See the temperatures, load, fans, RAM and power of your PC in a widget that auto-hides in the screen edge, and suspend (pause) or close background programs to free up RAM. For Windows and Linux. One small native Rust file (~1.5 MB), free and open source.

Try the interactive preview at [zervitor.app](https://zervitor.app), read the [CPU temperature and RAM guide](https://zervitor.app/windows-11-cpu-temperature-and-ram), or see [how Zervitor compares to HWiNFO, Task Manager and LibreHardwareMonitor](https://zervitor.app/compare).

## Install

There is no account and no setup program. Zervitor is a single file. Click your system for the steps.

<details>
<summary><h3>Windows</h3></summary>

For Windows 10 and 11. Pausing programs needs Windows 11.

1. **Download [`zervitor.exe`](https://github.com/Zerefez/zervitor/releases/latest/download/zervitor.exe).** It fits most PCs. For others, open **ARM or 32-bit PC** below.
2. **Open the file.** Windows may warn you, because the program isn't signed. If you trust it, pick **More info**, then **Run anyway**.
3. **Say yes to administrator rights.** Windows gives the sensors to nobody else.
4. **Say yes to PawnIO**, a free driver. Windows has no other way to read CPU temperature and fans. If you say no, the rest still works.
5. **Rest the mouse on the thin strip** at the right edge of the screen. Click it to open everything.
6. **To keep it after a restart**, right-click the strip and turn on **Start with Windows**.

**Update:** open **Settings** and click **Update** when a new version is ready.

<details>
<summary><b>ARM or 32-bit PC</b></summary>

Look under **Settings > System > About**, at **System type**.

| System type | File | What works |
|---|---|---|
| 64-bit operating system, x64-based processor | [`zervitor.exe`](https://github.com/Zerefez/zervitor/releases/latest/download/zervitor.exe) | Everything |
| 64-bit operating system, ARM-based processor (such as Snapdragon) | [`zervitor-arm64.exe`](https://github.com/Zerefez/zervitor/releases/latest/download/zervitor-arm64.exe) | No CPU temperature, CPU fan or pump. CPU power only on some PCs |
| 32-bit operating system, x86-based processor | [`zervitor-x86.exe`](https://github.com/Zerefez/zervitor/releases/latest/download/zervitor-x86.exe) | The same as on ARM |

</details>

<details>
<summary><b>With winget</b></summary>

winget comes with Windows 11 and most Windows 10 PCs, and picks the right file by itself. It can be a version behind.

1. Install it:

   ```
   winget install Zerefez.Zervitor
   ```

2. Open a new terminal, type `zervitor`, and go on with step 3 above.

For a newer version, quit Zervitor and run `winget upgrade Zerefez.Zervitor`.

</details>

<details>
<summary><b>With Scoop</b></summary>

[Scoop](https://scoop.sh) picks the right file by itself.

1. Install it:

   ```
   scoop install https://github.com/Zerefez/zervitor/releases/latest/download/zervitor.json
   ```

2. Open **Zervitor** from the Start menu, and go on with step 3 above.

For a newer version, quit Zervitor and run `scoop update zervitor`. To find it with `scoop search` too, add it as a bucket first: `scoop bucket add zervitor https://github.com/Zerefez/zervitor`, then `scoop install zervitor`.

</details>

<details>
<summary><b>With Chocolatey</b></summary>

[Chocolatey](https://community.chocolatey.org/packages/zervitor) picks the right file by itself. It can be a version behind.

1. Open a terminal as administrator and install it:

   ```
   choco install zervitor
   ```

2. Open **Zervitor** from the Start menu, and go on with step 3 above.

For a newer version, run `choco upgrade zervitor`.

</details>

</details>

<details>
<summary><h3>Linux</h3></summary>

For 64-bit Intel and AMD processors, and distributions from 2022 or later, on X11 and Wayland.

1. **Open a terminal.** On many desktops, press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>T</kbd>.
2. **Paste this line and press Enter.** It downloads Zervitor to `~/.local/bin` and starts it, without administrator rights:

   ```
   mkdir -p ~/.local/bin && cd ~/.local/bin && wget -O zervitor https://github.com/Zerefez/zervitor/releases/latest/download/zervitor-linux-x64 && chmod +x zervitor && setsid -f ./zervitor
   ```

3. **Zervitor opens** at the right edge of the screen. From now on it is in your apps menu too.
4. **To see the CPU power**, click **Allow** at the top of the panel. Linux asks for your password once. Everything else works without it.
5. **To keep it after a restart**, right-click Zervitor and turn on **Start at sign-in**.

**Update:** open **Settings** and click **Update** when a new version is ready.

Linux is new since 0.7.0. It was tested on Ubuntu in virtual machines, which have no real sensors. If a temperature, fan or graphics card is missing or wrong on your PC, please [open an issue](https://github.com/Zerefez/zervitor/issues). The [guide](docs/guide.md#on-linux) has the few differences from Windows.

</details>

## How to use it

![Hidden, with the mouse on it, and open](docs/steps.png)

1. Zervitor waits as a thin strip at the screen edge.
2. Rest the mouse on it to see the main numbers.
3. Click to open everything. Click the pin to keep it open.

Drag it up or down to move it. Right-click it for the menu. Teal is normal, orange is warm, red is too hot.

<p align="center">
  <img src="docs/demo.gif" alt="Zervitor sliding out from the screen edge, showing cool, warm and hot temperatures, pausing background apps, and switching between dark and light themes" width="340" />
</p>

## Free up RAM

![The Programs page and the settings](docs/pages.png)

Click the RAM to open **Programs**, and pick what should happen to each one:

- **Keep:** nothing changes. This is how every program starts.
- **Pause:** it stops completely and gives back most of its RAM. It wakes when you go back to it. Until then it can't notify you, sync or download.
- **Close:** it closes and no longer starts when you sign in. **Undo** brings it back.

The system, security, drivers and cheat protection are left alone. Don't pause an online game.

## Uninstall

Open **Settings** and click **Uninstall**. With Scoop, run `scoop uninstall zervitor`, or with Chocolatey, run `choco uninstall zervitor`. With winget, click **Uninstall** first, and then run `winget uninstall Zerefez.Zervitor`.

All of them also remove the settings, and let the programs you closed start by themselves again. On Windows, the driver PawnIO stays, since other tools such as Fan Control may use it. You can remove it in Windows, under **Installed apps**.

## Good to know

- **Settings** has the theme, the size, the screen edge, which numbers to show, starting with Windows, showing it over full-screen apps, updates, and uninstalling.
- Zervitor only reads your hardware. It never changes clocks, voltages or fan speeds.
- On Windows, it uses PawnIO (a modern, signed driver) instead of WinRing0, which Windows Defender flags on older monitoring tools.
- No account, no ads, no tracking.
- Releases aren't signed yet. The [code signing policy](docs/code-signing-policy.md) says how to check where a file comes from, who approves a release, and when Zervitor goes online.

More: [full guide](docs/guide.md) · [build and change it](docs/development.md) · [contribute](CONTRIBUTING.md)

## License

[MIT](LICENSE). The parts from others are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
