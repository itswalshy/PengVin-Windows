# Compatibility and feature parity

**Experimental subset. No playable Windows runtime.** Base archive PengVIn-main.tar.gz SHA-256 dbdf52f951e7ad5c14bc691d8280d6a0eaa9ac3cf5285dfbe3413f76e53e6d74. The uploaded archive and extracted /workspace/reference/PengVIn-main remain separate from this checkout.

## Scope and evidence

audit.py read 2,238 files including 1,465 Rust sources and 39 Cargo manifests. inventory.csv records file hashes, direct dependencies from ordinary dependency tables, test attributes and a lexical Linux reference count. 299 files matched that heuristic. This is a full file inventory with targeted manual review of the runtime, build and graphics paths. It is not a line-by-line review, an exhaustive dependency graph or legal clearance for other assets. Only four unmodified upstream crates are included. Cargo.lock covers the new workspace.

The original apps/pengvin CLI and launcher configure a title session, with pengvin-loader, pengvin-hle and pengvin-win32 implementing the guest-facing environment. The guest's graphics commands enter pengvin-gpu, which uses pengvin-shader and pengvin-vk. Host memory, waits, timing and process services cross into pengvin-linux throughout that stack. The Windows API names in pengvin-win32 describe guest interfaces.

| Subsystem | Current result | Remaining requirement |
|---|---|---|
| Core and benchmarks | Original bench_stats used for offline samples. Core cross-built. | Replace XDG and sysfs discovery before using core paths or GPU helpers. Port live collection, trace, flight and report integration. |
| PE and formats | PE32+ parser integrated. BCPack, texture and XMA library checked for x64 Windows. | Validate real authorized assets, streaming and audio playback. |
| Shader | Original GFX10 translation and SPIR-V tests preserved. Library cross-checked. | Native driver execution, asynchronous workers, caching and invalidation on driver updates. |
| Host and kernel | VirtualQuery inspects the current process. No memory ownership is claimed. | Replace Linux address reservation, page aliasing, file descriptors, signals, futexes, process management and scheduling. Kernel patches and eBPF probes cannot be used on Windows. |
| Loader, HLE, Win32, game, rico | No guest execution. | Establish CPU address compatibility and ABI isolation before porting guest services, exceptions, input, audio, storage and network behavior. |
| GPU and Vulkan | Real adapter enumeration and sparse buffer prerequisite probe. | Guest command handling, sparse page binding, coherency, alias safety, VRAM residency, Win32 surface, presentation, latency and pacing remain unverified. |
| Vendor paths | No dependency on unofficial NVML replacements or patched drivers in Inspector. | Test NVIDIA and AMD devices independently. Vendor frame generation, upscaling, low latency and ray tracing require authorized SDKs and device capability checks. |
| UI and tools | Win32 dialog, report export, profile copies, frame analysis and PE inspection. | Full launcher, live dashboard, graphics presets, controller navigation, troubleshooting automation, accessible UI testing and update verification. |
| Mods, SDK, experiments, probe and profile | No external code or packages loaded. | Linux native mod ABI, optional services, experiment runner and instrumentation require independent ports. Verify licenses and authorization per mod. |
| Distribution | NSIS per-user installer and portable utility built. | Windows execution, DPI and keyboard testing, upgrade/uninstall, signing and production qualification. |

## Reproducible blockers

From the pristine reference, cargo check --locked --target x86_64-pc-windows-gnu -p pengvin and the isolated -p pengvin-linux check both stopped at pengvin-linux with 462 diagnostics and six warnings. These include std::os::unix, SIGBUS, ucontext_t, ioctl and pre_exec. They overlap and do not represent 462 distinct defects. See results/host-check.txt.

The host holds [4 MiB, 128 GiB) in crates/pengvin-linux/src/mem/table.rs using /proc/self/maps. Windows shared mappings can intersect this range, including shared user data around 0x7FFE0000. A single fixed reservation cannot be assumed safe. Inventory occupied regions first, then establish which addresses the guest actually needs. Validate split, commit, decommit and alias semantics on a native target before admitting any guest code. The Inspector map describes only its own process.

crates/pengvin-vk/src/vk/host.rs and arena.rs allow a sparse-buffer path alongside patched RADV. The probe requests Vulkan 1.3, checks binding, residency, aliasing, queue support, 128 GiB address space and maximum buffer size. Where available it creates an unbacked sparse storage buffer and checks compatible device-local types. This virtual range is independent of physical VRAM. Full usage flags, device address behavior, simultaneous mappings, synchronization and rendering are untested. No inference about RTX 4060 Ti support follows from a successful probe.

## Validation

Debian 13 x86-64, Rust 1.100.1, MinGW-w64 GCC 14, NSIS 3.11. See results for logs. The test host has no physical GPU or Windows session.

- 717 default Linux library tests passed across core (24), formats (26), Inspector (3), PE (1) and shader (663). Four ignored by default. Both AVX2 tests and the randomized 1,000-seed shader test passed separately. **720 distinct passes, one unrun** because the cached title shader corpus was unavailable.
- SPIRV-Tools 2025.1 rejected 13 tests involving CullPrimitiveEXT. SPIRV-Tools 2026.4 validated the unchanged code. Keep the newer validator on PATH.
- Mesa llvmpipe Vulkan 1.4.305 reported insufficient address span and max buffer size. The successful sparse allocation branch was not exercised.
- The upstream PE reader identified the generated AMD64 GUI binary with 10 sections and 213 imports. MinGW objdump confirmed dialog and manifest resources. Neither the application nor NSIS was executed on Windows.
- Two Linux release-mode runs of cargo run --release --locked --example pe_bench -- dist/pengvin-inspector.exe measured the upstream parser on the 2,766,336 byte file, 100 warmups then 1,000 in-memory samples each. Median 6.75 and 6.85 microseconds, p99 37.346 and 49.945 microseconds on this shared host. Disk I/O and destruction excluded. No game FPS, GPU, streaming, RAM or input-latency benchmark was possible.

## Maintenance and native acceptance

From the repository root run bash setup-cloud.sh then source cloud-env.sh on the Debian cloud machine. The script uses signed-index-derived SHA-256 pins for local tool extraction. Refresh retired package URLs and hashes from signed Debian metadata together. Re-run python audit.py /path/to/extracted/upstream > next.csv for each update. Compare manifests and source hashes, review upstream license changes, then update the four crates and Rust lockfile together. Review arena limits and profile keys against upstream before rebuilding.

On Windows 11 use a standard account. Test install and removal, then launch the portable copy. Verify the hardware report against the actual adapter and driver. Test the Inspector against itself, import config.example.toml and export to a different path at 2560x1440. Confirm keyboard navigation and display scaling across monitors. Analyze 100 rows of 10000000 ns and expect 100 fps and a 100 fps 1% low. Repeat on NVIDIA and AMD with Vulkan validation enabled. Game acceptance additionally requires authorized assets, working host and graphics backends and measured cold and warm runs at 1440p with 240 Hz presentation. No game assets are included.
