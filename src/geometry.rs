//! Pencerenin yeni videonun oranına geçerken alacağı yer. Koordinatlar macOS'taki gibi: başlangıç sol altta.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Kısa kenar bunun altına inmez (YouTube oynatıcısının alt sınırı 200 px).
pub const MIN_SIDE: f64 = 200.0;

/// Orana uyan en küçük boyut.
pub fn min_size(ratio: f64) -> (f64, f64) {
    if ratio >= 1.0 { (MIN_SIDE * ratio, MIN_SIDE) } else { (MIN_SIDE, MIN_SIDE / ratio) }
}

/// Pencerenin kapladığı alanı ve ortasını koruyarak orana geçer; ekrana sığmıyorsa küçültür, taşarsa içeri alır.
pub fn fit_ratio(now: Rect, ratio: f64, screen: Rect) -> Rect {
    let area = (now.w * now.h).max(1.0);
    let mut w = (area * ratio).sqrt().max(min_size(ratio).0);
    w = w.min(screen.w).min(screen.h * ratio);
    let h = w / ratio;
    let keep = |start: f64, len: f64, lo: f64, room: f64| start.min(lo + room - len).max(lo);
    Rect {
        x: keep(now.x + (now.w - w) / 2.0, w, screen.x, screen.w).round(),
        y: keep(now.y + (now.h - h) / 2.0, h, screen.y, screen.h).round(),
        w: w.round(),
        h: h.round(),
    }
}

/// Bozuk ya da aşırı oranlar yok sayılır.
pub fn ratio(w: f64, h: f64) -> Option<f64> {
    let r = w / h;
    (w > 0.0 && h > 0.0 && (0.2..=5.0).contains(&r)).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: Rect = Rect { x: 0.0, y: 0.0, w: 1512.0, h: 945.0 };

    #[test]
    fn alan_ve_orta_nokta_korunur() {
        let now = Rect { x: 400.0, y: 300.0, w: 640.0, h: 360.0 };
        for (vw, vh) in [(1080.0, 1920.0), (4.0, 3.0), (2.39, 1.0), (1.0, 1.0), (16.0, 9.0)] {
            let r = ratio(vw, vh).unwrap();
            let f = fit_ratio(now, r, SCREEN);
            assert!((f.w / f.h - r).abs() < 0.01, "{f:?}");
            assert!((f.w * f.h / (now.w * now.h) - 1.0).abs() < 0.01, "{f:?}");
            assert!((f.x + f.w / 2.0 - 720.0).abs() <= 1.0 && (f.y + f.h / 2.0 - 480.0).abs() <= 1.0, "{f:?}");
        }
    }

    #[test]
    fn ekrandan_tasmaz() {
        for now in [Rect { x: 0.0, y: 0.0, w: 1512.0, h: 850.0 }, Rect { x: 1300.0, y: 700.0, w: 640.0, h: 360.0 }, Rect { x: -500.0, y: -200.0, w: 640.0, h: 360.0 }] {
            for r in [0.5625, 1.0, 1.7778, 2.39] {
                let f = fit_ratio(now, r, SCREEN);
                assert!(f.x >= 0.0 && f.y >= 0.0 && f.x + f.w <= 1513.0 && f.y + f.h <= 946.0, "{now:?} {r} {f:?}");
            }
        }
    }

    #[test]
    fn soldaki_ikinci_ekranda_kalir() {
        let s = Rect { x: -1920.0, y: 100.0, w: 1920.0, h: 1055.0 };
        let f = fit_ratio(Rect { x: -100.0, y: 200.0, w: 640.0, h: 360.0 }, 0.5625, s);
        assert!(f.x >= s.x && f.x + f.w <= 0.0 && f.y >= s.y, "{f:?}");
    }

    #[test]
    fn bozuk_oran_reddedilir() {
        for (w, h) in [(0.0, 0.0), (0.0, 9.0), (16.0, 0.0), (f64::NAN, 9.0), (100.0, 1.0), (-16.0, -9.0)] {
            assert_eq!(ratio(w, h), None);
        }
    }
}
