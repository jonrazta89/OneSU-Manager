# Changelog

## 2026-12-26

### ksud
- Reset `crashrecovery.rescue_boot_count` during emulated soft reboot so OEM rescue/crash-recovery monitoring (RescueParty) does not turn a soft restart into a full reboot.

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
