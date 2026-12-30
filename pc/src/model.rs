// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// What plays, and what plays after it — the app's own rules (index.html: queue, upNext, shuffle's go round, repeat):
// the queue is the list a song was picked from; Next and Previous walk it, and a song's end starts the next. Songs
// added by hand ("Play next", "Add to queue") wait in up_next and play first; the list carries on after them. Shuffle:
// the whole list in a random order, every song once (a go round), the song playing first — kept across restarts — but
// a podcast's episodes, a book's chapters and a concert's songs always in their order. Repeat: off, all, one.
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Where its sound is: a file's path, or an address.
    pub src: String,
    pub dur: f64,
    /// Its cover's address (the catalogue's, any size asked of it: see search::art_url), where it has one.
    pub art: String,
    /// Found on YouTube or YouTube Music: that very upload.
    pub yt: String,
    /// The catalogue's 30-second preview, and its artist there.
    pub preview: String,
    pub artist_id: u64,
    /// The catalogue's genre for it ("Bollywood", "K-Pop": the language its uploads are told by).
    pub genre: String,
    /// A podcast's episode, an audiobook's chapter, a concert's song: its sound's address (the page's epUrl: shows.rs).
    pub ep: String,
    /// What an episode is about, as its feed says (the page's epAbout: the player's stage shows it — lyrics/ep.rs).
    pub about: String,
    /// Its number on its album, and the album's disc (0: not known — the page's trackNumber, discNumber): an album's
    /// next track is joined with no gap (radio.rs).
    pub no: u32,
    pub disc: u32,
    /// A concert's song the Internet Archive keeps for streaming only (the page's epNoSave): never saved here (saved.rs).
    pub no_save: bool,
    /// What the page keeps of a song that this app doesn't read (library.rs's EXTRA: its release date, kind, upload's
    /// title, an episode's show, book and live), kept as it came and written back, so none of it is lost here.
    pub extra: serde_json::Map<String, Value>,
    /// A YouTube lyric video or visualizer (search ranks it after the original): never saved.
    pub lyric: bool,
    /// What a search says of it, for whose its name is (search.rs: owners); never saved. The month it came out (its year
    /// × 12, and the month), and how often it's played on YouTube Music (search::plays); 0: not said.
    pub out: u16,
    pub plays: u16,
}

// (a song by all that's said of it, its length by its bits: a list's number tells whether anything in it has changed)
impl std::hash::Hash for Track {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        let Self { id, title, artist, album, src, dur, art, yt, preview, artist_id, genre, ep, about, no, disc, no_save, extra, lyric, out: _, plays: _ } = self; // (the last two: a search's own)
        (id, title, artist, album, src, art, yt, preview, genre, ep, about).hash(h);
        (dur.to_bits(), artist_id, no, disc, no_save, extra, lyric).hash(h);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Repeat {
    Off,
    All,
    One,
}

impl Repeat {
    pub fn name(self) -> &'static str {
        ["off", "all", "one"][self as usize]
    }
    pub fn from(s: &str) -> Self {
        match s {
            "all" => Repeat::All,
            "one" => Repeat::One,
            _ => Repeat::Off,
        }
    }
    pub fn next(self) -> Self {
        [Repeat::All, Repeat::One, Repeat::Off][self as usize]
    }
}

pub struct Player {
    pub current: Option<Track>,
    pub queue: Vec<Track>,
    pub qi: usize,
    pub lists: u64, // (how many lists were played: another one, were its songs the same — radio.rs)
    pub up_next: Vec<Track>,
    pub from_up_next: bool,
    pub repeat: Repeat,
    pub shuffle: bool,
    heard: HashSet<String>,
    trail: Vec<Track>,
    order: Vec<String>,
    round: Vec<String>, // (the next go round, drawn ahead: Repeat all, a shuffled list's last song playing — round_next)
    drawn: u64,         // (what the order was last drawn for: mark)
    rng: u64,
}

impl Player {
    pub fn new(seed: u64) -> Self {
        Self { current: None, queue: Vec::new(), qi: 0, lists: 0, up_next: Vec::new(), from_up_next: false, repeat: Repeat::Off, shuffle: false, heard: HashSet::new(), trail: Vec::new(), order: Vec::new(), round: Vec::new(), drawn: 0, rng: seed | 1 }
    }

    fn rand(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % n.max(1) as u64) as usize
    }

    // a song becomes the one playing (its place already set by whoever took it from the queue — a song can be in a list
    // twice, and found by its id alone the second would send the list back to the first, round and round)
    fn start(&mut self, t: Track, via_up_next: bool) -> Track {
        self.from_up_next = via_up_next;
        if !via_up_next && self.queue.get(self.qi).is_none_or(|x| x.id != t.id) {
            if let Some(i) = self.queue.iter().position(|x| x.id == t.id) {
                self.qi = i;
            }
        }
        if self.shuffle {
            self.heard.insert(t.id.clone());
            self.trail.push(t.clone());
        }
        self.current = Some(t.clone());
        t
    }

    /// A list played from one of its songs: from that song to the list's end, then the songs above it — the whole list.
    /// Shuffled: as it is, a new go round from that song (episodes: never shuffled).
    pub fn play_list(&mut self, list: &[Track], i: usize) -> Option<Track> {
        let t = list.get(i)?.clone();
        self.lists += 1;
        let shuffled = self.shuffle && t.ep.is_empty();
        let ids: HashSet<&str> = list.iter().filter(|_| shuffled).map(|l| l.id.as_str()).collect(); // (asked of a shuffled one only)
        let same = self.queue.len() == list.len() && self.queue.iter().all(|q| ids.contains(q.id.as_str()));
        self.queue = if shuffled || i == 0 { list.to_vec() } else { [&list[i..], &list[..i]].concat() };
        self.qi = if shuffled { i } else { 0 };
        if shuffled && !same {
            self.heard.clear();
            self.trail.clear();
            self.order.clear();
            self.round.clear();
        }
        Some(self.start(t, false))
    }

    /// A song of the queue as it stands (the queue panel's rows), played.
    pub fn play_at(&mut self, i: usize) -> Option<Track> {
        let t = self.queue.get(i)?.clone();
        self.qi = i;
        Some(self.start(t, false))
    }

    /// The list's song that's playing — one added by hand playing: the one it stands after.
    pub fn listed(&self) -> Option<&Track> {
        if self.from_up_next { self.queue.get(self.qi) } else { self.current.as_ref() }
    }

    /// Shuffle, as it is for the list: on, unless it's a podcast's episodes, a book's chapters or a concert's songs —
    /// those play in their order, Shuffle on or not (index.html: shuffling).
    pub fn shuffling(&self) -> bool {
        self.shuffle && self.listed().is_none_or(|c| c.ep.is_empty())
    }

    /// This go round as it's kept on the device (index.html: shufround), so a restart carries it on: the list's first
    /// song (which list it is), the songs heard, and the order of the rest — 5,000 of each at most. Null: not shuffling.
    pub fn round(&self) -> Value {
        match self.queue.first().filter(|_| self.shuffling()) {
            Some(f) => json!({ "key": f.id, "heard": self.heard.iter().take(5000).collect::<Vec<_>>(), "order": self.order.iter().take(5000).collect::<Vec<_>>() }),
            None => Value::Null,
        }
    }

    /// The queue, and the go round as it stands, each as a number, nothing made of them: the same numbers, the same to
    /// keep (newest.rs).
    // (what's heard only grows, but for a song or an order changing with it)
    pub fn print(&self) -> (u64, u64) {
        use eframe::egui::util::hash;
        (hash(&self.queue), hash((self.shuffling(), self.heard.len(), &self.order, self.current.as_ref().map(|c| &c.id))))
    }

    /// A go round kept (round), taken up again if it's this list's: the songs heard in it aren't heard again till it's over.
    pub fn round_back(&mut self, k: &Value) {
        if !self.shuffling() || self.queue.first().map(|f| f.id.as_str()) != k["key"].as_str() {
            return;
        }
        let ids = |v: &Value| v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
        self.heard.extend(ids(&k["heard"]));
        self.order = ids(&k["order"]);
    }

    /// The rest of this go round, in the order it plays: its first `n` (how many there are: round_left).
    pub fn shuffle_order(&mut self, n: usize) -> Vec<Track> {
        self.draw();
        let at = self.places();
        self.order.iter().take(n).filter_map(|id| at.get(id.as_str()).map(|&i| self.queue[i].clone())).collect()
    }

    /// How many songs this go round has left, as shuffle_order last had it.
    pub fn round_left(&self) -> usize {
        self.order.len()
    }

    /// The last of the songs still to come, back to the first that isn't one of `of`: their places in the queue, in the
    /// order they play (shuffled: as shuffle_order last had it).
    pub fn last_to_come(&self, of: impl Fn(&str) -> bool) -> Vec<usize> {
        let mut l: Vec<usize> = if self.shuffling() {
            self.order.iter().rev().take_while(|id| of(id)).filter_map(|id| self.queue.iter().position(|t| &t.id == id)).collect()
        } else {
            (self.qi + 1..self.queue.len()).rev().take_while(|&i| of(&self.queue[i].id)).collect()
        };
        l.reverse();
        l
    }

    /// The next song of this go round alone.
    pub fn shuffle_next(&mut self) -> Option<Track> {
        self.draw();
        let id = self.order.first()?;
        self.queue.iter().find(|t| &t.id == id).cloned()
    }

    // each song's place in the queue, by its id: its first, where it's there twice
    fn places(&self) -> HashMap<&str, usize> {
        self.queue.iter().enumerate().rev().map(|(i, t)| (t.id.as_str(), i)).collect()
    }

    // the go round's order brought up to the queue as it stands: the songs gone or heard out of it, the new ones drawn in —
    // gone through only when something changed since (asked every frame as a mix is near, and in Drive mode)
    fn draw(&mut self) {
        if self.drawn == self.mark() {
            return;
        }
        let cur = self.current.as_ref().map(|t| t.id.clone());
        let mut had = HashSet::new();
        let (queue, heard) = (&self.queue, &self.heard);
        let here: HashSet<&str> = queue.iter().map(|t| t.id.as_str()).collect();
        self.order.retain(|id| here.contains(id.as_str()) && !heard.contains(id) && Some(id) != cur.as_ref() && had.insert(id.clone()));
        let add: Vec<String> = queue.iter().map(|t| t.id.clone()).filter(|id| !heard.contains(id) && Some(id) != cur.as_ref() && had.insert(id.clone())).collect(); // (a song there twice: once)
        if add.len() > self.order.len() {
            // (a new go round, or mostly new songs: all shuffled at once — Fisher–Yates)
            let mut all: Vec<String> = self.order.drain(..).chain(add).collect();
            for i in (1..all.len()).rev() {
                let j = self.rand(i + 1);
                all.swap(i, j);
            }
            self.order = all;
        } else {
            for id in add {
                let at = self.rand(self.order.len() + 1);
                self.order.insert(at, id);
            }
        }
        self.drawn = self.mark();
    }

    // what the order goes by, as it stands: the list's songs, how many are heard, the one playing, the order itself
    fn mark(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.queue.iter().for_each(|t| t.id.hash(&mut h));
        (self.queue.len(), self.heard.len(), self.order.len(), self.order.first(), self.current.as_ref().map(|c| &c.id)).hash(&mut h);
        h.finish()
    }

    /// The next go round's first song (Repeat all, a shuffled list's last song playing), drawn ahead so it can be
    /// readied: the one next() gives when this go round ends.
    pub fn round_next(&mut self) -> Option<Track> {
        if !self.round.iter().any(|id| self.queue.iter().any(|t| &t.id == id)) {
            let (order, heard) = (std::mem::take(&mut self.order), std::mem::take(&mut self.heard));
            self.draw();
            self.round = std::mem::replace(&mut self.order, order);
            self.heard = heard;
        }
        self.round.iter().find_map(|id| self.queue.iter().find(|t| &t.id == id).cloned())
    }

    /// Whether anything plays after this song — asked every frame: shuffling, a yes at the first song not heard yet (the
    /// go round's order isn't made for it).
    pub fn has_next(&self) -> bool {
        !self.up_next.is_empty() || self.to_come().next().is_some() || (self.repeat == Repeat::All && !self.queue.is_empty())
    }

    /// The list's songs still to come (those added by hand aside), by their places in the queue: after the song playing —
    /// shuffling, the ones this go round hasn't had.
    pub fn to_come(&self) -> impl Iterator<Item = usize> + '_ {
        let (cur, shuffled) = (self.current.as_ref().map(|c| c.id.as_str()), self.shuffling());
        let from = if shuffled { 0 } else if cur.is_some() { self.qi + 1 } else { self.queue.len() };
        (from..self.queue.len()).filter(move |&i| !shuffled || Some(self.queue[i].id.as_str()) != cur && !self.heard.contains(&self.queue[i].id))
    }

    /// The song that plays next, made the one playing (none: the list has run out).
    pub fn next(&mut self) -> Option<Track> {
        if !self.up_next.is_empty() {
            let t = self.up_next.remove(0);
            return Some(self.start(t, true));
        }
        if self.shuffling() {
            let mut n = self.shuffle_next();
            if n.is_none() && self.repeat == Repeat::All {
                self.heard.clear();
                self.order = std::mem::take(&mut self.round); // (the round drawn ahead, if it was: its first song the one Smooth mix readied)
                n = self.shuffle_next().or_else(|| self.queue.first().cloned()); // (a list of one song: it again)
            }
            return n.map(|t| self.start(t, false));
        }
        let i = if self.current.is_some() && self.qi + 1 < self.queue.len() {
            self.qi + 1
        } else if self.repeat == Repeat::All && !self.queue.is_empty() {
            0
        } else {
            return None;
        };
        let t = self.queue[i].clone();
        self.qi = i;
        Some(self.start(t, false))
    }

    /// Previous: the song before, made the one playing — or none, for "this song from its start" (it's past 3 s, or
    /// there's none before). From a song added by hand, back is the list's song that played before it; shuffling, the
    /// one heard before.
    pub fn prev(&mut self, t: f64) -> Option<Track> {
        if self.shuffling() && t <= 3. && self.trail.len() > 1 {
            self.draw(); // (whole, so the one left comes right after)
            let (was, back) = (self.trail.pop().unwrap(), self.trail.pop().unwrap());
            self.heard.remove(&back.id);
            self.heard.remove(&was.id);
            self.order.insert(0, was.id);
            // (one added by hand: it stands after the list's song heard before it)
            let at = |t: &Track| self.queue.iter().position(|q| q.id == t.id);
            let (hand, i) = (at(&back).is_none(), self.trail.iter().rev().find_map(at));
            self.qi = i.filter(|_| hand).unwrap_or(self.qi);
            return Some(self.start(back, hand));
        }
        let at = if self.from_up_next { Some(self.qi) } else { self.qi.checked_sub(1) };
        let back = at.and_then(|i| self.queue.get(i)).cloned();
        if t > 3. {
            return None;
        }
        if back.is_some() && self.shuffling() {
            // (what was heard before isn't known — Shuffle just pressed, the app just opened —: the one left still comes)
            self.draw();
            if let Some(was) = self.trail.pop() {
                self.heard.remove(&was.id);
                self.order.insert(0, was.id);
            }
        }
        self.qi = at.filter(|_| back.is_some()).unwrap_or(self.qi);
        back.map(|b| self.start(b, false))
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        self.order.clear();
        self.round.clear();
        self.heard.clear();
        self.trail.clear();
        if let Some(c) = self.current.clone() {
            if on {
                // (from the song playing, a go round the rest; one added by hand: the list's song is the one before it)
                self.trail.extend(self.listed().filter(|t| t.id != c.id).cloned());
                self.trail.push(c);
                self.heard.extend(self.trail.iter().map(|t| t.id.clone()));
            } else if let Some(i) = self.stands().filter(|&i| i > 0) {
                // (off: the list in its order from the song playing, then the ones above it)
                self.queue.rotate_left(i);
                self.qi = 0;
            }
        }
    }

    // the place of the list's song that's playing (listed); none in a list of episodes only: it never was shuffled (play_list)
    fn stands(&self) -> Option<usize> {
        let l = self.listed().filter(|_| self.queue.iter().any(|t| t.ep.is_empty()))?;
        std::iter::once(self.qi).chain(0..self.queue.len()).find(|&i| self.queue.get(i).is_some_and(|t| t.id == l.id))
    }

    /// Shuffle on or off in a list that only goes on (Autoplay's, radio.rs): what's played of it stays played.
    pub fn shuffle_onward(&mut self, on: bool) {
        if !on {
            // (what's played stands before the song playing now, what's still to come after it, each in its order)
            let next: HashSet<usize> = self.to_come().collect();
            let mut l: Vec<(usize, Track)> = std::mem::take(&mut self.queue).into_iter().enumerate().collect();
            l.sort_by_key(|x| if x.0 == self.qi { 1 } else { 2 * next.contains(&x.0) as usize });
            self.qi = l.iter().position(|x| x.0 == self.qi).unwrap_or(0);
            self.queue = l.into_iter().map(|x| x.1).collect();
        }
        let (qi, turned) = (self.qi, self.stands().unwrap_or(0));
        self.set_shuffle(on);
        if on {
            self.heard.extend(self.queue.iter().take(qi + self.from_up_next as usize).map(|t| t.id.clone())); // (one added by hand plays: the song before it too)
        } else {
            self.queue.rotate_right(turned); // (as it was, not begun with the song playing)
            self.qi = qi;
        }
    }

    /// "Play next" (first) or "Add to queue": none playing, it just plays.
    pub fn enqueue(&mut self, t: Track, first: bool) -> Option<Track> {
        if self.current.is_none() {
            return self.play_list(&[t], 0);
        }
        self.up_next.retain(|x| x.id != t.id);
        if first {
            self.up_next.insert(0, t);
        } else {
            self.up_next.push(t);
        }
        None
    }

    /// What was added by hand, back as the app starts: the one that was playing, and those still to come.
    pub fn added_back(&mut self, on: Option<Track>, up: Vec<Track>) {
        self.up_next = up;
        if let Some(t) = on {
            self.start(t, true);
        }
    }

    /// The next song saved on this device as the list plays — shuffled, or in its order and round to the songs above it
    /// with Repeat all — never the one playing: what plays with no internet (index.html: savedAhead). Its place in the
    /// queue.
    pub fn saved_ahead(&mut self, saved: impl Fn(&Track) -> bool) -> Option<usize> {
        let cur = self.current.as_ref().map(|c| c.id.clone());
        let fits = |t: &Track| saved(t) && Some(&t.id) != cur.as_ref();
        if self.shuffling() {
            let id = self.shuffle_order(usize::MAX).into_iter().find(|t| fits(t))?.id;
            return self.queue.iter().position(|t| t.id == id);
        }
        let (n, back) = (self.queue.len(), if self.repeat == Repeat::All { self.qi.min(self.queue.len()) } else { 0 });
        ((self.qi + 1).min(n)..n).chain(0..back).find(|&i| fits(&self.queue[i]))
    }

    /// What the queue panel lists under "Next from the list": the queue after the song playing.
    pub fn rest(&self) -> &[Track] {
        if self.current.is_none() || self.queue.is_empty() {
            return &[];
        }
        &self.queue[(self.qi + 1).min(self.queue.len())..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list(n: usize) -> Vec<Track> {
        (0..n).map(|i| Track { id: i.to_string(), title: format!("Song {i}"), ..Default::default() }).collect()
    }

    // Shuffle pressed in a list that only goes on (Autoplay's): what's played of it never comes again, on or off
    #[test]
    fn a_list_that_only_goes_on() {
        let mut p = Player::new(7);
        p.play_list(&list(6), 0);
        p.next();
        p.next();
        assert_eq!((p.qi, p.lists, p.to_come().collect::<Vec<_>>()), (2, 1, vec![3, 4, 5]));
        p.shuffle_onward(true);
        assert_eq!(p.to_come().collect::<Vec<_>>(), [3, 4, 5]);
        let one = p.next().unwrap().id.parse::<usize>().unwrap();
        assert!(one > 2 && p.to_come().count() == 2 && p.has_next());
        p.shuffle_onward(false);
        let rest: String = (3..6).filter(|&i| i != one).map(|i| i.to_string()).collect(); // (one it passed over still comes)
        assert_eq!((p.queue.iter().map(|t| t.id.as_str()).collect::<String>(), p.qi), (format!("012{one}{rest}"), 3));
        assert_eq!(ids(&mut p, 9).concat(), rest);
        assert!(!p.has_next() && p.to_come().next().is_none());
        // (turned on as one added by hand plays: the list's song before it has been, too)
        let mut p = Player::new(7);
        p.play_list(&list(4), 0);
        p.next();
        p.enqueue(Track { id: "x".into(), ..Default::default() }, true);
        assert_eq!(p.next().unwrap().id, "x");
        p.shuffle_onward(true);
        assert_eq!(p.to_come().collect::<Vec<_>>(), [2, 3]);
    }

    // Next, Previous, one added by hand and Shuffle pressed in any order: a song of the list never played is always still to
    // come, and Previous then Next is back at the song left
    #[test]
    fn no_song_of_a_list_that_only_goes_on_is_lost() {
        for seed in 1..400 {
            let mut p = Player::new(seed);
            let mut rng = Player::new(seed * 7919 + 1);
            let own = seed % 2 == 0; // (the listener's own list: Shuffle pressed begins it anew from the song playing)
            p.play_list(&list(9), rng.rand(if own { 9 } else { 1 }));
            let (mut had, mut log) = (HashSet::from([p.current.as_ref().unwrap().id.clone()]), String::new());
            let mut left = HashSet::new(); // (left by Previous: these come again)
            for step in 0..60 {
                match rng.rand(6) {
                    0 | 1 => drop(p.next()),
                    2 => {
                        let was = p.current.clone().unwrap().id;
                        if p.prev(0.).is_some() {
                            left.insert(was.clone());
                            had.insert(p.current.as_ref().unwrap().id.clone());
                            if p.up_next.is_empty() && p.queue.iter().any(|t| t.id == was) && rng.rand(2) == 0 {
                                assert_eq!(p.next().unwrap().id, was, "seed {seed}, {log}: Previous, then Next");
                            }
                        }
                    }
                    3 if own => {
                        p.set_shuffle(!p.shuffle);
                        had = p.listed().into_iter().map(|t| t.id.clone()).collect();
                    }
                    3 => p.shuffle_onward(!p.shuffle),
                    4 => drop(p.enqueue(Track { id: format!("x{step}"), ..Default::default() }, true)),
                    _ => p.queue.push(Track { id: format!("a{step}"), ..Default::default() }), // (Autoplay's next, at the end)
                }
                log += &format!("{}{} ", p.current.as_ref().unwrap().id, if p.shuffle { "s" } else { "" });
                had.insert(p.current.as_ref().unwrap().id.clone());
                let to: HashSet<&str> = p.to_come().map(|i| p.queue[i].id.as_str()).collect();
                let lost: Vec<&str> = p.queue.iter().map(|t| t.id.as_str()).filter(|id| !had.contains(*id) && !to.contains(id)).collect();
                assert!(lost.is_empty(), "seed {seed}, {log}: {lost:?} never comes");
                let again: Vec<&&str> = to.iter().filter(|id| !own && had.contains(**id) && !left.contains(**id)).collect();
                assert!(again.is_empty(), "seed {seed}, {log}: {again:?} played already, and to come again");
                assert!(p.to_come().all(|i| Some(&p.queue[i].id) != p.listed().map(|t| &t.id)), "seed {seed}, {log}: the song just heard comes again");
                assert!(p.queue.get(p.qi).is_some_and(|t| had.contains(&t.id)), "seed {seed}, {log}: it stands at a song not played yet");
            }
        }
    }

    // one added by hand: what comes after it goes by the list it stands in
    #[test]
    fn one_added_by_hand_leaves_the_list_as_it_is() {
        let ep = |id: &str| Track { id: id.into(), ep: format!("https://pods.example/{id}.mp3"), ..Default::default() };
        let mut p = Player::new(9);
        p.set_shuffle(true);
        p.play_list(&["a", "b", "c", "d"].map(ep), 1);
        p.enqueue(list(1).remove(0), true);
        assert_eq!(ids(&mut p, 9), ["0", "c", "d", "a"], "a song in a book: its next chapter after it");
        p.play_list(&list(12), 0);
        p.next();
        p.enqueue(ep("e"), true);
        assert_eq!(p.next().unwrap().id, "e");
        assert!(p.shuffling() && !p.round().is_null());
        let mut rest = ids(&mut p, 20);
        rest.sort();
        rest.dedup();
        assert_eq!(rest.len(), 10, "an episode in a shuffled list: every other song once after it");
        // (Previous onto it: it stands after the list's song before it, and the one left comes again)
        p.play_list(&list(12).into_iter().map(|t| Track { id: format!("b{}", t.id), ..t }).collect::<Vec<_>>(), 0);
        let one = p.next().unwrap().id;
        p.enqueue(ep("e"), true);
        p.next();
        let two = p.next().unwrap().id;
        assert_eq!(p.prev(0.).unwrap().id, "e");
        assert!(p.from_up_next && p.queue[p.qi].id == one && p.to_come().any(|i| p.queue[i].id == two));
    }

    // Autoplay's songs listed as its own: those after the last of the list's
    #[test]
    fn the_last_songs_to_come() {
        let mut p = Player::new(4);
        p.play_list(&list(7), 0);
        let of = |id: &str| ["2", "5", "6"].contains(&id);
        assert_eq!((p.last_to_come(of), p.last_to_come(|_| true).len(), p.last_to_come(|_| false).len()), (vec![5, 6], 6, 0));
        p.set_shuffle(true);
        let order: Vec<String> = p.shuffle_order(9).into_iter().map(|t| t.id).collect();
        let last: Vec<String> = p.last_to_come(of).into_iter().map(|i| p.queue[i].id.clone()).collect();
        assert!(order.ends_with(&last) && last.iter().all(|id| of(id)) && order.iter().rev().nth(last.len()).is_some_and(|id| !of(id)), "{order:?} {last:?}");
    }

    fn ids(p: &mut Player, n: usize) -> Vec<String> {
        (0..n).filter_map(|_| p.next().map(|t| t.id)).collect()
    }

    #[test]
    fn a_list_from_a_song_in_it_plays_the_whole_list() {
        let mut p = Player::new(7);
        assert_eq!(p.play_list(&list(4), 2).unwrap().id, "2");
        assert_eq!(ids(&mut p, 9), ["3", "0", "1"]);
        assert!(!p.has_next());
        p.repeat = Repeat::All;
        assert_eq!(p.next().unwrap().id, "2");
    }

    // a song that's in a list twice (an imported playlist keeps both): the list goes on past the second, back through it,
    // and a press on the second plays from there
    #[test]
    fn a_song_twice_in_a_list_plays_twice() {
        let twice: Vec<Track> = ["a", "b", "a", "c"].iter().map(|id| Track { id: id.to_string(), ..Default::default() }).collect();
        let mut p = Player::new(7);
        p.play_list(&twice, 0);
        assert_eq!(ids(&mut p, 9), ["b", "a", "c"]);
        let back: Vec<String> = (0..9).filter_map(|_| p.prev(0.).map(|t| t.id)).collect();
        assert_eq!(back, ["a", "b", "a"]);
        p.play_at(2);
        assert_eq!(ids(&mut p, 9), ["c"]);
        // (Shuffle off at the second: on from there, then the ones above it)
        p.set_shuffle(true);
        p.play_list(&twice, 2);
        p.set_shuffle(false);
        assert_eq!(ids(&mut p, 9), ["c", "a", "b"]);
    }

    #[test]
    fn added_by_hand_plays_first_and_back_goes_to_the_list() {
        let mut p = Player::new(7);
        p.play_list(&list(3), 0);
        p.next();
        p.enqueue(Track { id: "x".into(), ..Default::default() }, true);
        assert_eq!(p.next().unwrap().id, "x");
        assert_eq!(p.prev(0.).unwrap().id, "1");
        assert_eq!(p.next().unwrap().id, "2");
        assert_eq!(p.prev(10.), None);
        assert_eq!(p.prev(1.).unwrap().id, "1");
    }

    #[test]
    fn shuffle_plays_every_song_once() {
        let mut p = Player::new(99);
        p.set_shuffle(true);
        p.play_list(&list(20), 5);
        let mut got = ids(&mut p, 40);
        assert_eq!(got.len(), 19);
        got.push("5".into());
        got.sort();
        got.dedup();
        assert_eq!(got.len(), 20);
        p.repeat = Repeat::All;
        let ahead = p.round_next().unwrap().id; // (drawn ahead for Smooth mix: the one the next go round starts with)
        assert_eq!(p.next().unwrap().id, ahead); // (all heard: Repeat all starts another go round)
        // (a list of thousands: what's next known at once, however often it's asked — going through the list for each of
        // its songs took a minute here —; to its last song)
        let mut p = Player::new(99);
        p.set_shuffle(true);
        p.play_list(&list(20000), 5);
        let t0 = std::time::Instant::now();
        for _ in 0..10 {
            assert!(p.has_next() && p.shuffle_order(10).len() == 10 && p.round_left() == 19999);
        }
        assert!(t0.elapsed().as_secs() < 20, "{:?}", t0.elapsed());
        p.heard = (0..20000).map(|i| i.to_string()).collect();
        assert!(!p.has_next() && p.shuffle_order(10).is_empty() && p.round_left() == 0);
    }

    // asked every frame, so never by making the go round's order: the answer the order gives, at every step of it; and
    // what's kept is made again only when the list or what's heard of it has changed (print)
    #[test]
    fn shuffled_whats_next_without_the_order() {
        let print = Player::print;
        let twice = [list(30), list(5)].concat(); // (five of them there twice)
        let mut p = Player::new(3);
        p.set_shuffle(true);
        p.play_list(&twice, 2);
        for left in (0..30).rev() {
            let order = p.shuffle_order(usize::MAX);
            assert_eq!((order.len(), p.has_next(), p.shuffle_next()), (left, left > 0, order.first().cloned()));
            let was = print(&p);
            assert_eq!(print(&p), was);
            assert_eq!(p.next(), order.first().cloned());
            assert!(left == 0 || print(&p) != was);
        }
        let was = print(&p);
        p.queue[7].yt = "found".into();
        assert!(print(&p).0 != was.0 && print(&p).1 == was.1, "the list's number alone");
        // (the order stands till something changes: a song put in is drawn in, the next one taken out isn't next)
        p.play_list(&list(9), 0);
        p.queue.push(Track { id: "new".into(), ..Default::default() });
        assert!(p.shuffle_order(99).iter().any(|t| t.id == "new"));
        let next = p.shuffle_next().unwrap().id;
        p.queue.retain(|t| t.id != next);
        assert!(p.shuffle_next().is_some_and(|t| t.id != next));
    }

    // how long a frame's question takes (cargo test --release -- --ignored whats_next_ms --nocapture)
    #[test]
    #[ignore]
    fn whats_next_ms() {
        for n in [200, 1000, 3000, 5000, 10000] {
            let mut p = Player::new(3);
            p.set_shuffle(true);
            p.play_list(&list(n), 0);
            p.shuffle_order(usize::MAX);
            let ms = |f: &mut dyn FnMut()| {
                let t = std::time::Instant::now();
                (0..20).for_each(|_| f());
                t.elapsed().as_secs_f64() * 50.
            };
            let (a, b, c) = (ms(&mut || assert!(p.has_next())), ms(&mut || drop(p.shuffle_next())), ms(&mut || drop(p.shuffle_order(usize::MAX))));
            let anew = ms(&mut || {
                p.drawn = 0;
                drop(p.shuffle_next())
            });
            println!("{n} songs: has_next {a:.4} ms, the next song {b:.3} ms (the round gone through anew {anew:.3}), the whole order {c:.3} ms");
        }
    }

    // a podcast's episodes (a book's chapters) with Shuffle on: in their order, as with it off — Next, Previous, and
    // what plays after the last
    #[test]
    fn episodes_keep_their_order_with_shuffle_on() {
        let eps: Vec<Track> = list(5).into_iter().map(|t| Track { ep: format!("https://pods.example/{}.mp3", t.id), ..t }).collect();
        let mut p = Player::new(99);
        p.set_shuffle(true);
        assert_eq!(p.play_list(&eps, 1).unwrap().id, "1");
        assert!(!p.shuffling() && p.shuffle);
        assert_eq!(ids(&mut p, 2), ["2", "3"]);
        // (Shuffle off and on again: the chapters stay as they are, a song added by hand playing among them too)
        p.set_shuffle(false);
        p.set_shuffle(true);
        p.enqueue(Track { id: "x".into(), ..Default::default() }, true);
        assert_eq!(p.next().unwrap().id, "x");
        p.set_shuffle(false);
        assert_eq!(p.prev(0.).unwrap().id, "3");
        assert_eq!(p.prev(0.).unwrap().id, "2");
        assert_eq!(ids(&mut p, 9), ["3", "4", "0"]);
        assert!(!p.has_next());
        // (a song list after it: shuffled again)
        p.set_shuffle(true);
        p.play_list(&list(20), 0);
        assert!(p.shuffling());
        assert_ne!(ids(&mut p, 19), list(20)[1..].iter().map(|t| t.id.clone()).collect::<Vec<_>>());
    }

    // offline, the next song saved here as the list plays: further on, round to the top only with Repeat all, never the
    // one playing; shuffled, the first saved one of the rest of the go round
    #[test]
    fn offline_the_next_saved_song() {
        let mut p = Player::new(7);
        p.play_list(&list(6), 0);
        p.next();
        p.next();
        let (later, before) = (|t: &Track| t.id == "1" || t.id == "4", |t: &Track| t.id == "1");
        assert_eq!(p.saved_ahead(later), Some(4));
        assert_eq!(p.saved_ahead(before), None);
        assert_eq!(p.saved_ahead(|t: &Track| t.id == "2"), None);
        p.repeat = Repeat::All;
        assert_eq!(p.saved_ahead(before), Some(1));
        p.set_shuffle(true);
        let first = p.shuffle_order(9).into_iter().find(|t| later(t) || t.id == "5").map(|t| t.id);
        assert_eq!(p.saved_ahead(|t: &Track| later(t) || t.id == "5").map(|i| p.queue[i].id.clone()), first);
    }

    // shuffled, a go round carries on after a restart (main.rs keeps it, and takes it up again with the list): the songs
    // heard before it aren't heard again in it
    #[test]
    fn a_go_round_carries_on_after_a_restart() {
        let mut p = Player::new(5);
        p.set_shuffle(true);
        p.play_list(&list(10), 0);
        let mut heard = ids(&mut p, 3);
        heard.push("0".into());
        let (kept, queue, at) = (p.round(), p.queue.clone(), p.qi);
        let mut q = Player::new(6);
        q.shuffle = true;
        q.play_list(&queue, queue.iter().position(|t| Some(&t.id) == p.current.as_ref().map(|c| &c.id)).unwrap_or(at));
        q.round_back(&kept);
        let rest = ids(&mut q, 20);
        assert_eq!(rest.len(), 6, "{rest:?}");
        assert!(rest.iter().all(|id| !heard.contains(id)), "{rest:?} after {heard:?}");
        // (another list's: a go round of its own)
        let other: Vec<Track> = list(12).into_iter().map(|t| Track { id: format!("b{}", t.id), ..t }).collect();
        let mut r = Player::new(6);
        r.shuffle = true;
        r.play_list(&other, 0);
        r.round_back(&kept);
        assert_eq!(ids(&mut r, 20).len(), 11);
    }
}
