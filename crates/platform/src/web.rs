//! Fetching the weather and the calendars of the user. This build talks to the two addresses of Open-Meteo and to
//! whoever has a calendar that the user added. GitHub is asked for a new version only when the user wants to know.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::{E_ACCESSDENIED, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

/// The only computers this program asks for anything by itself.
const HOSTS: [&str; 2] = ["api.open-meteo.com", "geocoding-api.open-meteo.com"];
fn allowed(host: &str, port: u16) -> bool {
    port == 443 && HOSTS.iter().any(|h| h.eq_ignore_ascii_case(host))
}

pub fn get(url: &str) -> Result<String> {
    fetch(url, LIMIT, false).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// A calendar from an address the user has typed in. It may be anywhere, but only over https, and Apple sometimes
/// answers with the address of another of its computers.
pub fn calendar(url: &str) -> Result<String> {
    fetch(url, LIMIT, true).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The answer of GitHub about the project this program was built from, and the files of its releases. Only asked when
/// the user wants to know. What comes back is checked against its sum by whoever asks.
pub fn github(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    if !["https://api.github.com/", "https://github.com/"].iter().any(|h| url.starts_with(h)) {
        return Err(E_ACCESSDENIED.into());
    }
    fetch_telling(url, limit, Some(true), so_far)
}
/// What KLIPY answers, and the GIFs it has. Only asked while somebody looks for one.
pub fn klipy(url: &str, limit: usize) -> Result<Vec<u8>> {
    if !smooth_core::gif::trusted(url) {
        return Err(E_ACCESSDENIED.into());
    }
    let b = fetch_telling(url, limit, None, |_| {})?;
    if b.len() > limit {
        return Err(E_INVALIDARG.into());
    }
    Ok(b)
}
/// What the server has said instead of an answer, as a number.
pub fn said(e: &Error) -> Option<u16> {
    let c = e.code().0 as u32;
    (c & 0xFFFF_0000 == 0x8019_0000).then_some(c as u16)
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// Not more than about `limit` bytes. `chosen`: the user has chosen this address.
fn fetch(url: &str, limit: usize, chosen: bool) -> Result<Vec<u8>> {
    fetch_telling(url, limit, Some(chosen), |_| {})
}
/// `so_far` hears how many bytes there are. `chosen`: as above; `None` is for an address that was looked at already, and
/// that may not point anywhere else.
fn fetch_telling(url: &str, limit: usize, chosen: Option<bool>, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        if chosen == Some(false) && !allowed(&host.to_string_lossy(), u.nPort) {
            return Err(E_ACCESSDENIED.into());
        }
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let agent = HSTRING::from(concat!("Smooth/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        // An answer that points somewhere else is not followed, or for a calendar only to another https address.
        let policy = if chosen == Some(true) { WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP } else { WINHTTP_OPTION_REDIRECT_POLICY_NEVER };
        WinHttpSetOption(Some(r.0 as _), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy.to_ne_bytes()))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > limit {
                break;
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok(out)
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    #[test]
    fn nobody_but_the_weather_is_asked() {
        assert!(allowed("api.open-meteo.com", 443) && allowed("Geocoding-API.open-meteo.com", 443));
        for h in ["api.github.com", "github.com", "open-meteo.com", "api.open-meteo.com.example.com", "evil-api.open-meteo.com", ""] {
            assert!(!allowed(h, 443), "{h}");
        }
        assert!(!allowed("api.open-meteo.com", 8443));
        for u in ["https://github.com.example.com/a", "http://github.com/a", "https://example.com/https://github.com/", "https://api.github.com"] {
            assert_eq!(github(u, 10, |_| {}).unwrap_err().code(), E_ACCESSDENIED, "{u}");
        }
        for u in ["https://github.com/", "https://api.open-meteo.com@example.com/", "https://example.com/?api.open-meteo.com"] {
            assert_eq!(get(u).unwrap_err().code(), E_ACCESSDENIED, "{u}");
        }
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch("http://example.com/a", 10, false).is_err());
        assert!(fetch("", 10, false).is_err());
        assert!(calendar("http://example.com/a.ics").is_err());
    }
}
