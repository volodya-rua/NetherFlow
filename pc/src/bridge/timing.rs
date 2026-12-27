// A measuring tool, not a test of the app: the list reader run on real public links, each request counted, timed and
// its raw answer kept. Asks one at a time, a second apart (YouTube three, inside a budget), so the times it prints are
// one-at-a-time times. NF_LINKS="label|url label|url" NF_OUT=<dir> NF_YT_MAX=<n> NF_YT_LOG=<file>
//   cargo test --release --offline import_timing -- --ignored --nocapture
use super::*;
use std::io::Write;

#[test]
#[ignore]
fn import_timing() {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let out = env("NF_OUT");
    let yt_max: usize = env("NF_YT_MAX").parse().unwrap_or(0);
    let yt_used = AtomicUsize::new(0);
    let stopped = std::sync::atomic::AtomicBool::new(false);
    for item in env("NF_LINKS").split_whitespace() {
        let (label, link) = item.split_once('|').unwrap();
        // (last end of a request, the step it's in, (step, secs, bytes, url) of each)
        let state: Mutex<(Option<Instant>, usize, Vec<(usize, f64, usize, String)>)> = Mutex::new((None, 0, Vec::new()));
        let ask = |url: &str, headers: &[(&str, &str)], body: Option<&str>| -> Result<String, String> {
            let mut s = state.lock().unwrap();
            // (NF_REPLAY: a folder of answers saved by a run before, given back in their order; nothing asked)
            if let Ok(dir) = std::env::var("NF_REPLAY") {
                let (step, n) = (s.1, s.2.len());
                let text = std::fs::read_to_string(format!("{dir}/{label}.{n:02}.raw")).map_err(|e| e.to_string());
                s.2.push((step, 0., text.as_ref().map_or(0, String::len), url.to_string()));
                return text;
            }
            let yt = url.contains("youtube.com/");
            if yt {
                if stopped.load(Relaxed) || yt_used.load(Relaxed) >= yt_max {
                    return Err("tool: YouTube budget spent".into());
                }
                yt_used.fetch_add(1, Relaxed);
                let mut f = std::fs::OpenOptions::new().append(true).create(true).open(env("NF_YT_LOG")).unwrap();
                writeln!(f, "{} import test: {label} browse", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()).unwrap();
            }
            if let Some(last) = s.0 {
                let gap = Duration::from_secs(if yt { 3 } else { 1 });
                std::thread::sleep(gap.saturating_sub(last.elapsed()));
            }
            let t = Instant::now();
            let r = net::long(url, headers, body);
            let took = t.elapsed().as_secs_f64();
            s.0 = Some(Instant::now());
            let (step, n) = (s.1, s.2.len());
            let text = r.as_deref().unwrap_or("");
            if yt && (net::is_limited(text) || r.is_err()) {
                stopped.store(true, Relaxed);
            }
            let _ = std::fs::write(format!("{out}/{label}.{n:02}.raw"), text);
            println!("   req {n} step {step} {took:.2}s {} B {} {}", text.len(), &url[..url.len().min(110)], r.as_ref().err().map_or("", |e| e.as_str()));
            s.2.push((step, took, text.len(), url.to_string()));
            r
        };
        let nap = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
        let (query, kept): (Mutex<String>, Kept) = Default::default();
        let get = |u: &str, h: &[(&str, &str)]| ask(u, h, None);
        let post = |u: &str, b: &str, h: &[(&str, &str)]| ask(u, h, Some(b));
        let engine = Engine { get: &get, post: &post, nap: &nap, query: &query, kept: &kept };
        println!("== {label} {link}");
        // (as the app asks: its songs so far, each time they're told, then all)
        let say = |l: &List| println!("   {} songs, more {}, partial {}, its own count {}, gone {} {:?}, name {:?}", l.tracks.len(), l.more, l.partial, l.all, l.gone.len(), l.gone.iter().filter(|g| !g.is_empty()).take(4).collect::<Vec<_>>(), l.name);
        let r = engine.read(link, false, &mut |l| {
            say(l);
            state.lock().unwrap().1 += 1;
            true
        });
        let last = r.map_err(|e| println!("   ERR {e}")).ok();
        last.iter().for_each(say);
        let s = state.lock().unwrap();
        let by = |k: usize| s.2.iter().filter(|x| x.0 <= k).map(|x| x.1).sum::<f64>();
        println!("   requests {} | secs till its first songs {:.2}, the next {:.2}, all {:.2} | MB {:.2}", s.2.len(), by(0), by(1), by(99), s.2.iter().map(|x| x.2).sum::<usize>() as f64 / 1e6);
        let Some(l) = last else { continue };
        let t = &l.tracks;
        let n = |f: &dyn Fn(&Song) -> bool| t.iter().filter(|x| f(x)).count();
        let same_id: HashSet<_> = t.iter().map(|x| format!("{}{}", x.yt, x.apple)).filter(|x| !x.is_empty()).collect();
        let same_key: HashSet<_> = t.iter().map(|x| pending_id(&x.title, &x.artist, x.dur)).collect();
        println!("   songs {} | ids {} | distinct q-ids {} | no title {} artist {} album {} dur {} art {}", t.len(), same_id.len(), same_key.len(), n(&|x| x.title.is_empty()), n(&|x| x.artist.is_empty()), n(&|x| x.album.is_empty()), n(&|x| x.dur == 0), n(&|x| x.art.is_empty()));
        let tsv: String = t.iter().map(|x| format!("{}\t{}\t{}\t{}\t{}{}\n", x.title, x.artist, x.album, x.dur, x.yt, x.apple)).collect();
        std::fs::write(format!("{out}/{label}.tsv"), tsv).unwrap();
    }
}
