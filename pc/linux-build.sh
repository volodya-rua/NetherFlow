#!/bin/bash
# NetherFlow for Linux, built on Windows, offline:   bash linux-build.sh [more of cargo build's flags]
#   → target/x86_64-unknown-linux-gnu/release/netherflow
# Rust's own linker (rust-lld) against Ubuntu 24.04's C library — a sysroot of its startup files and libraries, from
# Ubuntu's packages (NF_LINUX_SYSROOT) — and the Android NDK's clang for ring's C and assembly (the internet's
# encryption), built with no system's C headers (ring's own way to be built without them). Everything else the app
# uses on Linux — ALSA, Opus, D-Bus, Wayland, X11, EGL, Vulkan, fontconfig — is opened when it runs, not linked.
cd "$(dirname "$0")" || exit 1
# (bash linux-build.sh check … : cargo check alone — no sysroot needed)
CMD=build; [ "$1" = check ] && { CMD=check; shift; }
# (bash linux-build.sh test --no-run … : the unit tests built for Linux, to be run there)
[ "$1" = test ] && { CMD=test; shift; }
# (the sysroot: NF_LINUX_SYSROOT, or target/linux-sysroot — made from Ubuntu 24.04's own files, not in git)
[ -f ~/.netherflow-dev ] && . ~/.netherflow-dev
S=${NF_LINUX_SYSROOT:-$(pwd -W)/target/linux-sysroot}
NDK=${NF_NDK_BIN:-$(ls -d "$(cygpath -m "$LOCALAPPDATA")"/Android/Sdk/ndk/*/toolchains/llvm/prebuilt/windows-x86_64/bin 2>/dev/null | tail -n 1)}
[ $CMD = check ] || [ -f "$S/usr/lib/x86_64-linux-gnu/Scrt1.o" ] || { echo "no Linux sysroot at $S (set NF_LINUX_SYSROOT)"; exit 1; }
# (NASM, 2.14 or later: rav1d's assembly, its AV1 decoder's quick way — NF_NASM, or the one on PATH; nothing of it goes in the app)
export NASM="${NF_NASM:-nasm}"
"$NASM" -v > /dev/null 2>&1 || { echo "no NASM (put it on PATH, or set NF_NASM to its program)"; exit 1; }
[ -x "$NDK/clang.exe" ] || { echo "no Android NDK clang (set NF_NDK_BIN to its toolchains/llvm/prebuilt/windows-x86_64/bin)"; exit 1; }
LLD="$(rustc --print sysroot | sed 's#\\#/#g')/lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe"
G="$S/usr/lib/gcc/x86_64-linux-gnu/13"
U="$S/usr/lib/x86_64-linux-gnu"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$LLD"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C linker-flavor=ld.lld -C link-arg=--sysroot=$S -C link-arg=-L$U -C link-arg=-L$S/lib/x86_64-linux-gnu -C link-arg=-L$G -C link-arg=--dynamic-linker=/lib64/ld-linux-x86-64.so.2 -C link-arg=$U/Scrt1.o -C link-arg=$U/crti.o -C link-arg=$G/crtbeginS.o -C link-arg=$G/crtendS.o -C link-arg=$U/crtn.o${NF_RUSTFLAGS:+ $NF_RUSTFLAGS}" # (NF_RUSTFLAGS: more of rustc's, e.g. a release's path remapping)
export CC_x86_64_unknown_linux_gnu="$NDK/clang.exe" AR_x86_64_unknown_linux_gnu="$NDK/llvm-ar.exe"
export CFLAGS_x86_64_unknown_linux_gnu="-nostdlibinc -ffreestanding -DRING_CORE_NOSTDLIBINC=1"
cargo $CMD --release --offline --target x86_64-unknown-linux-gnu "$@" || exit
# (the program without its symbols' names, 12 MB nobody's copy needs: a crash names its line without them. With them: netherflow.full)
B=${CARGO_TARGET_DIR:-target}/x86_64-unknown-linux-gnu/release/netherflow
[ $CMD = build ] && [ -f "$B" ] || exit 0
"$NDK/llvm-strip.exe" --strip-all -o "$B.thin" "$B" && mv -f "$B" "$B.full" && mv "$B.thin" "$B"
