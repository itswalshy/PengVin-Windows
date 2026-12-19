# Windows 11 x64 development guide

There is no playable Windows installer at this revision. The historical v0.1.x
releases are for Inspector. The new port starts from the original
[upstream snapshot](https://github.com/itswalshy/PengVin-Windows/commit/a0a58dd).
Its 2,238 tracked files were checked against the supplied archive for content and
Git file mode. The archive's SHA-256 is
`dbdf52f951e7ad5c14bc691d8280d6a0eaa9ac3cf5285dfbe3413f76e53e6d74`.

## Check the port on Windows

Use x64 Windows 11 with Git, rustup and Visual Studio Build Tools with Desktop
development with C++ and the Windows SDK. Run the following from a PowerShell
prompt in the checkout. Rustup selects the version in `rust-toolchain.toml`.
Leave the repository lockfile in place.

```powershell
rustup show active-toolchain
cargo test --locked --lib -p pengvin-host -p pengvin-core -p pengvin-vulkan
cargo test --locked --lib -p pengvin-formats -p pengvin-mod -p pengvin-pe -p pengvin-profile
cargo test --locked --lib -p pengvin-gui
cargo test --locked -p pengvin-gui --test native_controller -- --ignored --nocapture
```

The last command opens a real Slint window, starts the input worker after
window creation and joins it on exit. It needs a desktop. A controller is
optional. Testing button mappings and reconnect behavior with hardware is
still required. Settings use the Roaming AppData known folder under `PengVIn`.
Machine-specific files use Local AppData under `PengVIn`, with separate
`Cache` and `State` directories.

For the shader tests install recent Vulkan SDK tools with `spirv-val` on PATH
and support for the Vulkan 1.4 target environment. The graphics tests need a
Vulkan 1.3 driver with synchronization2. The loader opens the system copy of
`vulkan-1.dll`. Keep private copies of the loader out of application packages.

```powershell
spirv-val --version
cargo test --locked --lib -p pengvin-shader
cargo test --locked -p pengvin-vulkan --test dispatch -- --ignored --nocapture
```

The graphics suite clears a 127 × 63 RGBA8 image, copies it to a host buffer,
waits for a fence and checks all 8,001 pixels. The Windows test also creates a
hidden HWND and checks whether a graphics queue can present to its surface.
A successful surface query alone does not exercise swapchain presentation.
None of these tests requires proprietary content.

## Compatibility and remaining work

| Subsystem | Available for Windows | Remaining work |
| --- | --- | --- |
| Core and settings | DXGI adapter metadata, dedicated memory, LUID, known folders, shared configuration | Validate actual adapter selection on multi-GPU PCs |
| Input and GUI | Slint navigation, XInput polling and worker lifecycle | Title input, mouse capture, keyboard handling, complete launcher callbacks and accessibility review |
| Workers | Clock and wait primitives, CPU sets, hybrid placement policy, worker registry, process and thread CPU time | Verify scheduling and frame pacing on a physical hybrid CPU |
| Memory | Anonymous pages, protection changes and teardown through Win32 | Title address space, aliasing, dirty-page tracking and residency |
| Graphics | System Vulkan loader, shared dispatch, image readback and Win32 surface creation | Visible title window, presentation, shader cache and GPU memory integration, HDR and frame pacing |
| Shaders and formats | Shared compiler, texture and audio formats, PE and COFF parsing | Full hardware translation and output comparisons on NVIDIA and AMD |
| Diagnostics | Read existing PVPROF2 files, reconstruct interrupted writes, export existing GPU timing data | Native Windows capture, crash diagnostics and benchmark runs |
| Mods | Preserved C structure sizes and Win32 pipe ownership for the programs API | Windows helper integration, isolation, authorized content and launcher controls |
| Runtime | Upstream code retained in source | Windows backends for loader, HLE, files, networking, audio and title services |
| Distribution | Historical downloads attached to their GitHub releases | Build, install, update, launch and uninstall the finished native edition on a clean PC |

### Full application build

```powershell
cargo check --locked -p pengvin
```

This command is expected to fail on Windows during the port. The executable
and multiple runtime crates still depend directly on `pengvin-linux`.
The x64 GNU cross-check reached 431 compiler errors in that crate, including
Unix descriptors, POSIX signals, Linux memory mapping, input, DRM and
system calls. Later crates may have additional failures. The upstream
`pengvin-win32` crate implements guest-facing APIs on Linux. Its name does
not imply a Windows host backend. The Linux kernel profiling helper and
Linux-specific vendor libraries are outside the Windows build path.

The target is an i9-13900KF with an RTX 4060 Ti 8 GB and 32 GB of RAM at
2560 × 1440 and 240 Hz. No performance numbers are available. Before release,
repeat the tests on this configuration and modern AMD hardware. Record the OS
build, driver, adapter, preset, refresh rate, test content and revision.
Separate cold shader-cache runs from warm runs. Compare median, 95th and 99th
percentile frame times, peak VRAM, host memory and input latency. Check
resize, focus loss, unplug and reconnect, and recovery from device loss.

## Verification record

The Windows jobs tested [a1ef739](https://github.com/itswalshy/PengVin-Windows/commit/a1ef739).
The suites overlap. The counts below are separate runs.

| Environment | Checks and observations |
| --- | --- |
| [Windows Server 2025 x64, MSVC](https://github.com/itswalshy/PengVin-Windows/actions/runs/50459771035/job/155696428564) | 113 native library tests passed, two hardware-dependent format cases ignored. The driver-dependent Vulkan suite and the shader suite compiled. |
| [Windows desktop lifecycle](https://github.com/itswalshy/PengVin-Windows/actions/runs/50459771035/job/155696428284) | Seven navigation tests passed. The eighth test opened the Slint window and joined the controller worker on exit. |
| [Ubuntu host regression suite](https://github.com/itswalshy/PengVin-Windows/actions/runs/50459997675) | 37 shared tests and 114 Linux tests passed, 50 Linux tests ignored. All 40 tests passed in the alternative Windows wait configuration. The core dump filter case needs a full kernel with `/proc/self/coredump_filter`, absent from the cloud sandbox. |
| [Mesa Vulkan with Khronos validation](https://github.com/itswalshy/PengVin-Windows/actions/runs/50459771107) | Pixel readback passed with no reported validation errors. |
| Linux x64 component suite | 767 default library tests passed across the eight crates below. Two optional AVX2 tests and the 1,000-seed shader test also passed. The test requiring an external `known-shaders.bin` cache was left out. |
| Windows GNU cross-build | All eight component test binaries linked. The full executable still fails at the Linux backend. |

### Renderer stability

On Linux with Mesa software Vulkan, the renderer suite at
[b6d7a45](https://github.com/itswalshy/PengVin-Windows/commit/b6d7a45)
passed 577 enabled tests serially, with 32 ignored. The full-copy test checks
for a kernel refusal before expecting the second page to appear early. This
environment returned EPERM when asked for write tracking.

Parallel runs intermittently terminated with SIGSEGV. Four consecutive
parallel reruns passed. The cause remains unresolved. Retain the serial run
for a reproducible comparison and repeat with default concurrency when
investigating the crash.

```sh
cargo test --locked -p pengvin-vk --lib -- --test-threads=1
cargo test --locked -p pengvin-vk --lib
```

## Linux regression and cross-build checks

The cloud checkout uses Rust's x64 GNU Windows target and MinGW-w64. Native
Windows checks use MSVC in [Windows CI](../.github/workflows/windows.yml).
The pinned Rust toolchain and required host build tools must be on PATH.
On Debian, `gcc-mingw-w64-x86-64` provides the Windows linker.

```sh
rustup target add x86_64-pc-windows-gnu
cargo test --locked -p pengvin-host --lib --features test-windows-waits
cargo test --locked -p pengvin-linux --lib thread::
cargo test --locked --lib -p pengvin-core -p pengvin-host -p pengvin-mod \
    -p pengvin-formats -p pengvin-pe -p pengvin-profile -p pengvin-shader -p pengvin-vulkan
cargo check --locked -p pengvin-vk -p pengvin-gpu
cargo test --locked --target x86_64-pc-windows-gnu --lib --no-run \
    -p pengvin-core -p pengvin-host -p pengvin-mod -p pengvin-formats \
    -p pengvin-pe -p pengvin-profile -p pengvin-shader -p pengvin-vulkan
cargo test --locked --target x86_64-pc-windows-gnu -p pengvin-vulkan --test dispatch --no-run
```

The [Vulkan transfer workflow](../.github/workflows/vulkan.yml) runs the pixel
check on Mesa lavapipe with Khronos validation enabled. This provides a
repeatable software check of dispatch and synchronization. Test results on
this driver cannot establish NVIDIA or AMD hardware performance.

## Maintaining the fork

Keep operating system code in the host backends and share policies and tests.
Use the imported snapshot for upstream comparisons. Check Linux regressions
when moving shared code and retain the [license](../LICENSE),
[credits](../README.md#credits) and [third-party notices](../THIRD-PARTY.md).
Release only tested builds with the corresponding source and license notices.
Exclude proprietary game files and vendor components without redistribution
rights. Attach downloads directly to GitHub Releases so temporary asset
branches are unnecessary.
