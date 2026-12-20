#!/usr/bin/env bash
# Build the KernelSU manager APK (with ksud packed in) from the current checkout.
# Run from the root of the KernelSU repo, on the update-upstream branch:
#   bash build-ksu-manager.sh
set -euo pipefail

REPO="$(pwd)"
[ -f "$REPO/repack_apk.py" ] && [ -d "$REPO/manager" ] || { echo "Run this from the KernelSU repo root"; exit 1; }

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
NDK_VER="$(sed -n 's/^ndk = "\(.*\)"/\1/p' manager/gradle/libs.versions.toml)"
BT_VER="37.0.0"
KEYSTORE="${KEYSTORE:-$HOME/.ksu/ksu-manager.jks}"
KEY_ALIAS="${KEY_ALIAS:-ksu}"

echo "== 1/6 System packages (JDK 21, clang for bindgen, etc.)"
sudo apt-get update -qq
sudo apt-get install -y -qq openjdk-21-jdk-headless unzip curl python3 git build-essential libclang-dev clang
export JAVA_HOME="$(dirname "$(dirname "$(readlink -f "$(which javac)")")")"

echo "== 2/6 Android SDK + NDK $NDK_VER"
if [ ! -x "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" ]; then
  mkdir -p "$ANDROID_HOME/cmdline-tools"
  tmp="$(mktemp -d)"
  curl -fL -o "$tmp/clt.zip" https://dl.google.com/android/repository/commandlinetools-linux-13114758_latest.zip
  unzip -q "$tmp/clt.zip" -d "$tmp"
  mv "$tmp/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
  rm -rf "$tmp"
fi
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/build-tools/$BT_VER:$PATH"
yes | sdkmanager --licenses >/dev/null || true
sdkmanager "platform-tools" "build-tools;$BT_VER" "ndk;$NDK_VER"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$NDK_VER"
# Gradle downloads the exact compileSdk platform and CMake itself (licenses accepted above).

echo "== 3/6 Rust + build ksud (aarch64)"
if ! command -v rustup >/dev/null; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
export PATH="$HOME/.cargo/bin:$PATH"
rustup toolchain list | grep -q stable || rustup toolchain install stable --profile minimal
rustup default stable
rustup update stable
rustup target add aarch64-linux-android
source .github/scripts/setup-rust-build.sh aarch64-linux-android 26
cargo build --target "$TRIPLE" --release --manifest-path ./userspace/ksud/Cargo.toml

echo "== 4/6 Signing key"
if [ ! -f "$KEYSTORE" ]; then
  mkdir -p "$(dirname "$KEYSTORE")"
  read -rsp "Choose a password for the new keystore: " KS_PASS; echo
  keytool -genkeypair -alias "$KEY_ALIAS" -keyalg RSA -keysize 2048 -validity 36500 \
    -storepass "$KS_PASS" -keypass "$KS_PASS" -dname "CN=KernelSU Manager" \
    -storetype JKS -keystore "$KEYSTORE"
  echo "Created $KEYSTORE -- back it up; future updates must use the same key."
else
  read -rsp "Keystore password for $KEYSTORE: " KS_PASS; echo
fi

echo "== 5/6 Build manager APK (Gradle)"
cd manager
cp -n gradle.properties gradle.properties.orig 2>/dev/null || true
cp gradle.properties.orig gradle.properties
{
  echo "KEYSTORE_FILE=$KEYSTORE"
  echo "KEYSTORE_PASSWORD=$KS_PASS"
  echo "KEY_ALIAS=$KEY_ALIAS"
  echo "KEY_PASSWORD=$KS_PASS"
} >> gradle.properties
echo "sdk.dir=$ANDROID_HOME" > local.properties
./gradlew clean assembleRelease
cp gradle.properties.orig gradle.properties   # don't leave the password lying around
cd "$REPO"

echo "== 6/6 Pack ksud into the APK and re-sign"
python3 repack_apk.py repack -b release -t release -a arm64-v8a \
  -K "$KEYSTORE" -A "$KEY_ALIAS" -P "$KS_PASS" -S "$KS_PASS" --strip

echo
echo "Done. APK:"
ls -1 "$REPO"/dist/*.apk

# Show this key's identity in the same form the kernel checks (KSU_EXPECTED_SIZE / KSU_EXPECTED_HASH)
tmpc="$(mktemp)"
keytool -exportcert -alias "$KEY_ALIAS" -keystore "$KEYSTORE" -storepass "$KS_PASS" -file "$tmpc" >/dev/null
SIZE="$(printf '0x%x' "$(stat -c%s "$tmpc")")"; HASH="$(sha256sum "$tmpc" | cut -d' ' -f1)"; rm -f "$tmpc"
echo
echo "Your signing cert:     KSU_EXPECTED_SIZE=$SIZE  KSU_EXPECTED_HASH=$HASH"
echo "This fork's kernel expects: 0x30c / 14296df529682e1ada0a4a37f2cab5751f0951706051435394d597168f45dd8b"
echo "If they differ, your kernel will NOT recognise this APK as the manager unless the LKM is rebuilt with your values."
