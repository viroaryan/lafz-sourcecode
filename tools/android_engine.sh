#!/bin/sh
# Builds the engine for Android and puts it, with the models, into the app.
# Needs: rustup target add aarch64-linux-android x86_64-linux-android; the NDK in $NDK or the default SDK folder.
set -e
cd "$(dirname "$0")/.."
: "${NDK:=$(ls -d "${ANDROID_HOME:-$HOME/AppData/Local/Android/Sdk}"/ndk/* | tail -1)}"
bin=$(ls -d "$NDK"/toolchains/llvm/prebuilt/*/bin)
ext=; [ -f "$bin/clang.exe" ] && ext=.cmd && bin=$(cygpath -m "$bin")
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android26-clang$ext"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$bin/x86_64-linux-android26-clang$ext"
for t in ${ABIS:-aarch64 x86_64}; do
  cargo build --release -p lafz-mobile --target $t-linux-android
  case $t in aarch64) d=android/app/src/main/jniLibs/arm64-v8a;; *) d=android/app/src/debug/jniLibs/x86_64;; esac
  mkdir -p $d
  "$bin/llvm-strip" -o $d/liblafz.so "${CARGO_TARGET_DIR:-target}/$t-linux-android/release/liblafz.so"
done
mkdir -p android/app/src/main/assets/models
for m in hi-mr-ur.tzf en-es-it-pt.tzf silero_vad.onnx tinylid.bin tinypar.tpar hien.bin hien.spm enhi.bin enhi.spm; do
  [ -f android/app/src/main/assets/models/$m ] || cp models/$m android/app/src/main/assets/models/
done
