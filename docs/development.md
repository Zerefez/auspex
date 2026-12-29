# Development

## Build

```
cargo build --release
cargo test
cargo run --example preview -- <folder>
cargo run --example programs
```

For another kind of Windows, add its target once, then name it in each command:

```
rustup target add aarch64-pc-windows-msvc i686-pc-windows-msvc
cargo build --release --target i686-pc-windows-msvc
```

GitHub checks the formatting, lints, tests and the build for all three kinds of Windows on every push to `main` and every pull request, and keeps the programs from each run for two weeks.

**Release a version:** set `version` in `Cargo.toml`, build once so `Cargo.lock` follows, and commit. Then push a tag with the same number. GitHub tests it again and publishes the programs with their checksums:

```
git tag v0.1.0
git push origin v0.1.0
```

**Scoop, winget and Chocolatey:** `packaging/` has the files that describe Auspex to them. Each release fills in the version and checksums with `packaging/make.sh`, and publishes `auspex.json` for Scoop. It then commits the same file to `bucket/`, which makes this repository a Scoop bucket, so run `git pull` after a release. The files for winget go to [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) with a pull request:

```
gh release download v0.4.0 --pattern SHA256SUMS.txt
packaging/make.sh 0.4.0 SHA256SUMS.txt packages
winget validate packages/winget
```

The same folder then has the package for Chocolatey. It needs version 0.5.1 or later, since earlier ones don't know Chocolatey. Build it on a PC with Chocolatey, and send it in with the API key from your account at [community.chocolatey.org](https://community.chocolatey.org/account):

```
choco pack packages/chocolatey/auspex.nuspec
choco push auspex.0.5.1.nupkg --source https://push.chocolatey.org/ --api-key <key>
```

**See the downloads:** the readme shows how often `auspex.exe` was downloaded, over all versions. Updates count too. For each file of each version:

```
gh api repos/Zerefez/auspex/releases --paginate --jq '.[] | .tag_name as $v | .assets[] | "\($v) \(.download_count) \(.name)"'
```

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

## Check the accuracy

Open HWiNFO, turn on **Shared Memory Support** in its settings, and run `sensor_test.exe`. It compares every reading for a minute, puts full load on the CPU for the middle third, and saves `report.txt`. If the widget is running, the report also shows its RAM and CPU use.

## Pictures in the readme

They are made from the pictures of `cargo run --example preview`, so they show sample values.
