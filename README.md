# OneSU

OneSU is a KernelSU-based Android root solution fork with a customized Manager app (OneUI-inspired theme) and workflow/build tweaks.

> This repo is based on [diabl0w/KernelSU](https://github.com/diabl0w/KernelSU) (Samsung patches/base), which is based on upstream [KernelSU](https://github.com/tiann/KernelSU).

## What's in this fork

- **OneSU Manager branding/package**
  - App package: `one.su.kernelsu`
  - Manager name: OneSU
- **Material UI (Miuix screens removed, nav deps kept)**
  - Floating bottom navigation bar
  - Navigation bar visible even without root
- **Theme system (color dots)**
  - Preset theme colors (OneUI/DFRoot/Ocean/Sunset/Forest/Violet/Rose/Midnight/Gold/Crimson/Neon)
  - Dark / AMOLED / Mono toggles
  - AMOLED uses pure-black surfaces
- **Kernel/LKM package alignment**
  - Kernel default `KSU_PACKAGE_NAME` set to `one.su.kernelsu` (PR: `one.su.kernelsu.pr`)

## Repository layout

- `kernel/` - KernelSU kernel module (C)
- `userspace/ksud/` - userspace daemon (Rust)
- `manager/` - Android Manager app (Kotlin/Jetpack Compose)
- `userspace/meta-overlayfs/` - meta-overlayfs support
- `website/`, `js/` - docs/web assets

## Build (Manager APK)

### Prerequisites
- JDK 21
- Android SDK + Build-Tools
- Android NDK
- Rust toolchain + `cargo-ndk`
- `aarch64-linux-android` Rust target

### 1) Build `ksud` (arm64)
```bash
cd userspace/ksud
cargo ndk -t arm64-v8a -P 31 build --release
```

### 2) Copy `ksud` into Manager jniLibs
```bash
mkdir -p manager/app/src/main/jniLibs/arm64-v8a
cp target/aarch64-linux-android/release/ksud manager/app/src/main/jniLibs/arm64-v8a/libksud.so
```

### 3) Build Manager APK
```bash
cd manager
./gradlew clean assembleRelease
```

APK output:
`manager/app/build/outputs/apk/release/*.apk`

## LKM

LKM builds are KMI-specific (see `.github/workflows/build-lkm.yml` / `ddk-lkm.yml`).  
The default manager package name for LKMs is `one.su.kernelsu`.

## Credits

- Upstream: [tiann/KernelSU](https://github.com/tiann/KernelSU)
- Samsung patches/base work used for this repo: [diabl0w/KernelSU](https://github.com/diabl0w/KernelSU)
- Huge thanks to [@wreckless](https://github.com/wreckless) for updating the kernel (helped make OneSU-Manager possible)
- KernelSU contributors and community
