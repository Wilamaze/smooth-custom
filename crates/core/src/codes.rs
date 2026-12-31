//! Finds one-time codes in notification text. Runs on this PC only.

const HINTS: &[&str] = &[
    "code",
    "otp",
    "one-time",
    "one time",
    "passcode",
    "verification",
    "verify",
    "login",
    "log in",
    "sign in",
    "sign-in",
    "2fa",
    "kod",
    "kodu",
    "kodem",
    "hasło jednorazowe",
    "weryfik",
    "logowani",
    "autoryz",
    "uwierzyteln",
    "código",
    "codigo",
    "codice",
    "bestätigung",
    "bestatigung",
    "код",
    "kód",
    "doğrulama",
    "şifre",
    "mã xác",
    "验证码",
    "校验码",
    "动态码",
    "确认码",
    "安全码",
    "登录码",
    "一次性密码",
    "驗證碼",
    "動態碼",
    "確認碼",
    "安全碼",
    "一次性密碼",
    "認証",
    "確認コード",
    "確認番号",
    "ワンタイム",
    "パスコード",
    "인증번호",
    "인증 번호",
    "인증코드",
    "인증 코드",
    "확인 코드",
];

fn like_a_year(tok: &str) -> bool {
    tok.len() == 4 && tok.bytes().all(|c| c.is_ascii_digit()) && (tok.starts_with("19") || tok.starts_with("20"))
}
fn plausible(tok: &str) -> bool {
    let n = tok.chars().count();
    let digits = tok.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == n {
        return (4..=8).contains(&n);
    }
    // Mixed codes: 6-8 characters, upper case only, at least one digit.
    (6..=8).contains(&n) && digits >= 1 && tok.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Something like `2024` is most likely a year. It is a code right after words that say so: "code is 2024", "Kod: 2024".
fn said_to_be(before: &str, after: &str) -> bool {
    const NAMES: [&str; 17] = ["code", "otp", "kod", "código", "codigo", "codice", "код", "kód", "kodu", "kodunuz", "mã xác minh", "mã xác thực", "码", "碼", "コード", "番号", "번호"];
    // The start of a date, a time or a number.
    if after.starts_with(['-', '/', ':']) || after.strip_prefix('.').is_some_and(|a| a.starts_with(|c: char| c.is_ascii_digit())) {
        return false;
    }
    let before = before.trim_end().to_lowercase();
    [":", "：", " is", " to", "是", "为", "為", "は"].iter().any(|s| before.strip_suffix(s).is_some_and(|b| NAMES.iter().any(|n| b.trim_end().ends_with(n))))
}

pub fn find(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    if !HINTS.iter().any(|h| low.contains(h)) {
        return None;
    }
    // Places are counted in characters of the text, but `find` counts bytes of the small letters.
    let first = HINTS.iter().filter_map(|h| low.find(h)).min().unwrap_or(0);
    let mut end = 0;
    let before = |c: &char| {
        end += c.to_lowercase().map(char::len_utf8).sum::<usize>();
        end <= first
    };
    let hint_at = text.chars().take_while(before).count();
    let bytes: Vec<char> = text.chars().collect();
    let mut toks: Vec<(usize, String, bool)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() {
            let s = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let money = s > 0 && matches!(bytes[s - 1], '$' | '€' | '£' | '#' | '.' | ',' | ':' | '/' | '+' | '@')
                || i < bytes.len() && matches!(bytes[i], ':' | '/' | '%' | '@')
                || i + 1 < bytes.len() && matches!(bytes[i], '.' | ',') && bytes[i + 1].is_ascii_digit();
            let bad = money && !(s > 0 && bytes[s - 1] == ':' && (s < 2 || !bytes[s - 2].is_ascii_digit()));
            toks.push((s, bytes[s..i].iter().collect(), bad));
        } else {
            i += 1;
        }
    }
    // "800 555 0199" and "800-555-0199" are telephone numbers, and no part of them is a code.
    let sign = |a: &(usize, String, bool), b: &(usize, String, bool)| {
        let end = a.0 + a.1.len();
        (b.0 == end + 1 && [a, b].iter().all(|t| t.1.bytes().all(|c| c.is_ascii_digit()))).then(|| bytes[end])
    };
    for i in 2..toks.len() {
        let first = sign(&toks[i - 2], &toks[i - 1]);
        if first.is_some() && first == sign(&toks[i - 1], &toks[i]) {
            toks[i - 2..=i].iter_mut().for_each(|t| t.2 = true);
        }
    }
    // "482 913" and "482-913" are one code.
    let mut cands: Vec<(usize, String)> = Vec::new();
    for w in toks.windows(2) {
        let d3 = |t: &str| t.len() == 3 && t.bytes().all(|c| c.is_ascii_digit());
        if d3(&w[0].1) && d3(&w[1].1) && w[1].0 == w[0].0 + 4 && !w[0].2 && !w[1].2 {
            cands.push((w[0].0, format!("{}{}", w[0].1, w[1].1)));
        }
    }
    let part = |r: &[char]| r.iter().collect::<String>();
    let year = |at: usize, t: &str| like_a_year(t) && !said_to_be(&part(&bytes[..at]), &part(&bytes[at + 4..]));
    cands.extend(toks.iter().filter(|t| !t.2 && plausible(&t.1) && !year(t.0, &t.1)).map(|t| (t.0, t.1.clone())));
    cands.into_iter().min_by_key(|(at, c)| (c.len() != 6, (*at as i64 - hint_at as i64).abs())).map(|c| c.1)
}

/// Something with these words may bring a code to sign in with. In a letter that is not enough by itself.
const STRONG: &[&str] = &[
    "verification code",
    "security code",
    "login code",
    "log-in code",
    "sign-in code",
    "sign in code",
    "signin code",
    "access code",
    "confirmation code",
    "authentication code",
    "one-time",
    "one time",
    "single-use code",
    "passcode",
    "your code",
    "code is",
    "code:",
    "enter this code",
    "enter the code",
    "use this code",
    "following code",
    "code below",
    "verify your",
    "2fa",
    "two-factor",
    "2-step",
    "otp",
    "código",
    "codice",
    "code de",
    "bestätigungscode",
    "sicherheitscode",
    "kod",
    "код",
    "验证码",
    "驗證碼",
    "認証コード",
    "인증",
];
/// Codes that open no account.
const OTHER: &[&str] = &["promo", "coupon", "discount", "voucher", "gift", "zip code", "postal code", "tracking", "order number", "% off", "referral", "invoice", "booking", "reservation", "rabat"];

/// The code in an e-mail. There is much more in one than in a notification, and most numbers in it are something else, so
/// it has to stand on its own, or in a sentence that says what it is.
pub fn mail(subject: &str, blocks: &[&str]) -> Option<String> {
    let has = |t: &str, of: &[&str]| {
        let t = t.to_lowercase();
        of.iter().any(|w| t.contains(w))
    };
    if has(subject, OTHER) {
        return None;
    }
    // In large letters, often with spaces in between.
    let alone = |t: &str| {
        let s: String = t.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
        (t.chars().count() <= 20 && plausible(&s) && !like_a_year(&s) && s.len() >= 4).then_some(s)
    };
    let about = has(subject, STRONG);
    // Whoever sends a code does not write a book around it.
    let near: Vec<&&str> = blocks.iter().filter(|b| !b.trim().is_empty()).take(40).collect();
    for (i, b) in near.iter().enumerate() {
        let told = near[i.saturating_sub(4)..i].iter().chain(near.get(i + 1)).any(|t| has(t, STRONG) && !has(t, OTHER));
        if let Some(c) = b.lines().find_map(alone).filter(|_| about || told) {
            return Some(c);
        }
    }
    if about {
        if let Some(c) = find(subject) {
            return Some(c);
        }
    }
    for b in near {
        for s in b.split_inclusive(['\n', '!', '?']).flat_map(|l| l.split_inclusive(". ")) {
            let said = has(s, STRONG) || about && has(s, &["code", "kod", "cód", "codice", "код"]);
            if s.chars().count() < 220 && said && !has(s, OTHER) {
                if let Some(c) = find(s) {
                    return Some(c);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_in_letters() {
        let m = |s: &str, b: &[&str]| mail(s, b);
        assert_eq!(m("Your verification code", &["Hi Ada,", "Use this code to sign in:", "482 913", "It works for 10 minutes. Not you? Call 800 555 0199."]).as_deref(), Some("482913"));
        assert_eq!(m("Sign in to Shop", &["Enter the code below to go on.", "4 8 2 9 1 3", "Order 771204 is on its way."]).as_deref(), Some("482913"));
        assert_eq!(m("482913 is your login code", &["Hello"]).as_deref(), Some("482913"));
        assert_eq!(m("Security alert", &["Hello, your one-time passcode is 7KQ2XM. Do not share it."]).as_deref(), Some("7KQ2XM"));
        assert_eq!(m("Ihr Bestätigungscode", &["Guten Tag", "Ihr Code lautet: 0042"]).as_deref(), Some("0042"));
        for (s, b) in [
            ("Your order 48291377 has shipped", vec!["Tracking 99887766", "Total 2026"]),
            ("20% off with a promo code", vec!["Use this code:", "SAVE2026"]),
            ("Team news", vec!["We moved to room 204512.", "The code review is on Friday at 1430."]),
            ("Lunch?", vec!["I am in town, call me at 555 0142"]),
            ("Invoice 882211", vec!["Your code is on the invoice 882211."]),
            ("Your weekly report", vec!["Visitors", "482913", "Sales", "7712"]),
            ("New sign-in on your account", vec!["Dec 30, 2026", "Windows, Chrome"]),
        ] {
            assert_eq!(mail(s, &b), None, "{s}");
        }
    }
    #[test]
    fn finds() {
        assert_eq!(find("Your login code is 482913").as_deref(), Some("482913"));
        assert_eq!(find("482 913 to Twój kod weryfikacyjny").as_deref(), Some("482913"));
        assert_eq!(find("Verification code: 7KQ2XM").as_deref(), Some("7KQ2XM"));
        assert_eq!(find("Kod: 0042. Ważny 10 minut").as_deref(), Some("0042"));
        assert_eq!(find("G-123456 is your Google verification code").as_deref(), Some("123456"));
        for t in [
            "【银行】您的验证码是482913，5分钟内有效，请勿泄露。",
            "驗證碼：482913，請於10分鐘內輸入",
            "認証コードは482913です。10分以内に入力してください",
            "[Web발신] 인증번호 482913 를 입력해 주세요",
            "Ваш код подтверждения: 482913",
            "Váš ověřovací kód je 482913",
            "Doğrulama kodunuz: 482913",
            "Mã xác minh của bạn là 482913",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
    }
    /// Letters that take more than one byte must not move the place of the hint.
    #[test]
    fn the_nearest_number_counts() {
        for t in [
            "Zgłoszenie żółć, źródło, świąteczną łączność: kod 482913, nr 771204",
            "🔐🔐🔐🔐🔐 code 482913, ticket 771204",
            "İİİİİİİİİİİİ code 482913, ticket 771204",
            "Ticket 771204: your code is 482913",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
    }
    #[test]
    fn a_code_may_look_like_a_year() {
        for t in ["Your verification code is 2024", "Kod: 2024. Ważny 10 minut", "Twój kod to 2024", "Code:2024", "验证码：2024", "認証コードは2024です"] {
            assert_eq!(find(t).as_deref(), Some("2024"), "{t}");
        }
        for t in ["Last login: 2024-12-25", "Login code: 2024-12-25", "New login in 2024", "Verify your account by May 2026", "Your code expires: 2026"] {
            assert_eq!(find(t), None, "{t}");
        }
        assert_eq!(find("Your code is 4821, valid until 2026").as_deref(), Some("4821"));
    }
    #[test]
    fn telephone_numbers_are_no_codes() {
        assert_eq!(find("Your verification code is 48291. Questions? Call 800 555 0199").as_deref(), Some("48291"));
        assert_eq!(find("Twój kod: 7391. Infolinia 801 302 302").as_deref(), Some("7391"));
        assert_eq!(find("Call +1 800-555-0199 if this login was not you"), None);
        // A date after the code does not make it one.
        assert_eq!(find("Login code 482913 24-12-2026 14:30").as_deref(), Some("482913"));
        assert_eq!(find("Login code 482 913, valid until 24.12.2026").as_deref(), Some("482913"));
    }
    #[test]
    fn ignores() {
        for t in ["Meeting at 14:30 in room 204512", "Your code review is ready, 2026", "Kod rabatowy na zakupy za 199,99 zł", "Login from 192.168.1.10", "Order #123456 login to view"] {
            assert_eq!(find(t), None, "{t}");
        }
    }
}
