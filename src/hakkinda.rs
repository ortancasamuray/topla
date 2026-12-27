//! Hakkında kartı: menünün üstünde açılır. Adresler yalnız yazıdır: oyun tam
//! ekrandır ve Öğrenci Modu'nda da çalışır, tarayıcı açılmaz.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

use bacak_dil::{tr, trf, DILLER};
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
        Some(r) => trf("Sürüm {}", &[&format!("{}-{r}", env!("CARGO_PKG_VERSION"))]),
        None => trf("Sürüm {}", &[&env!("CARGO_PKG_VERSION")]),
    }
}

/// Masaüstü dosyasındaki açıklama (çevirisi aynı katalog yazısıdır).
const TANIM: &str = "İki kişilik, dokunmatik tahta için toplama dövüşü oyunu";

fn simge() -> Option<&'static Pixmap> {
    static S: OnceLock<Option<Pixmap>> = OnceLock::new();
    S.get_or_init(|| Pixmap::decode_png(SIMGE).ok()).as_ref()
}

const LISANS: &str = "Özgür yazılımdır: GNU GPL 3.0 ya da sonraki sürümleri";

/// Adreslerin baştaki `https://` olmadan yazılışı.
const ADRESLER: [&str; 2] = [env!("CARGO_PKG_REPOSITORY"), "https://www.anadolupanteri.org.tr"];

const KW: f32 = 1080.0;
const KH: f32 = 600.0;

/// Dil listesi açık mı (kartın yerine çizilir).
static DILLER_ACIK: AtomicBool = AtomicBool::new(false);
const DH: f32 = 820.0;
const SUTUN: usize = 4;

/// KAPAT düğmesi (kartın altında; `s`: 1920×1080'e göre ölçek).
fn kapat(w: f32, h: f32, s: f32) -> Rect {
    if DILLER_ACIK.load(Relaxed) {
        return Rect::new(w / 2.0 - 160.0 * s, h / 2.0 + (DH / 2.0 - 116.0) * s, 320.0 * s, 92.0 * s);
    }
    Rect::new(w / 2.0 + 20.0 * s, h / 2.0 + (KH / 2.0 - 124.0) * s, 400.0 * s, 92.0 * s)
}

fn dil_dugmesi(w: f32, h: f32, s: f32) -> Rect {
    let k = kapat(w, h, s);
    Rect::new(w / 2.0 - 420.0 * s, k.y, k.w, k.h)
}

/// Listedeki `i`. dilin düğmesi; 0 sistem dilidir.
fn dil_yeri(i: usize, w: f32, h: f32, s: f32) -> Rect {
    let (dw, dh) = (250.0, 76.0);
    let x = (i % SUTUN) as f32 * (dw + 12.0) - (SUTUN as f32 * (dw + 12.0) - 12.0) / 2.0;
    let y = (i / SUTUN) as f32 * (dh + 12.0) - DH / 2.0 + 44.0;
    Rect::new(w / 2.0 + x * s, h / 2.0 + y * s, dw * s, dh * s)
}

/// Karta dokunuldu; kart kapanacaksa `true`.
pub fn dokun(w: f32, h: f32, s: f32, x: f32, y: f32) -> bool {
    let icinde = |r: Rect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
    if DILLER_ACIK.load(Relaxed) {
        let secilen = (0..=DILLER.len()).find(|&i| icinde(dil_yeri(i, w, h, s)));
        if let Some(i) = secilen {
            bacak_dil::sec(if i == 0 { "" } else { DILLER[i - 1].0 });
        }
        if secilen.is_some() || icinde(kapat(w, h, s)) {
            DILLER_ACIK.store(false, Relaxed);
        }
        return false;
    }
    if icinde(dil_dugmesi(w, h, s)) {
        DILLER_ACIK.store(true, Relaxed);
        return false;
    }
    icinde(kapat(w, h, s))
}

fn dugme(c: &mut Canvas, k: Rect, yazi: &str, px: f32, renk: u32, s: f32) {
    c.rrect(k.x, k.y, k.w, k.h, 22.0 * s, hex(renk));
    c.rrect_stroke(k.x, k.y, k.w, k.h, 22.0 * s, 3.0 * s, hexa(0xFFFFFF, 0.7));
    c.text(yazi, k.cx(), k.cy(), px * s, hex(0xFFFFFF), Align::Center);
}

fn diller_ciz(c: &mut Canvas, w: f32, h: f32, s: f32) {
    let (x, y) = (w / 2.0 - KW / 2.0 * s, h / 2.0 - DH / 2.0 * s);
    c.rect(0.0, 0.0, w, h, hexa(0x000000, 0.7));
    c.rrect(x, y, KW * s, DH * s, 32.0 * s, hex(0x1B2433));
    c.rrect_stroke(x, y, KW * s, DH * s, 32.0 * s, 3.0 * s, hexa(0xFFFFFF, 0.5));
    let secili = bacak_dil::secili();
    for i in 0..=DILLER.len() {
        let (kod, ad) = if i == 0 { ("", "Sistem dili") } else { DILLER[i - 1] };
        dugme(c, dil_yeri(i, w, h, s), ad, 28.0, if kod == secili { 0x2563EB } else { 0x334155 }, s);
    }
    dugme(c, kapat(w, h, s), "KAPAT", 38.0, 0x475569, s);
}

pub fn ciz(c: &mut Canvas, w: f32, h: f32, s: f32) {
    if DILLER_ACIK.load(Relaxed) {
        return diller_ciz(c, w, h, s);
    }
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
    for satir in c.text.wrap(tr(TANIM), 30.0 * s, en) {
        c.text(&satir, tx, ty, 30.0 * s, hex(0xFFFFFF), Align::Left);
        ty += 42.0 * s;
    }
    ty += 12.0 * s;
    for t in [LISANS, ADRESLER[0], ADRESLER[1]] {
        c.text(t.trim_start_matches("https://"), tx, ty, 24.0 * s, hexa(0xFFFFFF, 0.75), Align::Left);
        ty += 38.0 * s;
    }
    dugme(c, dil_dugmesi(w, h, s), &format!("Dil / Language: {}", bacak_dil::etkin_ad()), 26.0, 0x334155, s);
    dugme(c, kapat(w, h, s), "KAPAT", 38.0, 0x2563EB, s);
}
