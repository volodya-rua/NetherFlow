#!/bin/bash
# The unit tests built for Linux and run on a real Ubuntu: the hidden VM's guest (a WSL distro, NF_VM_DISTRO,
# started first: wsl -d $NF_VM_DISTRO -- bash /vm/run.sh noble). The tests find their files by the source folder's path as
# it was built (Windows' own, e.g. C:\Users\…\pc): in the guest a folder of that very name (one name, backslashes and all)
# holds tests/, so they're found as on Windows. The AV1 music video made there (tests/make_av1_mv.py).
#   bash tests/linux/unit.sh [noble|resolute] [the tests' own flags, e.g. a name]     (from Windows, Git Bash)
cd "$(dirname "$0")/../.." || exit 1
R=${1:-noble}; shift
L=$(mktemp)
bash linux-build.sh test --no-run --bin netherflow > "$L" 2>&1 || { tail -20 "$L"; exit 1; }
T=$(grep -o 'deps.netherflow-[0-9a-f]*' "$L" | tail -1 | tr '\\' /)
[ -n "$T" ] || { echo "no test program in the build's log"; exit 1; }
[ -f ~/.netherflow-dev ] && . ~/.netherflow-dev; : "${NF_VM_DISTRO:?set it to the test VM, a WSL distro}"
G() { MSYS_NO_PATHCONV=1 wsl.exe -d "$NF_VM_DISTRO" --exec /vm/g.sh "$R" "$@"; }
W=/mnt$(pwd)
F=(); for f in assets/fonts/*.ttf; do F+=("$W/$f"); done
M=$(pwd -W | tr / '\\') # (the source folder's path as the tests were built with it)
G "rm -rf nft && mkdir -p nft" && G put "$W/target/x86_64-unknown-linux-gnu/release/$T" tester@127.0.0.1:nft/t &&
    G put -r "$W/tests" tester@127.0.0.1:nft/ && G "mkdir -p nft/assets/fonts" && G put "${F[@]}" tester@127.0.0.1:nft/assets/fonts/ &&
    G "cd nft && mkdir -- '$M' && mv tests assets '$M/'" ||
    { echo "couldn't put the files in the guest"; exit 1; }
G "cd nft && python3 '$M/tests/make_av1_mv.py' mv-av1.mp4 > /dev/null && NETHERFLOW_MV_AV1=\$PWD/mv-av1.mp4 ./t --test-threads 4 $* 2>&1 | grep -E 'FAILED|panicked|test result' | cut -c1-300"
