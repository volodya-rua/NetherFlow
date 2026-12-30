// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
//! The phone's own settings, which a computer has none of (1.6.5's "This device"): the lyrics on the lock screen, the
//! home screen's widget, the screens' size, the car and what plays when something's connected. Each is said here as
//! Settings' other rows are; a press comes back as `own:<row>=<choice>`; what the phone itself does of it is Phone.kt's.
use super::*;

/// On mobile data now (Phone.kt says it as it changes): Quality's Auto and Liked songs offline go by it.
pub static METERED: AtomicBool = AtomicBool::new(false);

const CARS: &str = "netherflow.cars"; // (a Bluetooth's name → yours, or not)
pub const SIZE: &str = "Interface size";
const SIDE: &str = "Horizontal layout"; // (a phone held sideways: Player.kt)
pub const NEWS: &str = "Update notifications"; // (settings.rs's own row: On only where Android lets it)
const SHADE: &str = "Player in notifications"; // (there only while the phone hides them: Phone.kt, player)
const TWICE: &str = "Double tap"; // (on the song's page: Player.kt, stage)
const ISLE: &str = "Song in the island"; // (the phone's own, where it doesn't come by itself: Isle.kt)

// each row: its name, its choices (the first: as it comes, kept as nothing — but the lock screen's, On as it comes since
// the user's word, 23 Dec, and the island's, On on vivo's and iQOO's phones, both their choices kept by name: own, own_do;
// where a phone has the island two ways, it's Big, Small or Off: isle_row),
// its words, where it's kept
const ROWS: &[(&str, &[&str], &str, &str)] = &[
    ("Lyrics on the lock screen", &["Off", "On"], "The sung line under the song's name, on the widget too.", "netherflow.locklyrics"),
    (SIZE, &["100%", "110%", "125%", "150%"], "Bigger buttons, lists and words. Lyrics have their own size.", "netherflow.uisize"),
    (SIDE, &["New", "Classic"], "Phone held sideways: the new look, or Classic, as in 1.6.5.", "netherflow.sideways"),
    (TWICE, &["Off", "On"], "On the song's page: a side skips back or on, the middle pauses or plays.", "netherflow.dbltap"),
    (ISLE, &["Off", "On", "Big", "Small"], "Can show the song beside the clock or round the camera while other apps are open.", "netherflow.isle"),
    ("In the car", &["Drive mode", "Off"], "Drive mode opens with Android Auto or your car's Bluetooth.", "netherflow.cardrive"),
    ("Play when connected", &["On", "Off"], "Plays on when Bluetooth, a cable or Android Auto connects.", "netherflow.connectplay"),
];

// the island's choices on this phone, and the one of them that's on: kept on a phone with two, a choice still reads on one with one
fn isle_row(two: bool, kept: &str) -> (&'static [&'static str], &'static str) {
    let cur = match kept {
        "Off" => "Off",
        "Small" if two => "Small",
        _ if two => "Big",
        _ => "On",
    };
    (if two { &["Big", "Small", "Off"] } else { &["Off", "On"] }, cur)
}

/// What the phone's connected to, as Phone.kt last said it.
#[derive(Default)]
pub struct Own {
    auto: bool,  // (Android Auto running)
    pub bt: String, // (the Bluetooth the sound goes to: its name)
    pub notes: bool, // (it lets the app notify)
    hid: bool,       // (it has said that it doesn't)
    alone: bool, // (the phone lets the app open by itself: "Display over other apps")
    isle: String, // (how the song gets into its island: Isle.kt's way)
    vivo: bool,
    pub car: bool,
    drove: bool, // (Drive mode came up by itself: it goes the same way)
    asked: Vec<String>,
}

impl App {
    fn own(&self, row: &str) -> &str {
        let r = ROWS.iter().find(|r| r.0 == row).unwrap_or(&ROWS[0]);
        let v = self.store.get(r.3);
        if r.1.contains(&v) { v } else if r.0 == ROWS[0].0 || r.0 == ISLE && self.phone.own.vivo { "On" } else { r.1[0] }
    }

    /// The screens' size (Kotlin's own: Rust's picture stays as it is).
    pub(super) fn own_size(&self) -> f32 {
        self.own(SIZE).trim_end_matches('%').parse().map_or(1., |v: f32| v / 100.)
    }

    /// Held sideways, the player as 1.6.5 had it (Kotlin's, its lyrics here: lyrics.rs).
    pub(crate) fn own_classic(&self) -> bool {
        self.own(SIDE) == "Classic"
    }

    /// Two quick taps on the song's page do something (Kotlin's: Player.kt).
    pub(super) fn own_twice(&self) -> bool {
        self.own(TWICE) == "On"
    }

    /// The song wanted in the phone's island, and which one (Kotlin's: Isle.kt).
    pub(super) fn own_isle(&self) -> &str {
        self.own(ISLE)
    }

    /// Settings' own of its section `n`: after the computer's there.
    pub(super) fn own_rows(&self, n: &str) -> Vec<Value> {
        let row = |n: &str| ROWS.iter().find(|r| r.0 == n).map_or(Value::Null, |r| json!({ "k": "choice", "t": r.0, "s": if tv() { r.2.replace(", on the widget too", "").replace("Bluetooth, a cable or Android Auto", "Bluetooth or a cable") } else { r.2.into() }, "cur": self.own(n), "opts": r.1, "do": format!("own:{n}") }));
        let ask = |t: &str, s: &str, w: &str| json!({ "k": "btns", "t": t, "s": s, "items": [{ "t": w, "do": format!("own:{t}={w}") }] });
        match n {
            "Basics" => return vec![row(SIZE)],
            "Player" if !tv() => {
                let mut b = vec![row(SIDE)];
                match self.phone.own.isle.as_str() {
                    way @ ("live" | "big") => {
                        let mut r = row(ISLE);
                        let (opts, cur) = isle_row(way == "big", self.own(ISLE));
                        (r["opts"], r["cur"]) = (json!(opts), cur.into());
                        if way == "big" {
                            r["s"] = "Can show the song in Origin Island. Big: its cover and buttons. Small: its name.".into();
                        } else if self.phone.own.vivo {
                            r["s"] = "Can show the song in Origin Island while other apps are open.".into();
                        }
                        b.push(r);
                    }
                    "ask" => b.push(ask(ISLE, "Once, in vivo's settings: Audio source apps › All apps › NetherFlow.", "Open")),
                    _ => {}
                }
                if self.phone.own.hid {
                    b.push(ask(SHADE, "NetherFlow's notifications are off here. Some phones hide the player with them.", "Turn on"));
                }
                return b;
            }
            "Lyric extras" if !tv() => return vec![row(ROWS[0].0)], // (a TV has no lock screen)
            "Controls" if !tv() => return vec![row(TWICE)],
            // (home's two: the computer's one row, "Home", said as each by itself)
            "Home" => {
                let pick = self.home_rows();
                let two = [("Recently played", "The songs you played last, at the foot of home.", "ongs"), ("Albums", "The albums you opened last, before those songs.", "lbums")];
                let mut b = two.map(|(t, s, w)| json!({ "k": "choice", "t": t, "s": s, "cur": if pick.contains(w) { "On" } else { "Off" }, "opts": ["On", "Off"], "do": format!("own:{t}") })).to_vec();
                if !tv() {
                    b.push(ask("Home-screen widget", "The song and its buttons on your home screen.", "Add"));
                }
                return b;
            }
            "Car" if tv() => return vec![row("Play when connected")], // (no car, nothing to turn a wheel with)
            "Car" => {}
            _ => return Vec::new(),
        }
        let (o, cars) = (&self.phone.own, self.store.json(CARS));
        let mut b = vec![ask("Wheel mode", "A small screen above, a wheel to turn below.", "Start"), row("In the car"), row("Play when connected")];
        if !o.bt.is_empty() && !o.auto {
            let cur = cars[&o.bt].as_bool().map_or("", |y| if y { "Yes" } else { "No" });
            b.push(json!({ "k": "choice", "t": format!("Is {} your car?", o.bt), "s": "Kept on this phone only.", "cur": cur, "opts": ["Yes", "No"], "do": "own:car" }));
        }
        if cars.as_object().is_some_and(|c| !c.is_empty()) {
            b.push(ask("Forget my cars", "Their Bluetooth names, kept on this phone only.", "Forget"));
        }
        b.push(ask("Start by itself in the car", "Opens NetherFlow when you pick a song on your car's screen.", if o.alone { "Allowed" } else { "Allow" }));
        b.push(ask("Android Auto", "Missing? Turn on Unknown sources in its developer settings.", "Its settings"));
        b
    }

    /// A press on one of them: `<row>=<choice>`. What the phone does of it goes to Kotlin (`phone`, a word).
    pub(super) fn own_do(&mut self, ctx: &egui::Context, arg: &str) {
        let (row, v) = arg.split_once('=').unwrap_or((arg, ""));
        match row {
            "car" => {
                let mut m = self.store.json(CARS).clone();
                if !m.is_object() {
                    m = json!({});
                }
                m[self.phone.own.bt.as_str()] = (v == "Yes").into();
                self.store.set(CARS, m);
                self.own_car(ctx, "");
            }
            "Forget my cars" => {
                self.store.set(CARS, Value::Null);
                self.phone.own.asked.clear();
                self.own_car(ctx, "");
            }
            NEWS => {
                self.set(ctx, NEWS, v.to_string());
                if v == "On" && !self.phone.own.notes {
                    self.phone.own.notes = true; // (On as it's pressed; what Android said to it comes with the route)
                    self.phone.tell.push("notes"); // (Android's own yes to it)
                }
            }
            "Recently played" | "Albums" => {
                let pick = self.home_rows();
                let is = |n: &str, w: &str| if row == n { v == "On" } else { pick.contains(w) };
                let to = match (is("Albums", "lbums"), is("Recently played", "ongs")) {
                    (true, true) => "Albums and songs",
                    (true, false) => "Albums",
                    (false, true) => "Songs",
                    _ => "None",
                };
                self.set(ctx, "Home", to.to_string());
            }
            "Wheel mode" => (self.panel, self.menu, self.phone.wheel) = (None, None, true), // (over.rs)
            SHADE => self.phone.tell.push("notes"),
            ISLE if v == "Open" => self.phone.tell.push("isle"),
            "Home-screen widget" => self.phone.tell.push("widget"),
            "Start by itself in the car" => self.phone.tell.push("alone"),
            "Android Auto" => self.phone.tell.push("auto"),
            _ => {
                if let Some(r) = ROWS.iter().find(|r| r.0 == row && r.1.contains(&v)) {
                    self.store.set(r.3, if v == r.1[0] && r.0 != ROWS[0].0 && r.0 != ISLE { "" } else { v });
                }
            }
        }
    }

    /// What the sound comes out of, and the car, as Phone.kt says it: { auto, bt, alone, added: what was just connected
    /// — "bt", "wired" or "usb" — or "" }.
    pub(super) fn own_route(&mut self, ctx: &egui::Context, data: &str) {
        let Ok(v) = serde_json::from_str::<Value>(data) else { return };
        let o = &mut self.phone.own;
        (o.isle, o.vivo) = (v["isle"].as_str().unwrap_or("").to_string(), v["vivo"] == true);
        (o.auto, o.alone, o.notes, o.hid, o.bt) = (v["auto"] == true, v["alone"] == true, v["notes"] == true, v["notes"] == false, v["bt"].as_str().unwrap_or("").to_string());
        self.own_car(ctx, v["added"].as_str().unwrap_or(""));
    }

    // (1.6.5's carRoute) in the car, or out of it: Drive mode up, and away again; the paused song carried on
    fn own_car(&mut self, ctx: &egui::Context, added: &str) {
        let cars = self.store.json(CARS).clone();
        let (auto, bt, was) = (self.phone.own.auto, self.phone.own.bt.clone(), self.phone.own.car);
        let on = auto || !bt.is_empty() && cars[&bt] == true;
        self.phone.own.car = on;
        let mut noted = false; // (the note for the road said just now: nothing over it)
        if on != was {
            if on && self.own("In the car") != "Off" && !self.driving() {
                self.drive_open(ctx);
                self.phone.own.drove = true;
                if self.store.get("netherflow.carnote").is_empty() {
                    noted = true;
                    self.store.set("netherflow.carnote", "1"); // (once: Terms § 11)
                    self.toast = Some(("Eyes on the road: use your car's or Android Auto's controls".into(), self.t, self.t + 6.));
                }
            } else if !on && std::mem::take(&mut self.phone.own.drove) {
                self.drive_close(ctx);
            }
        }
        let carried = self.own("Play when connected") != "Off" && (!added.is_empty() || on && !was) && !self.tg_guest() && !self.playing && !self.radio_waiting() && self.pl.current.is_some();
        if carried {
            self.act(ctx, Act::Toggle);
        }
        if !tv() && added == "bt" && !bt.is_empty() && !auto && cars[&bt].is_null() && !self.phone.own.asked.contains(&bt) {
            self.toast = Some((format!("Connected to {bt} | Your car? Settings › Car"), self.t, self.t + 6.));
            self.phone.own.asked.push(bt);
        } else if carried && !noted {
            let on = match added {
                _ if auto => "Android Auto",
                "bt" => &bt,
                "usb" => "USB",
                "" => &bt,
                _ => "the cable",
            };
            self.say(format!("Playing on {on}"));
        }
    }

    /// The line for the lock screen and the widget now; in the car the singer, not a line to read.
    pub(super) fn own_line(&self) -> String {
        if self.own(ROWS[0].0) == "On" && !self.phone.own.car { self.lyrics_line().trim().to_string() } else { String::new() }
    }

    /// How long till that line is the next one: out of sight the app wakes then (android.rs). None: nothing to wake for.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn phone_next_line(&self) -> Option<std::time::Duration> {
        self.lyrics_next_line().filter(|_| self.own(ROWS[0].0) == "On" && !self.phone.own.car)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // each row starts as its first choice (the lock screen's: On, own), and its words are short enough to read at a glance
    #[test]
    fn the_phones_rows() {
        for (n, all, say, key) in ROWS {
            assert!(all.len() > 1 && say.len() < 90 && key.starts_with("netherflow."), "{n}");
        }
        assert_eq!(ROWS.iter().map(|r| r.3).collect::<std::collections::HashSet<_>>().len(), ROWS.len());
    }

    // whatever's kept, the row shows a choice it has
    #[test]
    fn the_islands_row() {
        for (two, kept, cur) in [(true, "On", "Big"), (true, "Big", "Big"), (true, "Small", "Small"), (true, "Off", "Off"), (false, "On", "On"), (false, "Big", "On"), (false, "Small", "On"), (false, "Off", "Off")] {
            let r = isle_row(two, kept);
            assert!(r.1 == cur && r.0.contains(&cur) && r.0.iter().all(|c| ROWS.iter().any(|w| w.0 == ISLE && w.1.contains(c))), "{two} {kept}");
        }
    }

    // only the lines known are kept, each a list of names
    #[test]
    fn only_a_layout_is_kept() {
        assert!(lay_read("no").is_none() && lay_read(r#"{"top":["SEARCH",7]}"#).is_none());
        assert_eq!(lay_read("{}"), Some(Value::Null));
        assert_eq!(lay_read(r#"{"off":["CAST"]}"#), Some(json!({ "off": ["CAST"] })));
    }
}
