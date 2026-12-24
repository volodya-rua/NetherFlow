#!/bin/bash
# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ready.sh <app-release.apk> <out.apk>: the app's own start list (its baseline profile, which the build makes) also put
# where Android's installer looks for one, so a phone makes the app ready as it installs it — from a file too, not only
# from a shop; without it everything's first opening runs unprepared for a day or so. Then lined up and signed again:
# by the release key when NETHERFLOW_SIGNING names its folder (its keystore.properties, as 1.6.5's build read it —
# kept outside the project, never in it), else KS/KSPASS, else the debug key. JAVA_HOME: a JDK 17.
# Check: adb shell cmd package art dump <id> says speed-profile; apksigner verify --print-certs, the signer.
set -e
SDK=${ANDROID_HOME:-$LOCALAPPDATA/Android/Sdk}; BT=$SDK/build-tools/36.0.0
: "${JAVA_HOME:?set JAVA_HOME (a JDK 17)}"
G=$(cygpath -m "$(ls -d ~/.gradle/caches/modules-2/files-2.1)")
CP="$(ls $G/com.android.tools.build/gradle/9.5.3/*/gradle-9.5.3.jar);$(ls $G/org.jetbrains.kotlin/kotlin-stdlib/2.4.21/*/kotlin-stdlib-2.4.21.jar)"
HERE=$(cygpath -m "$(dirname "$(realpath "$0")")"); W=$(cygpath -m "$(mktemp -d)")
unzip -q "$1" 'assets/dexopt/*' -d "$W"
"$JAVA_HOME/bin/java" -cp "$CP" "$HERE/Prof.java" "$W/assets/dexopt/baseline.prof" "$W/assets/dexopt/baseline.profm" "$W/p"
python -c "import shutil,sys,zipfile; shutil.copy(sys.argv[1],sys.argv[2]); zipfile.ZipFile(sys.argv[2],'a').write(sys.argv[3],'assets/art-profile/baseline.prof')" "$1" "$W/a.apk" "$W/p"
"$BT/zipalign.exe" -f -P 16 4 "$W/a.apk" "$W/b.apk"
if [ -n "${NETHERFLOW_SIGNING:-}" ]; then
    props="$NETHERFLOW_SIGNING/keystore.properties"; [ -f "$props" ] || { echo "no keystore.properties in $NETHERFLOW_SIGNING"; exit 1; }
    prop() { sed -n "s/^$1=//p" "$props" | tr -d '\r'; }
    ks=$(prop storeFile); case $ks in /* | ?:*) ;; *) ks="$NETHERFLOW_SIGNING/$ks" ;; esac
    export NF_KS_PASS="$(prop storePassword)" NF_KEY_PASS="$(prop keyPassword)" # (handed over by name, never written out)
    sign=(--ks "$ks" --ks-key-alias "$(prop keyAlias)" --ks-pass env:NF_KS_PASS --key-pass env:NF_KEY_PASS)
else
    sign=(--ks "${KS:-$(cygpath -m ~/.android/debug.keystore)}" --ks-pass "pass:${KSPASS:-android}")
fi
"$BT/apksigner.bat" sign "${sign[@]}" --out "$2" "$W/b.apk"
rm -r "$W"; ls -la "$2"
