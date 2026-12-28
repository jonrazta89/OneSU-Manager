#!/usr/bin/env bash
# Build kernelsu.ko (LKM) + ksud + manager APK from ONE commit, so kernel and
# manager report the same version, and the LKM trusts the key that signs the APK.
#
# Run from the repo root (the diablow-uapi7-latest branch):
#   bash build-ksu-all.sh
# Optional env: KMI (default android16-6.12), DDK_RELEASE, KEYSTORE, KEY_ALIAS,
#               REBUILD_LKM=1, KSU_VERSION_CODE, KSU_VERSION_NAME
set -euo pipefail

REPO="$(pwd)"
[ -f "$REPO/repack_apk.py" ] && [ -d "$REPO/kernel/compat" ] || {
  echo "Run this from the repo root on the diablow-uapi7-latest branch (kernel/compat must exist)"; exit 1; }
[ -z "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] || \
  { echo "Commit or stash your changes first (they change the version number)"; exit 1; }

KMI="${KMI:-android16-6.12}"
DDK_RELEASE="${DDK_RELEASE:-20261202}"
DDK_IMAGE="ghcr.io/ylarod/ddk-min:${KMI}-${DDK_RELEASE}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
NDK_VER="$(sed -n 's/^ndk = "\(.*\)"/\1/p' manager/gradle/libs.versions.toml)"
BT_VER="37.0.0"
KEYSTORE="${KEYSTORE:-$HOME/.ksu/ksu-manager.jks}"
KEY_ALIAS="${KEY_ALIAS:-ksu}"
GITCOUNT="$(git rev-list --count HEAD 2>/dev/null || echo 2787)"; VERSION=$((30000 + GITCOUNT))
UAPI="$(grep -oE 'KERNEL_SU_UAPI_VERSION[^0-9]*[0-9]+' uapi/supercall.h 2>/dev/null | grep -oE '[0-9]+$' | head -1)"; UAPI="${UAPI:-7}"
echo "Building KernelSU $VERSION-$UAPI for KMI $KMI (DDK image $DDK_IMAGE)"

echo "== 1/7 System packages (JDK 21 pinned)"
sudo apt-get update -qq
sudo apt-get install -y -qq openjdk-21-jdk-headless unzip curl python3 git build-essential libclang-dev clang lld docker.io
# Pin JDK 21: newer default JDKs turn the cmaker plugin's native-access warning
# into a fatal error at the manager's CMake-configure step.
JAVA_HOME="$(ls -d /usr/lib/jvm/java-21-openjdk* 2>/dev/null | head -1)"
[ -n "$JAVA_HOME" ] || JAVA_HOME="$(dirname "$(dirname "$(readlink -f "$(which javac)")")")"
export JAVA_HOME; export PATH="$JAVA_HOME/bin:$PATH"
echo "Using JDK: $JAVA_HOME"

echo "== 2/7 Signing key + its signature size/hash (baked into the module)"
if [ ! -f "$KEYSTORE" ]; then
  mkdir -p "$(dirname "$KEYSTORE")"
  read -rsp "Choose a password for the new keystore: " KS_PASS; echo
  keytool -genkeypair -alias "$KEY_ALIAS" -keyalg RSA -keysize 2048 -validity 36500 \
    -storepass "$KS_PASS" -keypass "$KS_PASS" -dname "CN=KernelSU Manager" \
    -storetype JKS -keystore "$KEYSTORE"
  echo "Created $KEYSTORE -- back it up."
else
  read -rsp "Keystore password for $KEYSTORE: " KS_PASS; echo
fi
tmpc="$(mktemp)"
keytool -exportcert -alias "$KEY_ALIAS" -keystore "$KEYSTORE" -storepass "$KS_PASS" -file "$tmpc" >/dev/null
EXP_SIZE="$(printf '0x%04x' "$(stat -c%s "$tmpc")")"; EXP_HASH="$(sha256sum "$tmpc" | cut -d' ' -f1)"; rm -f "$tmpc"
echo "Manager cert: size=$EXP_SIZE hash=$EXP_HASH (baked into the LKM)"

echo "== 3/7 Build kernelsu.ko in the DDK container"
KO_OUT="userspace/ksud/bin/aarch64/${KMI}_kernelsu.ko"
if [ -f "$KO_OUT" ] && [ "${REBUILD_LKM:-0}" != 1 ]; then
  echo "Found existing $KO_OUT -- skipping kernel rebuild (set REBUILD_LKM=1 to force)."
  grep -aq "$EXP_HASH" "$KO_OUT" && echo "LKM OK: existing module carries your hash" \
    || { echo "WARNING: existing module lacks this key's hash; set REBUILD_LKM=1."; read -rp "Continue? [y/N] " a; [ "$a" = y ] || exit 1; }
else
  sudo docker pull "$DDK_IMAGE"
  BUILD_LOG="$(mktemp)"
  sudo docker run --rm --privileged -v "$REPO":/src -w /src/kernel "$DDK_IMAGE" bash -euc "
    git config --global --add safe.directory '*'
    make clean >/dev/null 2>&1 || true
    CONFIG_KSU=m CC=clang make KSU_EXPECTED_SIZE=$EXP_SIZE KSU_EXPECTED_HASH=$EXP_HASH
    llvm-strip -d kernelsu.ko
    chown $(id -u):$(id -g) kernelsu.ko
  " 2>&1 | tee "$BUILD_LOG"
  mkdir -p userspace/ksud/bin/aarch64
  cp kernel/kernelsu.ko "$KO_OUT"
  sudo docker run --rm -v "$REPO":/src -w /src/kernel "$DDK_IMAGE" bash -c "make clean >/dev/null 2>&1; true" || true
  sudo chown -R "$(id -u):$(id -g)" "$REPO/kernel"
  BUILT_HASH="$(sed -n 's/.*Manager signature hash: *\([0-9a-fA-F]*\).*/\1/p' "$BUILD_LOG" | tail -1)"
  [ "$BUILT_HASH" = "$EXP_HASH" ] && echo "LKM OK: compiled with your hash" \
    || echo "NOTE: couldn't confirm hash from log (expected $EXP_HASH); trusting build."
  rm -f "$BUILD_LOG"
fi

echo "== 4/7 Android SDK + NDK $NDK_VER + CMake (manager has native code)"
if [ ! -x "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" ]; then
  mkdir -p "$ANDROID_HOME/cmdline-tools"; tmp="$(mktemp -d)"
  curl -fL -o "$tmp/clt.zip" https://dl.google.com/android/repository/commandlinetools-linux-13114758_latest.zip
  unzip -q "$tmp/clt.zip" -d "$tmp"; mv "$tmp/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"; rm -rf "$tmp"
fi
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/build-tools/$BT_VER:$PATH"
yes | sdkmanager --licenses >/dev/null || true
sdkmanager "platform-tools" "build-tools;$BT_VER" "ndk;$NDK_VER" "cmake;3.22.1" >/dev/null
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$NDK_VER"

echo "== 5/7 Build ksud (embeds the LKM)"
command -v rustup >/dev/null || curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
export PATH="$HOME/.cargo/bin:$PATH"
rustup toolchain list | grep -q stable || rustup toolchain install stable --profile minimal
rustup default stable; rustup update stable; rustup target add aarch64-linux-android
source .github/scripts/setup-rust-build.sh aarch64-linux-android 26
cargo build --target "$TRIPLE" --release --manifest-path ./userspace/ksud/Cargo.toml

echo "== 6/7 Build manager APK"
cd manager
cp gradle.properties /tmp/ksu-gradle.properties.orig
trap 'cp /tmp/ksu-gradle.properties.orig "$REPO/manager/gradle.properties"' EXIT
printf 'KEYSTORE_FILE=%s\nKEYSTORE_PASSWORD=%s\nKEY_ALIAS=%s\nKEY_PASSWORD=%s\n' \
  "$KEYSTORE" "$KS_PASS" "$KEY_ALIAS" "$KS_PASS" >> gradle.properties
echo "org.gradle.java.home=$JAVA_HOME" >> gradle.properties
echo "sdk.dir=$ANDROID_HOME" > local.properties
rm -rf app/build/outputs/apk/release
./gradlew clean assembleRelease \
  ${KSU_VERSION_CODE:+-PksuVersionCode=$KSU_VERSION_CODE} \
  ${KSU_VERSION_NAME:+-PksuVersionName="$KSU_VERSION_NAME"}
cd "$REPO"

echo "== 7/7 Pack ksud into the APK and sign"
rm -rf dist
python3 repack_apk.py repack -b release -t release -a arm64-v8a \
  -K "$KEYSTORE" -A "$KEY_ALIAS" -P "$KS_PASS" -S "$KS_PASS" --strip

echo
echo "Done: KernelSU $VERSION-$UAPI (manager + embedded ${KMI} LKM)"
echo
echo "APK (manager):"
ls -1 "$REPO"/dist/*.apk
echo
echo "LKM (.ko) kernel module:"
ls -1 "$REPO/$KO_OUT" 2>/dev/null || echo "  (not found at $REPO/$KO_OUT)"
echo
echo "ksud binary:"
ls -1 "$REPO"/target/aarch64-linux-android/release/ksud 2>/dev/null || echo "  (not found)"
echo
echo "Your cert -> KSU_EXPECTED_SIZE=$EXP_SIZE  KSU_EXPECTED_HASH=$EXP_HASH"
