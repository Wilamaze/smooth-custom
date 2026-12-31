//! What reading mail needs from Windows: an encrypted connection, a safe place for the password, and old encodings.
use smooth_core::mail::{Fail, Res, Wire, IMAP, SMTP};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Networking::HostName;
use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
use windows::Storage::Streams::{DataReader, DataWriter, InputStreamOptions};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Globalization::{MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
use windows::Win32::Security::Credentials::*;

/// Ends a connection from another thread, which then no longer waits.
#[derive(Clone, Default)]
pub struct Cut(Arc<Mutex<Option<StreamSocket>>>);
impl Cut {
    pub fn cut(&self) {
        if let Some(s) = self.0.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = s.Close();
        }
    }
}

/// Encrypted, and with a server that has proved who it is: Windows checks its certificate.
pub struct Secure {
    socket: StreamSocket,
    input: DataReader,
    output: DataWriter,
    /// Something is being read. It goes on when nobody waits for it any more.
    pending: Option<Receiver<Result<u32>>>,
}
fn gone(e: Error) -> Fail {
    let m = e.message();
    Fail::Gone(if m.trim().is_empty() { "No connection".into() } else { m.trim().trim_end_matches('.').to_string() })
}
const SLOW: Duration = Duration::from_secs(20);

impl Secure {
    /// Only to the two computers of Gmail.
    pub fn connect(to: (&str, u16), cut: &Cut) -> Res<Secure> {
        if to != IMAP && to != SMTP {
            return Err(Fail::Gone("Not a server for mail".into()));
        }
        let go = || -> Result<Secure> {
            let socket = StreamSocket::new()?;
            socket.Control()?.SetKeepAlive(true)?;
            let host = HostName::CreateHostName(&HSTRING::from(to.0))?;
            *cut.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(socket.clone());
            let op = socket.ConnectWithProtectionLevelAsync(&host, &HSTRING::from(to.1.to_string()), SocketProtectionLevel::Tls12)?;
            let (tx, rx) = channel();
            op.when(move |r| drop(tx.send(r)))?;
            match rx.recv_timeout(SLOW) {
                Ok(r) => r?,
                Err(_) => {
                    let _ = socket.Close();
                    return Err(Error::new(windows::Win32::Foundation::E_FAIL, "The server does not answer"));
                }
            }
            let input = DataReader::CreateDataReader(&socket.InputStream()?)?;
            input.SetInputStreamOptions(InputStreamOptions::Partial)?;
            let output = DataWriter::CreateDataWriter(&socket.OutputStream()?)?;
            Ok(Secure { socket, input, output, pending: None })
        };
        go().map_err(gone)
    }
}
impl Drop for Secure {
    fn drop(&mut self) {
        let _ = self.socket.Close();
    }
}
impl Wire for Secure {
    fn read(&mut self, buf: &mut Vec<u8>, wait: Duration) -> Res<()> {
        let rx = match self.pending.take() {
            Some(rx) => rx,
            None => {
                let (tx, rx) = channel();
                let go = || -> Result<()> { self.input.LoadAsync(32 << 10)?.when(move |r| drop(tx.send(r))) };
                go().map_err(gone)?;
                rx
            }
        };
        match rx.recv_timeout(wait) {
            Ok(Ok(0)) => Err(Fail::Gone("The server has closed the connection".into())),
            Ok(Ok(n)) => {
                let at = buf.len();
                buf.resize(at + n as usize, 0);
                self.input.ReadBytes(&mut buf[at..]).map_err(gone)
            }
            Ok(Err(e)) => Err(gone(e)),
            Err(RecvTimeoutError::Timeout) => {
                self.pending = Some(rx);
                Err(Fail::Quiet)
            }
            Err(_) => Err(Fail::Gone("The connection was closed".into())),
        }
    }
    fn write(&mut self, b: &[u8]) -> Res<()> {
        let (tx, rx) = channel();
        let go = || -> Result<()> {
            self.output.WriteBytes(b)?;
            self.output.StoreAsync()?.when(move |r| drop(tx.send(r)))
        };
        go().map_err(gone)?;
        match rx.recv_timeout(SLOW) {
            Ok(r) => r.map(drop).map_err(gone),
            Err(_) => Err(Fail::Gone("The server does not answer".into())),
        }
    }
}

/// Where Windows keeps the password: encrypted, for this user on this PC.
fn place(address: &str) -> HSTRING {
    HSTRING::from(format!("Smooth/mail/{address}"))
}
pub fn remember(address: &str, password: &str) -> Result<()> {
    let (mut name, mut user) = (wide(&place(address)), wide(&HSTRING::from(address)));
    let mut blob = password.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        LastWritten: FILETIME::default(),
        ..Default::default()
    };
    // SAFETY: all of these live until the call returns.
    unsafe { CredWriteW(&c, 0) }
}
fn wide(s: &HSTRING) -> Vec<u16> {
    s.iter().copied().chain([0]).collect()
}
pub fn password(address: &str) -> Option<String> {
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(&place(address), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        let b = if c.CredentialBlob.is_null() { &[][..] } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize) };
        let s = String::from_utf8(b.to_vec()).ok();
        CredFree(p as _);
        s.filter(|s| !s.is_empty())
    }
}
pub fn forget(address: &str) {
    unsafe {
        let _ = CredDeleteW(&place(address), CRED_TYPE_GENERIC, None);
    }
}

/// Text in one of the encodings from before UTF-8.
pub fn old_text(charset: &str, b: &[u8]) -> Option<String> {
    let page = match charset {
        "gb2312" | "gbk" | "x-gbk" => 936,
        "gb18030" => 54936,
        "big5" => 950,
        "shift_jis" | "shift-jis" | "sjis" | "windows-31j" => 932,
        "iso-2022-jp" => 50220,
        "euc-jp" => 20932,
        "euc-kr" | "ks_c_5601-1987" => 949,
        "koi8-r" => 20866,
        "koi8-u" => 21866,
        c => {
            let n = |p: &str, base: u32| c.strip_prefix(p).and_then(|n| n.parse::<u32>().ok()).map(|n| base + n);
            n("windows-", 0).or_else(|| n("cp", 0)).filter(|p| (1250..=1258).contains(p) || *p == 874).or_else(|| n("iso-8859-", 28590).filter(|p| (28592..=28605).contains(p)))?
        }
    };
    unsafe {
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None);
        if n <= 0 {
            return None;
        }
        let mut out = vec![0u16; n as usize];
        MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut out));
        Some(String::from_utf16_lossy(&out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encodings_from_before() {
        assert_eq!(old_text("windows-1250", b"\xb3\xf3d\x9f").as_deref(), Some("łódź"));
        assert_eq!(old_text("iso-8859-2", b"\xb3").as_deref(), Some("ł"));
        assert_eq!(old_text("nothing", b"x"), None);
    }
    #[test]
    fn a_password_is_kept_and_forgotten() {
        let who = "nobody@smooth.test";
        forget(who);
        assert_eq!(password(who), None);
        remember(who, "abcd efgh").unwrap();
        assert_eq!(password(who).as_deref(), Some("abcd efgh"));
        forget(who);
        assert_eq!(password(who), None);
    }
    #[test]
    fn only_gmail_is_asked() {
        assert!(Secure::connect(("example.com", 993), &Cut::default()).is_err());
    }
    /// Asks the real servers who they are. Nobody signs in.
    #[test]
    #[ignore]
    fn the_mail_servers_answer() {
        let one = |to, hello: &str, bye: &[u8]| {
            let cut = Cut::default();
            let mut s = Secure::connect(to, &cut).unwrap();
            let mut b = vec![];
            while !b.ends_with(b"\n") {
                s.read(&mut b, Duration::from_secs(20)).unwrap();
            }
            println!("{}", String::from_utf8_lossy(&b).trim());
            assert!(b.starts_with(hello.as_bytes()));
            // Nothing more comes by itself, and what was begun goes on afterwards.
            assert_eq!(s.read(&mut b, Duration::from_millis(300)), Err(Fail::Quiet));
            s.write(bye).unwrap();
            let n = b.len();
            s.read(&mut b, Duration::from_secs(20)).unwrap();
            assert!(b.len() > n);
            // Another thread can end it.
            let c = cut.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                c.cut();
            });
            let mut all = vec![];
            while let Ok(()) = s.read(&mut all, Duration::from_secs(20)) {}
            assert!(matches!(s.read(&mut all, Duration::from_secs(5)), Err(Fail::Gone(_))));
        };
        one(IMAP, "* OK", b"a CAPABILITY\r\n");
        one(SMTP, "220", b"EHLO smooth.local\r\n");
    }
}
