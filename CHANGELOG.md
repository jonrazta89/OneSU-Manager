# Changelog

## v2.1 — 32793-7 — 2026-12-29

### Version
- Internal version stays **32792-7** (Manager `versionCode=32792` / `versionName=32792-7`, ksud `32792-7 (uapi: 7)`, kernel `KSU_VERSION=32792`, UAPI 7). This release is tagged **v2.1** and contains the soft reboot and 4.19 changes below.
- LKM builds expect the OneSU release cert (`onesu-release.jks`, SHA-256 `bc0cca2c…`, size `0x358`) and package `one.su.kernelsu`; Manager APK is signed with the same key (v2 scheme).

### Soft reboot fixes (`ksud soft-reboot`)
- Fixed phones where soft reboot froze and fell back to a full reboot:
  - Reset all boot-loop / RescueParty / CrashRecovery state before touching `sys.boot_completed`, including Samsung's persistent `persist.sys.rescue_level`, legacy `sys.rescue_*`, HyperOS `sys.rescuepartyplus.temp_mitigation_count` and `/metadata/watchdog/mitigation_count.txt`.
  - Crash-recovery properties are set via direct mmap with a property_service fallback and verified.
  - `post-fs-data` errors or panics are caught and no longer skip `start`; Android services are always started after being stopped.
  - `/system/bin/stop` and `/system/bin/start` are invoked by absolute path with an explicit `PATH`, falling back to init's `ctl.stop` / `ctl.start` properties.
  - If `waitsys` is unavailable or times out, wait on `init.svc.*` until services stop before `post-fs-data`.
  - 60 s watchdog starts services if `post-fs-data` hangs; `start` is retried if zygote is not running afterwards.
  - `wait_for_boot_completed` has a 180 s timeout instead of waiting forever.
  - Soft reboot progress is logged to `/data/adb/ksu/log/soft-reboot.log`.

### Linux 4.19 support (`android10-4.19` KMI)
- Added `android10-4.19_kernelsu.ko`, built from AOSP `deprecated/android-4.19-gki-dev` (4.19.65) and embedded in the Manager APK alongside the GKI 5.10+ modules.
  - Compile compat: `kernel/compat/linux419.h`, `kernel/compat/linux/{minmax,pgtable}.h`, `kernel/compat/uapi/linux/mount.h`.
  - 4.19 SELinux compat (`kernel/selinux/compat419.c`, `kernel/feature/selinux_hide_compat419.c`): runtime sepolicy patching and SELinux hide are disabled on 4.19; expects SELinux permissive (jailbreak).
  - 4.19 direct syscall-table hooks and version guards for seccomp cache, kernel umount, file wrapper, su mount ns, package observer and app profile.
  - `kernel/Kbuild` auto-detects 4.19 (`KSU_419=1`); `get_current_kmi()` maps Linux 4.19 to `android10-4.19` for late-load.
  - New `.github/workflows/lkm-4x.yml` and `.github/workflows/build-lkm-4x.yml`, wired into `build-lkm.yml` so the 4.19 module is built and packaged with every LKM build.
  - Caveat: best-effort generic 4.19 GKI build; requires a kernel that accepts unsigned modules and exposes kallsyms, and SELinux permissive for the jailbreak.
  - Adaptation approach based on the Linux 4.19 KernelSU LKM port in `Github-Oriented-Programmer/GhostLock-CVE-2026-43499-ZTE_A2322_4.19`.

## 2026-12-29 (fixes from SM-S948B bug report)

### Manager
- Fixed a startup/foreground crash (`java.lang.IllegalArgumentException: Only VectorDrawables and rasterized asset types are supported ex. PNG, JPG, WEBP`) when opening the About screen or the module shortcut icon sheet. Both called `painterResource(R.drawable.ic_launcher_foreground)`, which after the icon update was an `<inset>` XML wrapper around a PNG. They now load the raster `R.drawable.ic_launcher_fg`, and the unused inset XML drawables were removed.

### ksud / soft reboot
- Bounded the `sync()` call added to soft reboot to 5 seconds (runs on a background thread) so a stuck filesystem/FUSE mount cannot wedge the soft reboot before `stop`; the log records `sync` and either `sync done` or a timeout warning.
- The soft-reboot log (`/data/adb/ksu/log/soft-reboot.log`) now records every step, including `reset crash recovery state`, `reset boot complete prop to 0`, `emulated-soft-reboot stage`, `stop`, `post-fs-data`, `start`, `services` and `boot-completed`.

## 2026-12-29

### ksud / soft reboot
- Hardened emulated soft reboot (`ksud soft-reboot`) for devices where it froze and fell back to a full reboot:
  - Reset boot-loop / RescueParty state before touching `sys.boot_completed`, including Samsung's persistent `persist.sys.rescue_level` and `/metadata/watchdog/mitigation_count.txt`.
  - Set crash-recovery properties directly with a property_service fallback and verify each value.
  - Always start Android services after stopping them: `post-fs-data` errors or panics are caught and no longer skip `start`.
  - Run `/system/bin/stop` and `/system/bin/start` by absolute path with an explicit `PATH`, falling back to init's `ctl.stop` / `ctl.start` properties.
  - If `waitsys` is unavailable or times out, wait for `init.svc.*` to report stopped before running `post-fs-data`.
  - Watchdog starts services if `post-fs-data` takes longer than 60 s, and retries `start` if zygote is not running afterwards.
  - `wait_for_boot_completed` now has a 180 s timeout instead of waiting forever.
  - Soft reboot progress is logged to `/data/adb/ksu/log/soft-reboot.log` for diagnostics.

### Kernel / LKM: android10-4.19 support
- Added a Linux 4.19 kernel module build (`android10-4.19_kernelsu.ko`) embedded in the Manager APK alongside the GKI 5.10+ modules.
  - Built against AOSP `deprecated/android-4.19-gki-dev` (4.19.65 GKI devconfig), version `32792`, UAPI 7, OneSU release cert `bc0cca2c…` (size `0x358`), package `one.su.kernelsu`.
  - Compile compatibility layer: `kernel/compat/linux419.h`, `kernel/compat/linux/minmax.h`, `kernel/compat/linux/pgtable.h`, `kernel/compat/uapi/linux/mount.h` (nofault helpers, `TWA_RESUME`, `MODULE_IMPORT_NS`, `fallthrough`, `strscpy_pad`, pmd/pud leaf helpers).
  - 4.19 SELinux compat: `kernel/selinux/compat419.c` and `kernel/feature/selinux_hide_compat419.c` — runtime sepolicy patching and SELinux hide are disabled on 4.19 (struct layouts changed after 4.19); the module keeps the current SELinux domain and expects SELinux permissive (jailbreak), as with other 4.19 KernelSU ports.
  - 4.19 syscall table direct hooks (`hook/arm64/syscall_hook.c`, `hook/syscall_hook_manager.c`), plus version guards for seccomp cache, kernel umount, file wrapper, su mount ns, package observer and app profile.
  - `kernel/Kbuild` auto-detects `VERSION.PATCHLEVEL == 4.19` and enables `KSU_419=1`.
  - `ksud` `get_current_kmi()` maps Linux 4.19 (no `androidN` suffix in uname/vermagic) to `android10-4.19` for late-load.
  - New reusable workflow `.github/workflows/lkm-4x.yml` (plus dispatchable `.github/workflows/build-lkm-4x.yml`) and added to `.github/workflows/build-lkm.yml` so `android10-4.19_kernelsu.ko` is built and packaged like the other KMIs.
  - Note: best-effort generic 4.19 GKI build; Samsung 4.19 devices still need the matching device kernel/cert expectations and permissive SELinux. Based on the 4.19 porting approach documented by the GhostLock ZTE A2322 4.19 KernelSU LKM project.

## v2.0 — 2026-12-28

- Updated 1SU app based on latest KSU sources and diabl0w's repo.
- Upstream `KernelSU_v3.3.2-25-gae784c87.apk` (diabl0w latest build, package `me.weishu.kernelsu`) is attached to the v2.0 release for reference/testing.
- Updated to UAPI 7, as many modules are now being updated from UAPI 6. If you don't know what that means, take a look at this version, v3.3.2-25-gae784c87 (40000-7), notice the -7, that is your UAPI version. If yours is -6, expect to see modules stop working soon and will request that your manager is updated to UAPI 7.

- Version pinned to `32792-7` across kernel, ksud and Manager (kernel always reports 32792, UAPI 7) so LKM and Manager versions always match.
- Synced from diabl0w `diablow-uapi7-latest`: UAPI 7 with UID policy snapshots in-kernel, updated kernel hooks/sepolicy and ksud.
- LKM expects the OneSU release cert (`bc0cca2c…`, size `0x358`) and package `one.su.kernelsu`; Manager APK signed with the same release key (`onesu-release.jks`, v2 scheme).
- Manager Home shows `1SU-Manager 32792-7`; kernel reports `32792-7`.
- Extended CrashRecovery reset on emulated soft reboot kept, so soft restart is not forced into a full reboot.
- Previous `32792-7-r2` release/tag removed (superseded by v2.0); identical code base to 32792-7 apart from the version bump.

### Upgrade notes
- Install the APK over any previous `bc0c…`-signed 1SU build (same signing key, higher versionCode).
- Load the matching `android16-6.12_kernelsu.ko` from this release (or the one embedded in the APK).

## 32792-7-r2 — 2026-12-28

- Documentation cleanup: removed the contributors line from README credits and the credit line from the 32792-7 release section.
- No code changes since 32792-7; APK and `android16-6.12_kernelsu.ko` are identical to the 32792-7 release (Manager `32792` / `32792-7`, signed with `onesu-release.jks` cert `bc0cca2c…`).

## 32792-7 — 2026-12-28

### Highlights
- New release synced from diabl0w `diablow-uapi7-latest`: UAPI 7 with UID policy snapshots implemented in-kernel (`kernel/policy/uid_policy.c`), updated kernel hooks, sepolicy handling and ksud.
- Release version pinned to `32792-7` across kernel, ksud and Manager (kernel always reports 32792, even when git detection fails in the DDK build container — no more `16-7` fallback).
- LKM rebuilt expecting the OneSU release signing cert (`bc0cca2c…`, size `0x358`) and manager package `one.su.kernelsu`; Manager APK is signed with the same release key (`onesu-release.jks`, v2 scheme).
- Manager Home now shows `1SU-Manager 32792-7` (no duplicated version text).

### Kernel / ksud
- Extended CrashRecovery reset on emulated soft reboot kept (`crashrecovery.*`, legacy `sys.rescue_*`, `/metadata/watchdog/mitigation_count.txt`) so soft restart is not forced into a full reboot by RescueParty/OEM boot monitors.
- Bundled `android16-6.12_kernelsu.ko` rebuilt from this tree and embedded in the Manager APK's ksud.

### Upgrade notes
- Install the APK over any previous `bc0c…`-signed 1SU build (same signing key).
- Load the matching `android16-6.12_kernelsu.ko` from this release (or the one embedded in the APK) if your kernel still expects a different manager cert.

## 2026-12-28

### Sync / Kernel / ksud
- Synced kernel, userspace, UAPI headers and workflows from diabl0w `diablow-uapi7-latest` (UAPI 7 with UID policy snapshots implemented in kernel).
- Pinned release version to `32792-7` across kernel (`KSU_VERSION`), ksud and Manager; kernel now always reports 32792 even when git detection fails in the DDK container.
- Set LKM manager cert expectations to the OneSU release key (`bc0cca2c…`, size `0x358`) and manager package to `one.su.kernelsu`.
- Kept the extended CrashRecovery reset on emulated soft reboot.

## 2026-12-26

### ksud
- Reset AOSP CrashRecovery / OEM rescue-party state during emulated soft reboot (`crashrecovery.*` and legacy `sys.rescue_*` properties plus `/metadata/watchdog/mitigation_count.txt`) so a soft restart is not counted as a failed boot and forced into a full reboot.

## 2026-12-22 (theme-fix)

### Manager / UI
- Removed Miuix screen/settings/webui implementations (kept nav dependencies/components where needed).
- Added/kept color-dot theme presets (OneUI-style presets) including **Neon**.
- Fixed dark/AMOLED theme behavior (AMOLED uses pure-black surfaces).
- Restored floating bottom navigation bar and themed it to match the selected app theme.
- Navigation bar is visible even without root.
- Hid the old "Theme / Choose the app theme mode" settings entry.

### Kernel / Build
- Set default LKM manager package name to `one.su.kernelsu` (PR: `one.su.kernelsu.pr`) in `kernel/Kbuild`.
- Updated PR workflow package name in `.github/workflows/ksud.yml`.

### Notes
- Builds in this environment were produced as signed release APKs (version kept as `32778-6` during local builds).
