//! Moving pictures: what KLIPY answers when somebody looks for one, and the pictures in such a file.

/// One that was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Gif {
    /// A small one to look at, and the one to send.
    pub small: String,
    pub full: String,
    /// How high it is for its width.
    pub ratio: f32,
    pub name: String,
}

const API: &str = "https://api.klipy.com/api/v1";
/// The address to ask: what many people look at now, or what fits these words.
pub fn ask(key: &str, query: &str) -> String {
    let what = if query.is_empty() { "trending?".to_string() } else { format!("search?q={}&", crate::search::encode(query)) };
    format!("{API}/{}/gifs/{what}per_page=30&content_filter=medium", crate::search::encode(key))
}
/// Only what comes from KLIPY itself is loaded.
pub fn trusted(url: &str) -> bool {
    url.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).is_some_and(|h| h == "klipy.com" || h.ends_with(".klipy.com"))
}
/// What it has found, in its order. What is no picture, such as an advertisement, is left out.
pub fn answer(json: &str) -> Option<Vec<Gif>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let list = v["data"]["data"].as_array().or_else(|| v["data"].as_array())?;
    Some(
        list.iter()
            .filter_map(|i| {
                let files = [&i["file"], &i["files"]].into_iter().find(|f| f.is_object())?;
                let pick = |sizes: [&str; 4]| sizes.into_iter().map(|s| &files[s]["gif"]).find(|f| f["url"].as_str().is_some_and(trusted));
                let (small, full) = (pick(["sm", "xs", "md", "hd"])?, pick(["md", "hd", "sm", "xs"])?);
                let side = |n: &str| small[n].as_f64().filter(|v| *v > 0.0);
                let ratio = side("width").zip(side("height")).map_or(0.75, |(w, h)| (h / w) as f32);
                let url = |f: &serde_json::Value| f["url"].as_str().unwrap_or_default().to_string();
                Some(Gif { small: url(small), full: url(full), ratio: ratio.clamp(0.4, 1.8), name: i["title"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or("GIF").trim().into() })
            })
            .collect(),
    )
}

/// A picture of a film: premultiplied BGRA, and how long it stays, in milliseconds.
pub struct Frame {
    pub bgra: Vec<u8>,
    pub ms: u32,
}
pub struct Film {
    pub w: u32,
    pub h: u32,
    pub frames: Vec<Frame>,
}

struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<usize> {
        self.take(2).map(|b| b[0] as usize | (b[1] as usize) << 8)
    }
    /// Blocks up to an empty one.
    fn blocks(&mut self) -> Option<Vec<u8>> {
        let mut out = vec![];
        loop {
            let n = self.u8()? as usize;
            if n == 0 {
                return Some(out);
            }
            out.extend_from_slice(self.take(n)?);
        }
    }
}

/// Unpacks at most `most` numbers of colours.
fn unpack(data: &[u8], least: u8, most: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(most);
    if !(1..=11).contains(&least) {
        return out;
    }
    let clear = 1usize << least;
    // Every code is where it begins in what is out already, and how long it is.
    let mut table: Vec<(usize, usize)> = Vec::with_capacity(4096);
    let (mut width, mut last) = (least as u32 + 1, None::<(usize, usize)>);
    let (mut bits, mut have) = (0u32, 0u32);
    for b in data {
        bits |= (*b as u32) << have;
        have += 8;
        while have >= width {
            let code = (bits & ((1 << width) - 1)) as usize;
            bits >>= width;
            have -= width;
            if code == clear {
                table.clear();
                (width, last) = (least as u32 + 1, None);
                continue;
            }
            if code == clear + 1 || out.len() >= most {
                return out;
            }
            let at = out.len();
            if code < clear {
                out.push(code as u8);
            } else if let Some(&(from, n)) = table.get(code - clear - 2) {
                for i in from..from + n {
                    out.push(out[i]);
                }
            } else {
                // The one that is only being made: what came last and its first again.
                let Some((from, n)) = last.filter(|_| code - clear - 2 == table.len()) else { return out };
                for i in from..from + n {
                    out.push(out[i]);
                }
                out.push(out[from]);
            }
            if let Some((from, n)) = last.filter(|_| table.len() + clear + 2 < 4096) {
                // It lies there in one piece: what came last, and the first of this one after it.
                table.push((from, n + 1));
                if table.len() + clear + 2 == 1 << width && width < 12 {
                    width += 1;
                }
            }
            last = Some((at, out.len() - at));
        }
    }
    out
}

/// The pictures of a film, not more than `most`, and only as many as fit in `room` bytes. What is broken ends it early.
pub fn film(file: &[u8], most: usize, room: usize) -> Option<Film> {
    let mut b = Bytes(file);
    if !b.take(6)?.starts_with(b"GIF8") {
        return None;
    }
    let (w, h, flags) = (b.u16()?, b.u16()?, b.u8()?);
    b.take(2)?;
    if w == 0 || h == 0 || w * h * 4 > room {
        return None;
    }
    let colors = |b: &mut Bytes, flags: u8| if flags & 0x80 != 0 { b.take(3 << ((flags & 7) + 1)).map(|c| c.to_vec()) } else { Some(vec![]) };
    let global = colors(&mut b, flags)?;
    let mut now = vec![0u8; w * h * 4];
    let mut frames: Vec<Frame> = vec![];
    // How long, what is clear, and what becomes of it afterwards.
    let (mut ms, mut clear, mut after) = (100, None::<u8>, 0u8);
    while frames.len() < most && (frames.len() + 1) * now.len() <= room {
        match b.u8() {
            Some(0x21) => {
                let kind = b.u8();
                let Some(d) = b.blocks() else { break };
                if let (Some(0xF9), [f, lo, hi, c, ..]) = (kind, &d[..]) {
                    let t = (*lo as u32 | (*hi as u32) << 8) * 10;
                    // Like browsers do it: nothing is that quick, it was only not said.
                    ms = if t < 20 { 100 } else { t };
                    (clear, after) = ((f & 1 != 0).then_some(*c), f >> 2 & 7);
                }
            }
            Some(0x2C) => {
                let one = (|| {
                    let (x, y, fw, fh, f) = (b.u16()?, b.u16()?, b.u16()?, b.u16()?, b.u8()?);
                    let own = colors(&mut b, f)?;
                    let least = b.u8()?;
                    let data = b.blocks()?;
                    (fw * fh <= w * h * 4).then(|| (x, y, fw, fh, f & 0x40 != 0, own, unpack(&data, least, fw * fh)))
                })();
                let Some((x, y, fw, fh, laced, own, dots)) = one else { break };
                let map = if own.is_empty() { &global } else { &own };
                let before = (after == 3).then(|| now.clone());
                // Some come in four rounds, each with more of the lines.
                let lines: Vec<usize> = if laced { [(0, 8), (4, 8), (2, 4), (1, 2)].iter().flat_map(|(a, s)| (*a..fh).step_by(*s)).collect() } else { (0..fh).collect() };
                for (row, line) in dots.chunks(fw.max(1)).zip(lines) {
                    if y + line >= h {
                        continue;
                    }
                    for (i, d) in row.iter().enumerate().take(w.saturating_sub(x)) {
                        if let Some(c) = map.get(*d as usize * 3..*d as usize * 3 + 3).filter(|_| clear != Some(*d)) {
                            let at = ((y + line) * w + x + i) * 4;
                            now[at..at + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
                        }
                    }
                }
                frames.push(Frame { bgra: now.clone(), ms });
                match (after, before) {
                    (3, Some(b)) => now = b,
                    (2, _) => {
                        for l in y.min(h)..(y + fh).min(h) {
                            now[(l * w + x.min(w)) * 4..(l * w + (x + fw).min(w)) * 4].fill(0);
                        }
                    }
                    _ => {}
                }
                (ms, clear, after) = (100, None, 0);
            }
            _ => break,
        }
    }
    (!frames.is_empty()).then_some(Film { w: w as u32, h: h as u32, frames })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asks_and_understands() {
        assert_eq!(ask("k 1", ""), format!("{API}/k%201/gifs/trending?per_page=30&content_filter=medium"));
        assert!(ask("k", "cat & dog").contains("/gifs/search?q=cat%20%26%20dog&per_page"));
        let f = |n: &str| format!(r#"{{"gif":{{"url":"https://static.klipy.com/{n}.gif","width":200,"height":100}}}}"#);
        let j = format!(
            r#"{{"result":true,"data":{{"data":[{{"title":"cat","file":{{"sm":{},"md":{}}}}},{{"type":"ad","content":"x"}},{{"title":" ","files":{{"hd":{}}}}},{{"file":{{"sm":{{"gif":{{"url":"https://evil.com/klipy.com/c.gif"}}}}}}}}]}}}}"#,
            f("a"), f("b"), f("c")
        );
        let v = answer(&j).unwrap();
        assert_eq!((v.len(), v[0].small.as_str(), v[0].full.as_str(), v[0].ratio), (2, "https://static.klipy.com/a.gif", "https://static.klipy.com/b.gif", 0.5));
        assert_eq!((v[1].small.as_str(), v[1].name.as_str()), ("https://static.klipy.com/c.gif", "GIF"));
        assert!(answer("<html>").is_none() && answer("{}").is_none());
    }
    #[test]
    fn only_klipy_is_trusted() {
        assert!(trusted("https://static.klipy.com/a.gif") && trusted("https://klipy.com"));
        assert!(!trusted("http://static.klipy.com/a") && !trusted("https://notklipy.com/a") && !trusted("https://a.b/x.klipy.com") && !trusted("https://klipy.com:1@evil.com/"));
    }

    /// Packs without packing: every number for itself, starting over before the codes get longer.
    fn packed(dots: &[u8], least: u8) -> Vec<u8> {
        let (clear, width) = (1u32 << least, least as u32 + 1);
        let (mut bits, mut have, mut out) = (0u32, 0, vec![]);
        let mut put = |c: u32| {
            bits |= c << have;
            have += width;
            while have >= 8 {
                out.push(bits as u8);
                bits >>= 8;
                have -= 8;
            }
        };
        for part in dots.chunks((1 << least) - 2) {
            put(clear);
            part.iter().for_each(|d| put(*d as u32));
        }
        put(clear + 1);
        put(0);
        put(0);
        out
    }
    fn block(d: &[u8]) -> Vec<u8> {
        d.chunks(255).flat_map(|c| [&[c.len() as u8][..], c].concat()).chain([0]).collect()
    }
    #[test]
    fn a_film_is_put_together() {
        // Four by two, four colours: red, green, blue, and one that stands for nothing.
        let mut f = b"GIF89a\x04\x00\x02\x00\x91\x00\x00".to_vec();
        f.extend([255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9]);
        f.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
        let mut frame = |after: u8, time: u8, at: [u8; 4], dots: &[u8]| {
            f.extend([0x21, 0xF9, 4, after << 2 | 1, time, 0, 3, 0, 0x2C, at[0], 0, at[1], 0, at[2], 0, at[3], 0, 0, 2]);
            f.extend(block(&packed(dots, 2)));
        };
        frame(1, 5, [0, 0, 4, 2], &[0; 8]);
        frame(2, 0, [1, 0, 2, 2], &[1, 3, 3, 1]);
        frame(3, 7, [3, 1, 1, 1], &[2]);
        frame(0, 7, [0, 0, 1, 1], &[2]);
        f.push(0x3B);
        let show = |x: &Frame| x.bgra.chunks(4).map(|p| match p { [0, 0, 255, 255] => 'r', [0, 255, 0, 255] => 'g', [255, 0, 0, 255] => 'b', [0, 0, 0, 0] => '.', _ => '?' }).collect::<String>();
        let v = film(&f, 9, 1 << 20).unwrap();
        assert_eq!((v.w, v.h), (4, 2));
        assert_eq!(v.frames.iter().map(show).collect::<Vec<_>>(), ["rrrrrrrr", "rgrrrrgr", "r..rr..b", "b..rr..r"]);
        assert_eq!(v.frames.iter().map(|f| f.ms).collect::<Vec<_>>(), [50, 100, 70, 70]);
        assert_eq!(film(&f, 2, 1 << 20).unwrap().frames.len(), 2);
        assert_eq!(film(&f, 9, 70).unwrap().frames.len(), 2);
        // Cut off or spoiled anywhere: no harm.
        for n in 0..f.len() {
            let _ = film(&f[..n], 9, 1 << 20);
            let mut g = f.clone();
            for v in [0, 1, 0x7F, 0xFF] {
                g[n] = v;
                let _ = film(&g, 9, 1 << 20);
            }
        }
    }
}
