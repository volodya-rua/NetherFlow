// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The app's own addresses (its door: stream.rs) read over plain HTTP, in ranges (a seek asks from there): every song on
// Linux and Android (lin.rs), and on Windows the Ogg ones Media Foundation can't read (lib.rs's ogg: a podcast's .ogg
// or .opus episode).
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::time::Duration;
use symphonia::core::io::MediaSource;

pub struct Http {
    addr: String,
    host: String,
    path: String,
    pos: u64,
    len: Option<u64>,
    r: Option<Box<dyn Read + Send + Sync>>,
}

// a body sent in chunks (an answer whose length the server didn't know)
struct Chunked<R> {
    r: R,
    left: u64,
    done: bool,
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done {
            return Ok(0);
        }
        if self.left == 0 {
            let mut l = String::new();
            while l.trim().is_empty() {
                l.clear(); // (the line ending the chunk before, then the next's size)
                if self.r.read_line(&mut l)? == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
            self.left = u64::from_str_radix(l.trim().split(';').next().unwrap_or(""), 16).map_err(|_| io::Error::other("a broken chunk"))?;
            if self.left == 0 {
                self.done = true;
                return Ok(0);
            }
        }
        let k = (self.left as usize).min(buf.len());
        let n = self.r.read(&mut buf[..k])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n as u64;
        Ok(n)
    }
}

impl Http {
    pub fn open(url: &str) -> io::Result<Self> {
        let rest = url.strip_prefix("http://").ok_or_else(|| io::Error::other("only the app's own addresses"))?;
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let addr = if host.contains("]:") || (!host.starts_with('[') && host.contains(':')) { host.to_string() } else { format!("{host}:80") };
        let mut h = Http { addr, host: host.into(), path: if path.is_empty() { "/".into() } else { path.into() }, pos: 0, len: None, r: None };
        h.request()?; // (its length learnt: seekable)
        Ok(h)
    }

    fn request(&mut self) -> io::Result<()> {
        let mut s = std::net::TcpStream::connect(&self.addr)?;
        // (the app's own door, which waits on its host — asked again, a silent one too, for 30 s a song: longer than its
        // worst, so a slow host is never taken for a broken song; a song let go has its socket closed, and the read ends
        // at once)
        s.set_read_timeout(Some(Duration::from_secs(90)))?;
        write!(s, "GET {} HTTP/1.1\r\nHost: {}\r\nRange: bytes={}-\r\nConnection: close\r\n\r\n", self.path, self.host, self.pos)?;
        let mut r = BufReader::new(s);
        let mut line = String::new();
        r.read_line(&mut line)?;
        let code: u16 = line.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
        let (mut clen, mut chunked, mut total) = (None, false, None);
        loop {
            line.clear();
            if r.read_line(&mut line)? == 0 || line.trim().is_empty() {
                break;
            }
            let (k, v) = line.split_once(':').unwrap_or((&line, ""));
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => clen = v.trim().parse::<u64>().ok(),
                "transfer-encoding" => chunked = v.to_ascii_lowercase().contains("chunked"),
                "content-range" => total = v.trim().rsplit('/').next().and_then(|t| t.parse().ok()),
                _ => {}
            }
        }
        match code {
            206 => {}
            200 => total = clen.filter(|_| self.pos == 0).or(self.len), // (the whole of it: no ranges here)
            _ => return Err(io::Error::other(format!("the app's server answered {code}"))),
        }
        if total.is_some() {
            self.len = total;
        }
        let mut body: Box<dyn Read + Send + Sync> = if chunked { Box::new(Chunked { r, left: 0, done: false }) } else if let Some(n) = clen { Box::new(r.take(n)) } else { Box::new(r) };
        if code == 200 && self.pos > 0 {
            io::copy(&mut body.by_ref().take(self.pos), &mut io::sink())?; // (from the start: read through to here)
        }
        self.r = Some(body);
        Ok(())
    }
}

impl Read for Http {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        for tries in 0..3 {
            if self.len.is_some_and(|l| self.pos >= l) {
                return Ok(0);
            }
            if self.r.is_none() {
                self.request()?;
            }
            match self.r.as_mut().unwrap().read(buf) {
                Ok(0) if self.len.is_none() => return Ok(0), // (its end, where no length was told)
                Ok(0) | Err(_) if tries < 2 => self.r = None, // (cut short: asked again from here)
                Ok(0) => break,
                Ok(n) => {
                    self.pos += n as u64;
                    return Ok(n);
                }
                // (never UnexpectedEof: the reader of the song takes that for its end)
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("the stream was cut short"))
    }
}

impl Seek for Http {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let p = match to {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => self.len.ok_or_else(|| io::Error::other("its length isn't known"))? as i128 + d as i128,
        };
        let p = u64::try_from(p).map_err(|_| io::Error::other("before its start"))?;
        let on = p.saturating_sub(self.pos);
        if on > 0 && on < 65536 && self.r.is_some() {
            io::copy(&mut self.by_ref().take(on), &mut io::sink())?; // (a short way on: read through)
        } else if p != self.pos {
            (self.r, self.pos) = (None, p); // (asked for from there, at the next read)
        }
        Ok(self.pos)
    }
}

impl MediaSource for Http {
    fn is_seekable(&self) -> bool {
        self.len.is_some()
    }
    fn byte_len(&self) -> Option<u64> {
        self.len
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // the app's door silent 20 s before it answers (a slow host behind it): the song opens
    #[test]
    #[ignore = "takes 20 s"]
    fn a_door_silent_for_20_s_is_waited_for() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                while r.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                std::thread::sleep(Duration::from_secs(20));
                let _ = s.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-9/10\r\nContent-Length: 10\r\n\r\n0123456789");
            }
        });
        let mut all = Vec::new();
        Http::open(&format!("http://{at}/x")).unwrap().read_to_end(&mut all).unwrap();
        assert_eq!(all, b"0123456789");
    }

    // a stream cut short, however often asked: an error, never the song's end
    #[test]
    fn cut_short_is_not_the_end() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for (ask, mut s) in l.incoming().flatten().enumerate() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                while r.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                // (100 bytes promised, ten sent, hung up; asked again, nothing comes)
                let _ = s.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-99/100\r\nContent-Length: 100\r\n\r\n");
                if ask == 0 {
                    let _ = s.write_all(b"0123456789");
                }
            }
        });
        let mut h = Http::open(&format!("http://{at}/x")).unwrap();
        let mut all = Vec::new();
        let e = h.read_to_end(&mut all).map(|n| (n, all.len()));
        assert!(e.as_ref().is_err_and(|e| e.kind() != io::ErrorKind::UnexpectedEof), "{e:?}");
    }
}
