# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# The Android app, built: the PC app's own Rust program (pc/src) as the library netherflow_android, for each kind of
# phone asked — the emulator's x86_64 unless ABIS names others (arm64-v8a, x86_64) — into the app's jniLibs, then the
# Kotlin app around it (a debug build: the debug key only). Offline: every crate from the cargo cache, Gradle and its
# plugin from ~/.gradle's — anything missing stops the build. Needs the Android SDK (ANDROID_HOME, else the usual
# place), its NDK, Rust's Android targets, Gradle 9.9.3 in ~/.gradle.
#   bash build.sh            ABIS="arm64-v8a x86_64" bash build.sh            RUST=only bash build.sh
# (CARGO_TARGET_DIR as ever: the Rust side's build folder)
set -e
cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-$LOCALAPPDATA/Android/Sdk}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -1)}"
[ -d "$NDK" ] || { echo "no Android NDK (set ANDROID_NDK_HOME)"; exit 1; }
BIN="$(ls -d "$NDK"/toolchains/llvm/prebuilt/*/bin | head -1)"
CMD=""; EXE=""; case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) CMD=".cmd"; EXE=".exe";; esac
API=26 # (the oldest Android the app runs on: 8.0, the first with AAudio — the sound engine plays through it)
OUT="${CARGO_TARGET_DIR:-../target}"
for abi in ${ABIS:-x86_64}; do
  case $abi in
    arm64-v8a) triple=aarch64-linux-android ;;
    x86_64) triple=x86_64-linux-android ;;
    armeabi-v7a) triple=armv7-linux-androideabi; export RUSTC_BOOTSTRAP=rav1d ;; # (many TVs: a 64-bit chip with 32-bit Android on it. rav1d asks for an unfinished part of Rust on 32-bit ARM alone: let it, that crate only)
    *) echo "no such kind of phone: $abi"; exit 1 ;;
  esac
  V=$(echo "$triple" | tr 'a-z-' 'A-Z_'); v=$(echo "$triple" | tr '-' '_')
  cc="${triple/armv7-/armv7a-}" # (the NDK's own name for its 32-bit ARM compiler)
  export "CARGO_TARGET_${V}_LINKER=$BIN/$cc$API-clang$CMD"
  export "CARGO_TARGET_${V}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384${NF_RUSTFLAGS:+ $NF_RUSTFLAGS}" # (16 KB pages: Android 15's phones load it too; NF_RUSTFLAGS: more of rustc's, e.g. a release's path remapping)
  export "CC_$v=$BIN/$cc$API-clang$CMD" "CXX_$v=$BIN/$cc$API-clang++$CMD" "AR_$v=$BIN/llvm-ar$EXE" # (ring's C and assembly)
  (cd .. && cargo build --release --offline --target "$triple" --features android --example netherflow_android -j "${JOBS:-8}")
  mkdir -p "app/src/main/jniLibs/$abi"
  # (without its symbols' names, 13 MB nobody's phone needs: a crash names its line without them; the build folder's keeps them)
  "$BIN/llvm-strip$EXE" --strip-unneeded -o "app/src/main/jniLibs/$abi/libnetherflow_android.so" "$OUT/$triple/release/examples/libnetherflow_android.so"
done
[ "$RUST" = only ] && exit 0
export ANDROID_HOME="$SDK"
G="$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.9.3-bin/*/gradle-9.9.3/bin | head -1)"
[ -d "$G" ] || { echo "Gradle 9.9.3 isn't in ~/.gradle (a download: ask first)"; exit 1; }
K="${KIND:-debug}" # (KIND=release: what phones get, smaller and quicker; debug: the tests', its files open to run-as)
"$G/gradle$( [ -n "$CMD" ] && echo .bat )" --offline -q "assemble${K^}"
ls -la "app/build/outputs/apk/$K/app-$K.apk"
