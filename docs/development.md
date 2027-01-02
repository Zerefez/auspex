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

On Linux, the same commands work. You need Rust from https://rustup.rs and a C compiler for its linker, such as `gcc`. From Windows, this checks the code for Linux without building it:

```
rustup target add x86_64-unknown-linux-gnu
cargo clippy --locked --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
```

GitHub checks the formatting, lints, tests and the build for all three kinds of Windows and for Linux on every push to `main` and every pull request, and keeps the programs from each run for two weeks.

**Release a version:** set `version` in `Cargo.toml`, build once so `Cargo.lock` follows, and commit. Then push a tag with the same number. GitHub tests it again and publishes the programs with their checksums:

```
git tag v0.1.0
git push origin v0.1.0
```

**Scoop, winget and Chocolatey:** `packaging/` has the files that describe Zervitor to them. `packaging/make.sh` fills in the version and checksums, and each release sends them on:

- **Scoop:** the release has `zervitor.json`. The same file is committed to `bucket/`, which makes this repository a Scoop bucket, so run `git pull` after a release. The secret `SCOOP_DEPLOY_KEY` in the environment `scoop` is a deploy key that may push to `main` without an approval. Only version tags can use it.
- **Chocolatey:** the package is built and sent in. The secret `CHOCOLATEY_API_KEY` is the API key from the account at [community.chocolatey.org](https://community.chocolatey.org/account).
- **winget:** `packaging/send-winget.sh` opens a pull request at [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs). The secret `WINGET_TOKEN` is a [classic token](https://github.com/settings/tokens) with `public_repo`, from the account that has a fork of that repository.

Chocolatey and Microsoft look at each version before people get it. Without its secret, a step is left out with a warning. To try again, for example after a token has expired, run the workflow **Packages** with the tag. It skips what was already sent:

```
gh workflow run packages.yml -f tag=v0.7.2
```

**See the downloads:** the readme shows how often `zervitor.exe` was downloaded, over all versions. Updates count too. For each file of each version:

```
gh api repos/Zerefez/zervitor/releases --paginate --jq '.[] | .tag_name as $v | .assets[] | "\($v) \(.download_count) \(.name)"'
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
  platform/         small safe wrappers around Windows, and in linux/ around Linux
  bin/sensor_test/  compares the sensors with HWiNFO
examples/preview.rs   saves every state as a picture
examples/programs.rs  lists the programs of this PC and what Zervitor would do with them
```

**Windows and Linux:** what both need has the same name on both, so the layers above don't ask which one it is. In `features/`, a file ending in `_linux.rs` takes the place of the one without it. `app/window.rs` is the window on Windows, and `app/linux/` the one on X11.

**Change the look:** `design_system/tokens.rs`.

**Change the icon:** `design_system/mark.rs`, then `cargo run --example icon`.

**Add a reading:** make a folder in `features/`, implement `Section` for it, and list it in `widget/shown.rs` and `widget/snapshot.rs`.

**Add your motherboard:** list its fan headers in `features/fans/board.rs`.

## Check the accuracy

Open HWiNFO, turn on **Shared Memory Support** in its settings, and run `sensor_test.exe`. It compares every reading for a minute, puts full load on the CPU for the middle third, and saves `report.txt`. If the widget is running, the report also shows its RAM and CPU use.

Linux has no HWiNFO. There, `cargo run --bin sensor_test` prints what Zervitor reads and the sensor chips that the kernel knows.

## Pictures in the readme

They are made from the pictures of `cargo run --example preview`, so they show sample values.
