#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# NetherFlow's Linux packages, a .deb, a .tar.gz and (where its tools are here) an AppImage, made from the program built for Linux (linux-build.sh), into
# pc/target/linux-pkg. On Linux or in WSL, no root needed:   bash pc/linux/package.sh [the program]
# Each holds the program — the app's own files (pc/assets) are inside it already —, this folder's desktop entry, its
# icons (16 to 512) and AppStream entry, and the licence: LICENSE, NOTICE, and pc/assets/about/licenses.
# The .deb puts the program in /opt/NetherFlow (Sing's AI looks beside it), as the current app's .deb does; the AppImage
# starts by AppImage's own static runtime (type2-runtime, the one electron-builder's newer AppImage tools use: nothing to
# install first on Ubuntu 22.04 and newer — no libfuse2). Needs dpkg-deb, mksquashfs (squashfs-tools), and that runtime:
# from electron-builder's cache, or RUNTIME=<its file>.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
pc=$(dirname "$here")
root=$(dirname "$pc")
bin=${1:-$pc/target/x86_64-unknown-linux-gnu/release/netherflow}
out=${OUT:-$pc/target/linux-pkg}
ver=$(sed -n 's/^version = "\(.*\)"\r*$/\1/p' "$pc/Cargo.toml" | head -n 1)
runtime=${RUNTIME:-$(ls ~/.cache/electron-builder/appimage@1.0.3/*/runtimes/runtime-x64 2>/dev/null | head -n 1 || true)}
[ -f "$bin" ] || { echo "no program at $bin: build it first (linux-build.sh)"; exit 1; }
command -v dpkg-deb >/dev/null || { echo "dpkg-deb isn't here"; exit 1; }

# (laid out on Linux's own disk, where a file's mode is kept — not on Windows' through WSL)
work=$(mktemp -d /var/tmp/nf-pkg.XXXXXX)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"

# what both carry, under <dir>/usr/share
lay() {
    local d=$1 n
    install -Dm644 "$here/netherflow.desktop" "$d/usr/share/applications/netherflow.desktop"
    for n in 16 24 32 48 64 128 256 512; do
        install -Dm644 "$here/icons/$n.png" "$d/usr/share/icons/hicolor/${n}x$n/apps/netherflow.png"
    done
    install -Dm644 "$here/io.github.volodya_rua.netherflow.metainfo.xml" "$d/usr/share/metainfo/io.github.volodya_rua.netherflow.metainfo.xml"
    install -Dm644 "$root/LICENSE" "$d/usr/share/doc/netherflow/LICENSE"
    install -Dm644 "$root/NOTICE" "$d/usr/share/doc/netherflow/NOTICE"
    # (a Windows checkout's line ends taken out: the desktop reads the entry's lines by their \n alone)
    sed -i 's/\r$//' "$d/usr/share/applications/netherflow.desktop" "$d/usr/share/metainfo/io.github.volodya_rua.netherflow.metainfo.xml"
    if [ -d "$pc/assets/about/licenses" ]; then
        mkdir -p "$d/usr/share/doc/netherflow/licenses"
        cp -r "$pc/assets/about/licenses/." "$d/usr/share/doc/netherflow/licenses/"
        chmod -R u=rwX,go=rX "$d/usr/share/doc/netherflow/licenses"
    fi
}

# ---- the .deb ----
deb=$work/deb
install -Dm755 "$bin" "$deb/opt/NetherFlow/netherflow"
mkdir -p "$deb/usr/bin"
ln -s /opt/NetherFlow/netherflow "$deb/usr/bin/netherflow"
lay "$deb"
mkdir -p "$deb/DEBIAN"
chmod 755 "$deb" "$deb/DEBIAN"
# (1.6.5's own clean-up as it's replaced — electron-builder's postrm, run after this one's files are in — takes the link
# /usr/bin/netherflow away with its update-alternatives --remove: put back as this one is set up)
printf '#!/bin/sh\nset -e\nln -sf /opt/NetherFlow/netherflow /usr/bin/netherflow\n' >"$deb/DEBIAN/postinst"
chmod 755 "$deb/DEBIAN/postinst"
# (the C library it was built against: the newest symbol version it asks for)
glibc=$(grep -ao 'GLIBC_2\.[0-9]*' "$bin" | sort -uV | tail -n 1 | sed 's/GLIBC_//')
# (what it opens as it runs, linked to nothing: the window — Wayland or X11 —, the graphics — Vulkan or EGL —, the sound,
# Opus, the media keys and notifications — D-Bus)
cat >"$deb/DEBIAN/control" <<EOF
Package: netherflow
Version: $ver
Architecture: amd64
Maintainer: Volodya.rua <341986736+volodya-rua@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$deb" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libwayland-client0 | libx11-6, libxkbcommon0, libxkbcommon-x11-0, libvulkan1 | libegl1, libasound2t64 | libasound2, libopus0, libdbus-1-3
Section: sound
Priority: optional
Homepage: https://volodya-rua.github.io/NetherFlow/
Description: Search any song, hear it in full, read the lyrics in sync
 NetherFlow by Volodya.rua: search any song, hear it in full, read the lyrics in sync.
EOF
(cd "$deb" && find opt usr -type f -exec md5sum {} + | sort -k2) >"$deb/DEBIAN/md5sums"
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/NetherFlow-$ver-amd64.deb" >/dev/null

# ---- the .tar.gz: bin/ and share/ under one folder — unpacked into ~/.local (--strip-components=1) it's installed
# for this user alone, its icon and entry in the desktop's app list ----
tgz=$work/NetherFlow-$ver
install -Dm755 "$bin" "$tgz/bin/netherflow"
lay "$tgz"
mv "$tgz/usr/share" "$tgz/share" && rmdir "$tgz/usr"
tar -C "$work" --owner=0 --group=0 -czf "$out/NetherFlow-$ver-x86_64.tar.gz" "NetherFlow-$ver"

# ---- the AppImage (only with its runtime and mksquashfs) ----
if [ ! -f "$runtime" ] || ! command -v mksquashfs >/dev/null; then
    echo "(no AppImage: its runtime — RUNTIME=<file> — or mksquashfs isn't here)"
    ls -l "$out/NetherFlow-$ver-amd64.deb" "$out/NetherFlow-$ver-x86_64.tar.gz"
    exit 0
fi
app=$work/AppDir
install -Dm755 "$bin" "$app/netherflow"
ln -s netherflow "$app/AppRun"
lay "$app"
cp "$app/usr/share/applications/netherflow.desktop" "$app/netherflow.desktop"
ln -s usr/share/icons/hicolor/512x512/apps/netherflow.png "$app/netherflow.png"
ln -s netherflow.png "$app/.DirIcon"
chmod 755 "$app"
img=$out/NetherFlow-$ver-x86_64.AppImage
rm -f "$img"
# (its files in a SquashFS — gzip: quick to open at every start, as the current app's — after room for the runtime)
mksquashfs "$app" "$img" -offset "$(stat -c %s "$runtime")" -all-root -noappend -no-progress -quiet -no-xattrs -no-fragments -comp gzip
dd if="$runtime" of="$img" conv=notrunc status=none
chmod 755 "$img"

ls -l "$out/NetherFlow-$ver-amd64.deb" "$out/NetherFlow-$ver-x86_64.tar.gz" "$img"
