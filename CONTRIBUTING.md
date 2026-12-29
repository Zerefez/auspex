# Contributing

Bug reports, ideas and code are welcome.

## A reading is missing or wrong

Open an [issue](https://github.com/Zerefez/auspex/issues) with:

- your processor, graphics card and motherboard
- your Windows version
- what Auspex shows, and what you expected

If you have HWiNFO, add `report.txt` from `sensor_test.exe`. [Check the accuracy](docs/development.md#check-the-accuracy) says how. Have a look at the file before you post it, since everybody can read it here.

Tested so far on a Ryzen desktop with an NVIDIA card. Reports from Intel processors, AMD and Intel graphics, and laptops help the most.

## Change the code

You need Windows and Rust from https://rustup.rs with the C++ build tools. Before you open a pull request, run what GitHub runs too:

```
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

`cargo test` needs a terminal with administrator rights, because the programs ask for them. Without them, set `__COMPAT_LAYER` to `RunAsInvoker` first.

- Each layer may only use the ones below it. They are listed under [Structure](docs/development.md#structure).
- To see a change in the look, run `cargo run --example preview -- <folder>`. It saves every state as a picture.
- Auspex only reads the hardware. Changes that write clocks, voltages, limits or fan speeds don't fit.
- No program is paused or closed unless the user picked that for it.

By contributing, you agree that your work is under the [MIT License](LICENSE).
