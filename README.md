> 🌐 **English** | [繁體中文](README.zh-TW.md)

# Rust RAM Disk (`rust_ram_disk`)

A high-performance Windows virtual RAM disk written in **Rust**, featuring **Windows System Service** integration, dynamic sparse memory paging, real-time **LZ4** transparent compression, disk image snapshot persistence, Windows Mount Manager registration (`DRIVE_FIXED`), and a lightweight native Win32 system tray UI — running **100% locally with zero telemetry**.

---

## Key Features

- **Windows System Service Architecture (`RustRamDiskService`)**:
  - Mounts automatically at system boot as a true local drive (`DRIVE_FIXED`) via Windows Mount Manager (`\Device\MountPointManager`).
  - **Decoupled Monitor UI & Service**: `rust_ram_disk.exe` launches the system tray monitor; closing the tray icon leaves the RAM disk service running uninterrupted in the background.
  - Native Windows Service Control Manager (SCM) lifecycle management (install, start, stop, restart, uninstall, status).
- **High-Throughput Storage Engine**:
  - Exceeds **1,000,000+ 4K random write IOPS** and **3–6 GB/s** sequential throughput in memory.
  - **Dynamic Sparse Paging**: Unwritten blocks consume zero physical RAM; pages are allocated on demand.
  - **Transparent LZ4 Compression**: Optional block-level real-time compression drastically reduces physical RAM consumption (up to 5x–45x savings on compressible workloads).
- **Snapshot & Image Persistence**:
  - Save the in-memory disk state to an `.img` file on SSD/HDD on demand or during service shutdown/reconfiguration, and restore seamlessly on startup.
- **Automatic Directory Initialization**:
  - Automatically creates nested subdirectories after mount and snapshot restore (e.g., `Temp;Cache;Logs;Build`), with built-in path-traversal guardrails.
- **Native Win32 System Tray & Settings Dialog**:
  - Zero external GUI framework overhead; instant launch with live drive status indicator.
  - Live reconfiguration (**Apply & Remount**) for drive letter (`R:`, `S:`, `T:`, etc.), capacity (`512M`–`64G`), compression mode (`LZ4` / `None`), snapshot path, auto-create directories, and auto-start on boot.
  - Single-instance enforcement and automatic tray icon recovery on Windows `TaskbarCreated` broadcasts.
- **Localization (i18n)**:
  - Automatically detects the Windows UI language (`GetUserDefaultUILanguage`), defaulting to **English (`en`)** on non-Chinese systems and **Traditional Chinese (`zh-TW`)** on Chinese systems, with live language switching in Settings.
- **Portable App & Preview Compatibility**:
  - Registers via Windows Mount Manager (`MountUseMountmgrFromFSD`) with proper root SDDL permissions so portable `.exe` applications run directly from the RAM disk without `ERROR_UNRECOGNIZED_VOLUME` issues.

---

## In-Memory Benchmark

Measured on a 512 MB virtual RAM disk (x64):

| Metric | Uncompressed (`none`) | LZ4 Transparent Compression (`lz4`) |
| :--- | :--- | :--- |
| **Sequential Write** | 2,223 MB/s | **3,388 MB/s** |
| **Sequential Read** | 6,020 MB/s | **6,530 MB/s** |
| **4K Random Write** | 641,341 IOPS | **1,031,183 IOPS** |
| **Physical RAM for 256 MB Data** | 262,144 KB (100%) | **5,776 KB (2.2%)** |

---

## Installation & Windows MSI Packaging

Official releases provide a standalone Windows x64 installer (`RustRAMDisk-v<version>-x64.msi`) built with WiX Toolset:
- Standard English (`en-US`) installation wizard with custom destination directory selection (default: `C:\Program Files\RustRAMDisk`).
- Bundles `winfsp-installer.msi` for offline WinFsp driver installation/repair and configures `HKLM\SOFTWARE\WinFsp\MountUseMountmgrFromFSD`.
- Includes `SHA256SUMS.txt` for verifying installer integrity.

---

## CLI & Windows Service Usage

### Launch System Tray Monitor (Default)
```powershell
# Opens the system tray UI; closing the monitor keeps the background RAM disk service running
cargo run --release
```

### Windows System Service Management
```powershell
# Install and start the service (2 GB RAM disk on R:, LZ4 compression, auto-start, auto-created dirs)
cargo run --release -- service install -m R: -s 2G -c lz4 --auto-create-dirs "Temp;Cache;Logs" --auto-start --start-now

# Check service status
cargo run --release -- service status

# Start / Stop / Restart service
cargo run --release -- service start
cargo run --release -- service stop
cargo run --release -- service restart

# Trigger an immediate snapshot save
cargo run --release -- service snapshot

# Uninstall service
cargo run --release -- service uninstall
```

### Run In-Memory Benchmarks
```powershell
cargo run --release -- benchmark -s 512M -c none
cargo run --release -- benchmark -s 512M -c lz4
```

### Standalone Mount Mode (Non-Service)
```powershell
# Mount a 2 GB LZ4 RAM disk on R: with tray icon
cargo run --release -- mount -s 2G -m R: -c lz4 --auto-create-dirs "Temp;Cache;Logs" --tray

# Mount with persistent snapshot image
cargo run --release -- mount -s 4G -m R: -i D:\backup\ramdisk.img --tray
```

---

## Development & Release Scripts (PowerShell 7+)

```powershell
# 1. Check or bootstrap toolchain (Rust, MSVC, WinFsp, WiX Toolset 3.11)
./scripts/setup-dev-env.ps1 -CheckOnly
./scripts/setup-dev-env.ps1

# 2. Build and deploy locally (default: $HOME\RAMDisk)
./scripts/build-local.ps1
./scripts/build-local.ps1 -Destination "D:\Tools\RAMDisk" -RunBenchmark

# 3. Run unit tests, build release binary, and package standalone MSI + SHA256SUMS.txt
./scripts/build-release.ps1
./scripts/build-release.ps1 -SkipTests
```

---

## CI/CD & GitHub Releases

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml): Runs three parallel quality-gate jobs with `concurrency` cancellation and explicit job timeouts on every PR and push to `main`:
  - `rust-windows`: `cargo clippy --all-targets -- -D warnings`, `cargo test`, and release helper script unit tests (`scripts/extract-changelog.test.ps1`).
  - `package-msi`: Builds the release binary and WiX MSI installer (`scripts/build-release.ps1 -SkipTests`), verifies `SHA256SUMS.txt`, validates MSI `ProductCode`/`ProductVersion`, and runs a silent install/uninstall smoke test (`scripts/test-msi-smoke.ps1`).
  - `security-audit`: Audits Rust dependencies against the RustSec advisory database (`rustsec/audit-check`).
- [`.github/workflows/release.yml`](.github/workflows/release.yml): Atomic Draft-first multi-stage release pipeline triggered by semantic version tags (`v*.*.*`) or `workflow_dispatch`:
  1. `prepare-release`: Validates that the tag matches `Cargo.toml`, extracts release notes from `CHANGELOG.md` (`scripts/extract-changelog.ps1`), and creates/updates a Draft GitHub Release.
  2. `build-windows`: Runs Clippy, tests, optional Authenticode code signing, MSI packaging, silent install/uninstall smoke tests, and uploads the MSI to the Draft Release.
  3. `finalize-release`: Verifies uploaded asset completeness, generates deterministic `SHA256SUMS.txt`, and atomically publishes the release.

---

## Code Signing Policy & Privacy

### Code Signing Policy
- **Build Transparency:** Official Windows release binaries and `.msi` installers are built reproducibly on GitHub-hosted Actions runners directly from tagged commits in this public repository.
- **Privacy & Network Guarantee:** This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.
- **Team Roles:**
  - Maintainer / Author / Approver: William Wang (`@twasa`)
- **Signing Infrastructure:** For SignPath-signed releases, free code signing is provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/). See [`CODE_SIGNING.md`](CODE_SIGNING.md) for signing architecture and local development details.

### Privacy Policy
Rust RAM Disk runs strictly locally and does not collect or transmit any personal data or telemetry. See [`PRIVACY.md`](PRIVACY.md) for the full Privacy Policy.

### License
This project is licensed under the **MIT License** — see [`LICENSE`](LICENSE) for details.
