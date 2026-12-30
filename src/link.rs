//! Yapıştırılan metinden YouTube adresi çıkarır. Shorts ve gömülü adresler de tek oynatma sayfasına çevrilir.

/// Metindeki ilk YouTube videosunun oynatma adresi.
pub fn watch_url(text: &str) -> Option<String> {
    text.split_whitespace().find_map(one)
}

fn one(raw: &str) -> Option<String> {
    let raw = raw.trim_matches(|c: char| "<>\"'()[],".contains(c));
    let rest = strip_scheme(raw);
    let (host, tail) = match rest.find(['/', '?', '#']) {
        Some(i) => rest.split_at(i),
        None => (rest, ""),
    };
    let host = host.to_ascii_lowercase();
    let tail = tail.split('#').next().unwrap_or("");
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let param = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));

    let id = match host.as_str() {
        "youtu.be" => parts.next()?,
        h if is_youtube(h) => match parts.next()? {
            "watch" => param("v")?,
            "shorts" | "live" | "embed" | "v" => parts.next()?,
            _ => return None,
        },
        _ => return None,
    };
    if id.len() != 11 || !id.bytes().all(token) {
        return None;
    }
    let mut url = format!("https://www.youtube.com/watch?v={id}");
    for (key, value) in [("list", param("list")), ("t", param("t").or(param("start")))] {
        if let Some(v) = value.filter(|v| !v.is_empty() && v.bytes().all(token)) {
            url.push_str(&format!("&{key}={v}"));
        }
    }
    Some(url)
}

fn token(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn strip_scheme(s: &str) -> &str {
    let cut = |s: &str, p: &str| s.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p)).then_some(p.len());
    // perde://https://youtu.be/… ve perde://youtu.be/… : başka uygulamalardan açmak için.
    let s = cut(s, "perde://").map_or(s, |n| &s[n..]);
    ["https://", "http://", "https//", "http//"].iter().find_map(|p| cut(s, p)).map_or(s, |n| &s[n..])
}

fn is_youtube(host: &str) -> bool {
    ["youtube.com", "youtube-nocookie.com"].iter().any(|d| on_domain(host, d))
}

fn on_domain(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|h| h.ends_with('.'))
}

/// Pencerenin içinde açılabilecek siteler: YouTube ve Google girişi. Gerisi asıl tarayıcıda açılır.
pub fn stays_inside(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    is_youtube(&host)
        || on_domain(&host, "google.com")
        // accounts.google.com.tr gibi ülke adresleri giriş sırasında kısa süre ziyaret edilir.
        || host.strip_prefix("accounts.google.").is_some_and(|tld| {
            tld.len() <= 6 && tld.split('.').all(|p| (2..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphabetic()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    const V: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

    #[test]
    fn her_link_turu_ayni_sayfaya_gider() {
        for s in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "youtube.com/watch?app=desktop&v=dQw4w9WgXcQ&feature=share",
            "https://youtu.be/dQw4w9WgXcQ?si=abc",
            "HTTPS://YouTu.be/dQw4w9WgXcQ",
            "https://m.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ?feature=share",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ#x",
            "perde://https://youtu.be/dQw4w9WgXcQ",
            "perde://youtu.be/dQw4w9WgXcQ",
            "şuna bak: <https://youtu.be/dQw4w9WgXcQ> süper",
        ] {
            assert_eq!(watch_url(s).as_deref(), Some(V), "{s}");
        }
    }

    #[test]
    fn sure_ve_liste_korunur() {
        assert_eq!(watch_url("https://youtu.be/dQw4w9WgXcQ?t=1m30s&list=PL_a-1").unwrap(), format!("{V}&list=PL_a-1&t=1m30s"));
        assert_eq!(watch_url("https://www.youtube.com/embed/dQw4w9WgXcQ?start=42").unwrap(), format!("{V}&t=42"));
        assert_eq!(watch_url("https://youtu.be/dQw4w9WgXcQ?t=%22x").unwrap(), V);
    }

    #[test]
    fn video_olmayan_reddedilir() {
        for s in ["", "merhaba", "çğü", "https://www.youtube.com/", "https://www.youtube.com/@kanal", "https://youtu.be/kisa",
            "https://kotuyoutube.com/watch?v=dQw4w9WgXcQ", "https://youtube.com.kotu.net/watch?v=dQw4w9WgXcQ", "https://vimeo.com/12345678901"] {
            assert_eq!(watch_url(s), None, "{s}");
        }
    }

    #[test]
    fn iceride_kalan_siteler() {
        for h in ["www.youtube.com", "accounts.google.com", "consent.youtube.com", "accounts.google.com.tr", "accounts.google.de"] {
            assert!(stays_inside(h), "{h}");
        }
        for h in ["example.com", "accounts.google.evil.com", "notgoogle.com", "youtube.com.kotu.net", "accounts.google.kotusite", ""] {
            assert!(!stays_inside(h), "{h}");
        }
    }
}
