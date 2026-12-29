![Auspex, a small system monitor for Windows that hides in the screen edge](docs/banner.png)

# Auspex

See the temperatures, load, fans, RAM and power of your PC, and pause or close programs you don't need right now. One small file, free and open source.

## Install

1. Download `auspex.exe` from the [latest release](https://github.com/Zerefez/auspex/releases/latest) and open it.
2. Windows may warn you, because the program isn't signed. If you trust it, pick **More info**, then **Run anyway**.
3. Say yes to administrator rights and to PawnIO, a free driver. Windows has no other way to read CPU temperature and fans.

It needs 64-bit Windows. Pausing programs needs Windows 11.

## How to use it

![Hidden, with the mouse on it, and open](docs/steps.png)

1. Auspex waits as a thin strip at the screen edge.
2. Rest the mouse on it to see the main numbers.
3. Click to open everything. Click the pin to keep it open.

Drag it up or down to move it. Right-click it for the menu. Teal is normal, orange is warm, red is too hot.

## Free up RAM

![The Programs page and the settings](docs/pages.png)

Click the RAM to open **Programs**, and pick what should happen to each one:

- **Keep:** nothing changes. This is how every program starts.
- **Pause:** it stops completely and gives back most of its RAM. It wakes when you go back to it. Until then it can't notify you, sync or download.
- **Close:** it closes and no longer starts with Windows. **Undo** brings it back.

Windows, security, drivers and cheat protection are left alone. Don't pause an online game.

## Uninstall

1. In **Programs**, click **Undo** for every program you closed, so it can start with Windows again.
2. In **Settings**, turn off **Start with Windows**. Then right-click Auspex and quit it.
3. Delete the `auspex.exe` you downloaded, and the folders `C:\Program Files\auspex` and `%LOCALAPPDATA%\auspex`.
4. Remove **PawnIO** under **Installed apps** in Windows, unless another tool uses it, such as Fan Control.

## Good to know

- **Settings** has the theme, the size, which numbers to show, starting with Windows, and updates.
- Auspex only reads your hardware. It never changes clocks, voltages or fan speeds.
- No account, no ads, no tracking.

More: [full guide](docs/guide.md) · [build and change it](docs/development.md) · [contribute](CONTRIBUTING.md)

## Code signing policy

Releases aren't signed yet. The [code signing policy](docs/code-signing-policy.md) says what is planned, who approves a release, and when Auspex goes online.

## License

[MIT](LICENSE). The parts from others are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
