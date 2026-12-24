//! Hakkında kartı: menünün üstünde açılır. Adresler yalnız yazıdır: oyun tam
//! ekrandır ve Öğrenci Modu'nda da çalışır, tarayıcı açılmaz.

use std::sync::OnceLock;

use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use crate::render::{hex, hexa, Align, Canvas};
use crate::ui::Rect;

const AD: &str = "Toplama Dövüşü";
/// Simge dosyasında kırmızı ve mavi yer değiştirmiştir: tuval BGRA sıralıdır.
const SIMGE: &[u8] = include_bytes!("../assets/hakkinda-simge.png");

/// Paket sürümü: `0.1.0-5` (Cargo.toml'daki deb revizyonuyla).
fn surum() -> String {
    let rev = include_str!("../Cargo.toml").lines().find_map(|s| s.strip_prefix("revision = \"")?.strip_suffix('"'));
    match rev {
        Some(r) => format!("Sürüm {}-{r}", env!("CARGO_PKG_VERSION")),
        None => format!("Sürüm {}", env!("CARGO_PKG_VERSION")),
    }
}

/// Cargo.toml'daki açıklamanın addan sonraki kısmı, ilk harfi büyük.
fn tanim() -> String {
    let t = env!("CARGO_PKG_DESCRIPTION");
    let t = t.split_once(": ").map_or(t, |p| p.1);
    let mut c = t.chars();
    match c.next() {
        Some('i') => format!("İ{}.", c.as_str()),
        Some(b) => format!("{}{}.", b.to_uppercase(), c.as_str()),
        None => String::new(),
    }
}

fn simge() -> Option<&'static Pixmap> {
    static S: OnceLock<Option<Pixmap>> = OnceLock::new();
    S.get_or_init(|| Pixmap::decode_png(SIMGE).ok()).as_ref()
}

const LISANS: &str = "Özgür yazılımdır: GNU GPL 3.0 ya da sonraki sürümleri";

/// Adreslerin baştaki `https://` olmadan yazılışı.
const ADRESLER: [&str; 2] = [env!("CARGO_PKG_REPOSITORY"), "https://www.anadolupanteri.org.tr"];

const KW: f32 = 1080.0;
const KH: f32 = 600.0;

/// KAPAT düğmesi (kartın altında; `s`: 1920×1080'e göre ölçek).
pub fn kapat(w: f32, h: f32, s: f32) -> Rect {
    Rect::new(w / 2.0 - 160.0 * s, h / 2.0 + (KH / 2.0 - 124.0) * s, 320.0 * s, 92.0 * s)
}

pub fn ciz(c: &mut Canvas, w: f32, h: f32, s: f32) {
    let (x, y) = (w / 2.0 - KW / 2.0 * s, h / 2.0 - KH / 2.0 * s);
    c.rect(0.0, 0.0, w, h, hexa(0x000000, 0.7));
    c.rrect(x, y, KW * s, KH * s, 32.0 * s, hex(0x1B2433));
    c.rrect_stroke(x, y, KW * s, KH * s, 32.0 * s, 3.0 * s, hexa(0xFFFFFF, 0.5));
    let sol = 48.0 * s;
    if let Some(p) = simge() {
        let k = 200.0 * s / p.width() as f32;
        let boya = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
        c.pm.draw_pixmap(0, 0, p.as_ref(), &boya, Transform::from_row(k, 0.0, 0.0, k, x + sol, y + 56.0 * s), None);
    }
    let tx = x + 296.0 * s;
    let en = KW * s - 296.0 * s - sol;
    c.text(AD, tx, y + 82.0 * s, 60.0 * s, hex(0xFFFFFF), Align::Left);
    c.text(&surum(), tx, y + 144.0 * s, 32.0 * s, hex(0xFFD23F), Align::Left);
    let mut ty = y + 204.0 * s;
    let mut satir = String::new();
    for k in tanim().split(' ') {
        let yeni = if satir.is_empty() { k.to_string() } else { format!("{satir} {k}") };
        if c.text.measure(&yeni, 30.0 * s) > en && !satir.is_empty() {
            c.text(&satir, tx, ty, 30.0 * s, hex(0xFFFFFF), Align::Left);
            ty += 42.0 * s;
            satir = k.to_string();
        } else {
            satir = yeni;
        }
    }
    c.text(&satir, tx, ty, 30.0 * s, hex(0xFFFFFF), Align::Left);
    ty += 54.0 * s;
    for t in [LISANS, ADRESLER[0], ADRESLER[1]] {
        c.text(t.trim_start_matches("https://"), tx, ty, 24.0 * s, hexa(0xFFFFFF, 0.75), Align::Left);
        ty += 38.0 * s;
    }
    let k = kapat(w, h, s);
    c.rrect(k.x, k.y, k.w, k.h, 22.0 * s, hex(0x2563EB));
    c.rrect_stroke(k.x, k.y, k.w, k.h, 22.0 * s, 3.0 * s, hexa(0xFFFFFF, 0.7));
    c.text("KAPAT", k.cx(), k.cy(), 38.0 * s, hex(0xFFFFFF), Align::Center);
}
