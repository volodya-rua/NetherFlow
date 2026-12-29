# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# ---------- Settings your way (Customize › Settings panel: knobs/setpanel.rs) ----------
# Read in by smoke.sh: its go, $EXE, $T, $NET, n and the stand-in for the internet. In a profile of its own (sp), started
# empty: today's Settings. Its line in the log: "setpanel <settings|customize> | pages <names> | mode | pinned | hidden |
# list | strip | opens | notes | spacing | find | chips <the order's first two, where> | tall <the page's height> | scroll
# | tip <the row whose note shows> | menu <a row's menu: its items, where>".
NET0=$NET
rm -rf "$T/sp"
NET="$NET0 --profile $T/sp"
sp_last() { grep -a "^   setpanel ${1:-settings} " "$T/log" | tail -n 1; }
sp_fail() { echo "FAILED, run $n: $1"; grep -aE '^(do |   setpanel |   swipe |   plain: |   find settings)' "$T/log" | tail -n 30 | cut -c1-700; exit 1; }
sp_after() { awk -v w="do $1" 'index($0, w) == 1 { b = "" } { b = b $0 "\n" } END { printf "%s", b }' "$T/log"; } # (the log from the last press of those words)
sp_num() { grep -a '^   setpanel settings ' "$T/log" | sed -n "s/.* | $1 \([0-9]*\) | .*/\1/p"; } # (each line's number after that word)

# as it came: today's pages and rows; a row pinned goes on a first page, Yours; a row hidden leaves the rows, Show hidden
# at their foot; a page hidden leaves the pages
go "settings,look,look,set:Pin=Autoplay,look,look,set:Hide=Lyrics size,look,look,set:Hide=page:Paused,look,look" 7 \
    'settings 32 rows' \
    '   setpanel settings | pages Basics, Top buttons, Home, Lyrics, Song parts, Player, Quality tag, Paused, Controls, Playback, Library, Updates | mode Classic | pinned - | hidden - | list Pages | strip Names and dots | opens The page you left | notes Shown | spacing Normal | find Clears on close | chips - |' \
    '| pages Yours, Basics, Top buttons, Home, ' '| pinned Autoplay | hidden - |' \
    '| pinned Autoplay | hidden Lyrics size |' ', Song parts, Double-click to pause, Autoplay, Smooth mix, Sync, Liked songs offline, Island, Show hidden | unbuilt' \
    '| pinned Autoplay | hidden Lyrics size, page:Paused |'
grep -a 'plain: .*Lyrics size' "$T/log" | tail -n 1 | grep -q 'Show hidden' && sp_fail "the hidden row still in the rows"
sp_last | grep -q '| pages [^|]*Paused' && sp_fail "the hidden page still there: $(sp_last)"
[ "$(grep -ac '| pages Yours, ' "$T/log")" -ge 4 ] || sp_fail "Yours didn't stay first"

# (kept) Show hidden: one page back, then All; Yours as Settings' mode: the pinned ones alone; Classic again, unpinned
go "settings,look,set:Show hidden=Paused page,look,look,set:Show hidden=All,look,look,set:Settings=Yours,look,look,set:Settings=Classic,set:Pin=Autoplay,look,look" 7 \
    '| pinned Autoplay | hidden Lyrics size |' '| pinned Autoplay | hidden - |' \
    '   setpanel settings | pages Yours | mode Yours | pinned Autoplay |' 'plain: Settings, Autoplay | unbuilt' \
    '| mode Classic | pinned - | hidden - |'
sp_last | grep -qF '| pages Basics, Top buttons, Home, Lyrics, Song parts, Player, Quality tag, Paused, Controls, Playback, Library, Updates |' || sp_fail "not today's pages again: $(sp_last)"

# the pages' order: Home pressed (a place up), then Reset page order
go "settings,look,tick:Settings page order=Home,look,look,set:Reset page order=Reset,look,look" 5 \
    '| pages Home, Basics, Top buttons, Lyrics, Song parts, Player, Quality tag, Paused, Controls, Playback, Library, Updates |' 'setpanel order reset'
sp_last | grep -qF '| pages Basics, Top buttons, Home, Lyrics, ' || sp_fail "Reset page order didn't: $(sp_last)"

# dragged: in Customize › Settings panel, Home's chip dragged onto Basics' takes its place
go "set:Customize=Open,look,page:Settings panel,look,look" 5 '   setpanel customize | ' '| chips Basics@'
xy=$(sp_last customize | sed -n 's/.* | chips Basics@\([0-9]*\):\([0-9]*\), Home@\([0-9]*\):\([0-9]*\) | .*/\3:\4:\1:\2/p')
[ -n "$xy" ] || sp_fail "no chips to drag: $(sp_last customize)"
go "set:Customize=Open,look,page:Settings panel,look,look,drag:$xy,look,look,look" 6 '| chips Home@' 'changed Settings page order=Home | Basics | Lyrics'
go "settings,look,look,set:Reset page order=Reset,look" 4 '| pages Home, Basics, Top buttons, Lyrics, ' 'setpanel order reset'

# one long list: every page under its name, one page; the wheel scrolls it, a page asked for comes to the top
go "set:Settings pages=One long list,settings,look,look,hover:1000:450,wheel:-240,look,look,page:Playback,look,look" 7 \
    '| list One long list |' 'swipe settings | page 1/1 All |'
s=$(sp_num scroll | sort -n | uniq | tr '\n' ' ')
[ "$(echo $s | wc -w)" -ge 3 ] || sp_fail "the long list didn't scroll: $s"
go "set:Settings pages=Pages,settings,look" 3 '| list Pages |' 'swipe settings | page 1/12 Basics |'

# notes hidden, the rows closer, roomier: the page shorter, shorter still, taller (Home's: its rows on one page whatever
# the notes and spacing — Basics' fill a second page with the notes shown); the note only for the row pointed at; the
# strip's names alone, its dots alone
go "settings,page:Home,look,look,set:Settings notes=Hidden,look,look,set:Settings row spacing=Compact,look,look,set:Settings row spacing=Roomy,look,look,set:Settings row spacing=Normal,set:Settings notes=Only for the row you point at,hover:1000:300,look,look,set:Settings page strip=Dots only,look,look,set:Settings page strip=Names only,look,look" 10.5 \
    '| notes Hidden | spacing Normal |' '| notes Hidden | spacing Compact |' '| notes Hidden | spacing Roomy |' '| strip Dots only |' '| strip Names only |'
t=($(grep -a '^   setpanel settings ' "$T/log" | sed -n 's/.* | notes \([^|]*\) | spacing \([^|]*\) | .* | tall \([0-9]*\) | .*/\1\/\2=\3/p' | uniq | sed 's/ /_/g'))
tall() { for x in "${t[@]}"; do [ "${x%%=*}" = "$1" ] && { echo "${x#*=}"; return; }; done; }
a=$(tall Shown/Normal) b=$(tall Hidden/Normal) c=$(tall Hidden/Compact) d=$(tall Hidden/Roomy)
[ -n "$a" ] && [ -n "$d" ] && [ "$b" -lt "$a" ] && [ "$c" -lt "$b" ] && [ "$d" -gt "$b" ] || sp_fail "the page's height: as it came $a, notes hidden $b, compact $c, roomy $d"
grep -a '| notes Only for the row you point at |' "$T/log" | grep -q '| tip [A-Z]' || sp_fail "no note for the row pointed at"
go "settings,set:Settings notes=Shown,set:Settings page strip=Names and dots,look" 3 '| strip Names and dots | opens The page you left | notes Shown |'

# opens on its first page every time; or on the page it was on, kept across a start
go "set:Settings opens on=The first page,settings,look,page:Updates,look,look,settings,look,settings,look,look" 7 'swipe settings | page 12/12 Updates'
sp_after settings | grep -a 'swipe settings | page' | tail -n 1 | grep -q 'page 1/12 Basics' || sp_fail "it didn't open on its first page"
go "set:Settings opens on=Kept across restarts,settings,look,page:Updates,look,look" 5 'swipe settings | page 12/12 Updates'
go "settings,look,look" 4 'swipe settings | page 12/12 Updates' '| opens Kept across restarts |'
go "set:Settings opens on=The page you left,look" 3

# the find box keeps what was typed, Settings closed and opened again
go "set:Settings find box=Keeps it,settings,look,key:ctrl+f,type:lyrics,look,look,settings,look,settings,look,look" 7 'find settings "lyrics" | found'
sp_after settings | grep -aq 'find settings "lyrics"' || sp_fail "the words went with Settings closed"
go "set:Settings find box=Clears on close,look" 3

# a right press on a row: its menu (Hide this row | Hide this page | Pin to Yours); Esc closes it, Settings stays; its Pin
# to Yours pressed: pinned
go "settings,look,rclick:1000:250,look,look,key:Escape,look,look" 6 '| menu ' 'panel Some(Settings)'
line=$(grep -a '^   setpanel settings .* | menu [^-]' "$T/log" | tail -n 1)
label=$(echo "$line" | sed -n 's/.* | menu \([^:]*\): .*/\1/p')
pin=$(echo "$line" | sed -n 's/.*Pin to Yours@\([0-9]*:[0-9]*\).*/\1/p')
[ -n "$label" ] && [ -n "$pin" ] && echo "$line" | grep -q 'Hide this row@' || sp_fail "the row's menu: $line"
sed -n '/^do key:Escape/,$p' "$T/log" | grep -a '^   setpanel settings' | tail -n 1 | grep -q '| menu -$' || sp_fail "Esc didn't close the row's menu"
go "settings,look,rclick:1000:250,look,click:$pin,look,look" 6 "| pinned $label |" '| pages Yours, '

# found by the search, a row you hid comes back; in Customize a page hidden leaves its pages, Show hidden brings it back
go "set:Pin=$label,set:Hide=Smooth mix,settings,look,key:ctrl+f,type:smooth mix,look,key:Enter,look,look" 6 '| hidden Smooth mix |' '| pinned - | hidden - |'
go "set:Customize=Open,look,set:Hide=custom:Timeline,look,look,set:Show hidden=Timeline page,look,look" 6 '| hidden custom:Timeline |'
grep -a '^   setpanel customize .* | hidden custom:Timeline |' "$T/log" | tail -n 1 | grep -q '| pages [^|]*Timeline' && sp_fail "Customize's hidden page still there"
sp_last customize | grep -q '| pages [^|]*Timeline[^|]* | .* | hidden - |' || sp_fail "Show hidden didn't bring Customize's page back: $(sp_last customize)"
NET=$NET0

# the phone: its Settings sheet follows the order, the pinned (Yours first), the hidden; a long press on a row (rowmenu)
# gives Hide | Pin, an item pressed closes it; one long list: no tabs; notes hidden; the look carries the strip and opens
sp_phone() {
    local acts="$1" secs="$2"
    shift 2
    n=$((n + 1))
    rm -f "$T/log"
    NETHERFLOW_KOTLIN=1 NETHERFLOW_PHONE=2.625 timeout 180 "$EXE" --offscreen --mute --demo --size 412x915 --profile "$T/spp" --log "$T/log" $NET --do "$acts" --quit "$secs" || { echo "FAILED, run $n: the app stopped answering or fell over ($acts)"; exit 1; }
    for want in "$@"; do
        grep -qF -- "$want" "$T/log" || { echo "FAILED, run $n: no \"$want\" after $acts"; grep -aE "^(do |phone sheet)" "$T/log" | tail -n 20 | cut -c1-500; exit 1; }
    done
    echo "ok $n: $acts"
}
rm -rf "$T/spp"
sp_phone "settings,look,look,set:Pin=Autoplay,set:Hide=page:Library,tick:Settings page order=Home,look,look,phone:rowmenu:Lyrics=Lyrics size,look,look,phone:rowset:Hide=Lyrics size,look,look" 8 \
    '"key":"settings"' '"go":"rowmenu:Basics=' '"tabs":true' '"setpanel.opens":"The page you left","setpanel.strip":"Names and dots"' \
    '"key":"rowmenu","s":' '"t":"Lyrics size"' '{"do":"rowset:Hide=Lyrics size","icon":"MINUS","t":"Hide this row"}' '{"do":"rowset:Hide=page:Lyrics","icon":"MINUS","t":"Hide this page"}' '{"do":"rowset:Pin=Lyrics size","icon":"PLUS","t":"Pin to Yours"}'
sheet=$(grep -a '^phone sheet .*"key":"settings"' "$T/log" | tail -n 1)
[ "$(echo "$sheet" | grep -o '{"k":"title","t":"[^"]*"}' | head -n 3 | sed 's/.*"t":"\(.*\)"}/\1/' | tr '\n' ',')" = 'Yours,Home,Basics,' ] || { echo "FAILED, run $n: the phone's pages: $(echo "$sheet" | grep -o '{"k":"title","t":"[^"]*"}' | tr '\n' ' ')"; exit 1; }
echo "$sheet" | grep -qF '{"k":"title","t":"Library"}' && { echo "FAILED, run $n: the phone's hidden page still there"; exit 1; }
echo "$sheet" | grep -qF '"t":"Lyrics size"' && { echo "FAILED, run $n: the phone's hidden row still there"; exit 1; }
echo "$sheet" | grep -qF '"t":"Show hidden"' || { echo "FAILED, run $n: no Show hidden on the phone"; exit 1; }
sed -n '/^do phone:rowset/,$p' "$T/log" | grep -aq '^phone sheet .*"key":"rowmenu"' && { echo "FAILED, run $n: the phone's row menu stayed open"; exit 1; }
sp_phone "settings,look,set:Settings pages=One long list,set:Settings notes=Hidden,look,look" 5 '"tabs":false' '"s":"","t":"Lyrics animation"'
# held sideways: the new look, or Classic, as 1.6.5 had it (its row; the theme Kotlin's screens are given says which)
sp_phone "settings,look,look" 3 '"t":"Horizontal layout"' '"old":false'
sp_phone "settings,look,phone:own:Horizontal layout=Classic,look,look" 3.5 '"old":true'
sp_phone "look,look" 2.5 '"old":true'
echo "ok: the phone's Settings sheet"
