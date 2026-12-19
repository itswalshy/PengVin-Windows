# PengVin-Windows

## PengVIn Inspector for Windows 11 x64

**[Download Launcher.exe](https://github.com/itswalshy/PengVin-Windows/raw/refs/heads/release-assets/v0.1.1/Launcher.exe)**

Open **Launcher.exe** and choose **Install**. Inspector opens automatically and checks your hardware. Find it again under **Start → PengVIn Inspector**. No ZIP extraction, administrator access or separate runtime installation is required.

This experimental utility **cannot launch the game**. It is unsigned and has not been run on Windows yet. Windows may display a security warning. The private download requires a GitHub account with repository access.

## Using Inspector

Close Inspector before reinstalling. Remove it in **Settings → Apps → Installed apps**. Adapter checks need a current graphics driver with Vulkan 1.3. Other tools work without Vulkan.

- **Scan hardware** checks AVX2 and logical parallelism, walks the current process address map and lists Vulkan adapters. Local heap size is capacity, not currently free VRAM. A sparse buffer creation result says nothing about rendering or actual residency. Save report writes the current panel to a UTF-8 text file. The program sends no telemetry.
- **Frame intervals** reads a UTF-8 text file of positive integer nanoseconds, one frame interval per line, up to 60 seconds each. Use a contiguous measured segment, excluding warmup. Upstream statistics require at least 100 and 1,000 samples for the two low rates. This analyzes supplied measurements. It does not capture them.
- **Inspect PE** reads metadata from an authorized AMD64 executable up to 256 MiB without running it. The Inspector itself is a suitable test input.
- **Import** reads a UTF-8 TOML document into memory. Select a resolution after import. **Export copy** changes display.output, display.frame_start and display.frame_latency to the selected output, present_timed and 1. Without import this creates a new profile. Select a new filename to preserve the original. Text input is limited to 16 MiB. Syntax and display table shape are checked. Game-specific settings are not validated. No live settings are applied.

## Build from source

Use Rust 1.100.1 with the GNU x64 Windows target, MinGW-w64 GCC and binutils, Python 3.11+ and NSIS 3.11. On Windows use a MinGW-w64 environment with gcc, windres and makensis on PATH. If needed set WINDRES to the full path of windres.exe. The tested cross-build host was Debian 13 with x86_64-w64-mingw32-gcc and x86_64-w64-mingw32-windres. From the source root run

```
rustup target add x86_64-pc-windows-gnu
python package.py
```

Outputs are under dist. For Linux-hosted checks install SPIRV-Tools 2026.4, glslang and a Vulkan ICD. Run

```
cargo test --locked --workspace --lib
cargo test --locked -p pengvin-shader --lib -- --ignored programs_edited_at_random
cargo test --locked -p pengvin-formats --lib -- --ignored avx2
cargo run --locked
cargo run --locked -- dist/pengvin-inspector.exe
```

Only run the AVX2 tests on AVX2 and POPCNT systems. The Linux executable is a diagnostic test harness. On Windows use the dialog. See COMPATIBILITY.md for the port status, validation scope and upstream update procedure.

## License and attribution

GPL-3.0-or-later. Based on PengVIn and its contributors, credited in UPSTREAM.md. See LICENSE, THIRD-PARTY.md and the generated NOTICES.txt. UPSTREAM.md describes the original Linux project. Its installation instructions do not install this utility. Supply the matching source with any binary redistribution.
