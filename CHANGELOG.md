# Changelog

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
