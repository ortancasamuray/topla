//! Hazır çizilmiş (PNG) dövüşçü görselleri.
//!
//! `karakter/` altındaki her dizin seçilebilen bir karakterdir; her pozda bir PNG
//! (`bekleme.png` zorunlu, diğerleri yoksa `bekleme` kullanılır). Görseller
//! sağa bakar, düz yeşil (#00FF00) zemin üzerindedir. Yüklerken:
//!
//! 1. yeşil zemin saydamlaştırılır, kenarlardaki yeşil taşma temizlenir;
//! 2. görsel, saydam olmayan alana kırpılır; alt kenar = ayak tabanı;
//! 3. yatay çapa, alttaki %6'lık şeritteki (yere basan ayaklar) piksellerin
//!    ortalamasıdır;
//! 4. tuval BGRA düzeninde olduğundan R/B takas edilir.
//!
//! Ölçek, `bekleme` pozunun yüksekliğinden bulunur ve bütün pozlara aynı
//! uygulanır: karakter pozdan poza büyüyüp küçülmez.
//!
//! Arama sırası: `$TOPLA_KARAKTER`, `~/.local/share/topla/karakter`,
//! `/usr/share/topla/karakter`, `./assets/karakter`. Yeni karakter eklemek
//! için bu dizinlerden birine bir alt dizin koymak yeter (o dizin ötekilerin
//! yerine geçer).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use crate::combat::{AttackKind, Pose};

const POSES: [&str; 12] = ["bekleme", "hazirlik", "tekme", "tekme2", "ucantekme", "yumruk", "blok", "darbe", "sersem", "ozel", "zafer", "yorgun"];

/// Pozun `t` anındaki görseli: çoklu tekmede her vuruşun karesi ayrıdır, arada
/// ayak geri çekilir (`hazirlik`).
pub fn pose_file(p: Pose, t: f32) -> &'static str {
    match p {
        Pose::Idle => "bekleme",
        Pose::WindUp(_) => "hazirlik",
        Pose::Attack(AttackKind::LightHit) => "yumruk",
        Pose::Attack(kind) => match kind.phase(t) {
            (1.., ext) if ext < 0.6 && t < kind.impact_at(kind.hits() - 1) => "hazirlik",
            (0, _) => "tekme",
            (1, _) => "tekme2",
            _ => "ucantekme",
        },
        Pose::Block => "blok",
        Pose::Hit => "darbe",
        Pose::Stunned => "sersem",
        Pose::Special => "ozel",
        Pose::Victory => "zafer",
        Pose::Ko => "yorgun",
    }
}

/// Eksik pozun yerine sırayla denenecek pozlar (sonuncusu her zaman `bekleme`).
fn fallbacks(name: &str) -> &'static [&'static str] {
    match name {
        "yumruk" | "tekme2" => &["tekme", "bekleme"],
        "ucantekme" => &["ozel", "tekme", "bekleme"],
        "darbe" => &["sersem", "bekleme"],
        "sersem" => &["darbe", "bekleme"],
        "yorgun" => &["sersem", "darbe", "bekleme"],
        _ => &["bekleme"],
    }
}

struct Raw {
    pm: Pixmap,
    /// Ayakların yatay ortası (piksel, kırpılmış görselde).
    anchor_x: f32,
}

pub struct Placed<'a> {
    pub pm: &'a Pixmap,
    /// Görselin sol üst köşesinin, çapa noktasına göre konumu.
    pub dx: f32,
    pub dy: f32,
}

pub struct SpriteSet {
    raw: HashMap<&'static str, Raw>,
    ref_h: f32,
    scaled: HashMap<(&'static str, u32, bool), (Pixmap, f32)>,
}

/// Yeşil zemini saydamlaştırır (girdi düz RGBA, çıktı ön-çarpılmış BGRA).
fn key_green(pm: &mut Pixmap) {
    for px in pm.data_mut().chunks_exact_mut(4) {
        // Görsel zaten saydamsa ön-çarpımı geri al.
        let a0 = px[3] as f32 / 255.0;
        if a0 <= 0.0 {
            px.copy_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        let (mut r, mut g, mut b) = (px[0] as f32 / a0, px[1] as f32 / a0, px[2] as f32 / a0);
        let m = r.max(b);
        let d = g - m;
        let mut a = a0;
        if g > 100.0 && d > 30.0 {
            a *= (1.0 - (d - 30.0) / 70.0).clamp(0.0, 1.0);
        }
        if d > 0.0 {
            // Kenarlardaki yeşil yansımayı bastır.
            g = g.min(m + 10.0);
        }
        r = r.min(255.0);
        b = b.min(255.0);
        px[0] = (b * a) as u8;
        px[1] = (g.min(255.0) * a) as u8;
        px[2] = (r * a) as u8;
        px[3] = (a * 255.0) as u8;
    }
}

fn crop(pm: &Pixmap) -> Option<Raw> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let d = pm.data();
    let solid = |x: usize, y: usize| d[(y * w + x) * 4 + 3] > 24;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if solid(x, y) {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if x0 > x1 || y0 > y1 {
        return None;
    }
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let band = (ch as f32 * 0.06).max(2.0) as usize;
    let (mut sum, mut n) = (0.0f64, 0u32);
    for y in (y1 + 1).saturating_sub(band)..=y1 {
        for x in x0..=x1 {
            if solid(x, y) {
                sum += (x - x0) as f64;
                n += 1;
            }
        }
    }
    let anchor_x = if n > 0 { (sum / n as f64) as f32 } else { cw as f32 / 2.0 };
    let mut out = Pixmap::new(cw as u32, ch as u32)?;
    let od = out.data_mut();
    for y in 0..ch {
        let s = ((y0 + y) * w + x0) * 4;
        od[y * cw * 4..(y + 1) * cw * 4].copy_from_slice(&d[s..s + cw * 4]);
    }
    Some(Raw { pm: out, anchor_x })
}

impl SpriteSet {
    pub fn load(dir: &Path) -> Option<Self> {
        let mut raw = HashMap::new();
        for name in POSES {
            let path = dir.join(format!("{name}.png"));
            let Ok(bytes) = std::fs::read(&path) else { continue };
            match Pixmap::decode_png(&bytes) {
                Ok(mut pm) => {
                    key_green(&mut pm);
                    if let Some(r) = crop(&pm) {
                        raw.insert(name, r);
                    }
                }
                Err(e) => eprintln!("topla: {} okunamadı: {e}", path.display()),
            }
        }
        let ref_h = raw.get("bekleme")?.pm.height() as f32;
        Some(Self { raw, ref_h, scaled: HashMap::new() })
    }

    /// Eksik oyuncunun görselleri: `to_orange` ise mavi baskın pikseller
    /// turuncuya, değilse doygun turuncu/kırmızı pikseller maviye çevrilir.
    /// Ten rengi doygunluğu düşük olduğu için korunur.
    fn recolored(&self, to_orange: bool) -> Self {
        let mut raw = HashMap::new();
        for (k, r) in &self.raw {
            let mut pm = r.pm.clone();
            for px in pm.data_mut().chunks_exact_mut(4) {
                // BGRA: px[0] mavi, px[2] kırmızı
                let (b, g, rr) = (px[0] as i32, px[1] as i32, px[2] as i32);
                let hit = if to_orange { b > rr + 30 && b > g + 10 } else { rr > g + 95 && rr > b + 120 };
                if hit {
                    px.swap(0, 2);
                }
            }
            raw.insert(*k, Raw { pm, anchor_x: r.anchor_x });
        }
        Self { raw, ref_h: self.ref_h, scaled: HashMap::new() }
    }

    /// Pozun, `height` boyuna ölçeklenmiş (ve gerekirse aynalanmış) hâli.
    pub fn get(&mut self, pose: Pose, t: f32, height: f32, mirror: bool) -> Option<Placed<'_>> {
        let want = pose_file(pose, t);
        let name = std::iter::once(want).chain(fallbacks(want).iter().copied()).find(|n| self.raw.contains_key(n))?;
        let raw = self.raw.get(name)?;
        let hk = height.round().max(1.0) as u32;
        let key = (name, hk, mirror);
        if !self.scaled.contains_key(&key) {
            if self.scaled.len() > 96 {
                self.scaled.clear();
            }
            let s = hk as f32 / self.ref_h;
            let w = ((raw.pm.width() as f32 * s).ceil() as u32).max(1);
            let h = ((raw.pm.height() as f32 * s).ceil() as u32).max(1);
            let mut pm = Pixmap::new(w, h)?;
            let tr = if mirror { Transform::from_row(-s, 0.0, 0.0, s, w as f32, 0.0) } else { Transform::from_scale(s, s) };
            let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
            pm.draw_pixmap(0, 0, raw.pm.as_ref(), &paint, tr, None);
            let ax = if mirror { w as f32 - raw.anchor_x * s } else { raw.anchor_x * s };
            self.scaled.insert(key, (pm, ax));
        }
        let (pm, ax) = self.scaled.get(&key)?;
        Some(Placed { pm, dx: -ax, dy: -(pm.height() as f32) })
    }
}

fn search_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(d) = std::env::var_os("TOPLA_KARAKTER") {
        v.push(PathBuf::from(d));
    }
    if let Some(h) = std::env::var_os("HOME") {
        v.push(PathBuf::from(h).join(".local/share/topla/karakter"));
    }
    v.push(PathBuf::from("/usr/share/topla/karakter"));
    v.push(PathBuf::from("assets/karakter"));
    v
}

/// Paketle gelen karakterler, seçim ekranındaki sırayla: (dizin, ad).
const KNOWN: [(&str, &str); 4] = [
    ("karateci", "KARATECİ"),
    ("tekvandocu", "TEKVANDOCU"),
    ("karateci-mavi", "MAVİ KARATECİ"),
    ("tekvandocu-mavi", "MAVİ TEKVANDOCU"),
];

/// Seçim kaydı yoksa oyuncuların başladığı karakterler.
pub const DEFAULTS: [&str; 2] = ["karateci", "tekvandocu"];

/// Seçilebilecek bir karakter.
pub struct Character {
    /// Dizin adı; seçim bununla hatırlanır.
    pub id: String,
    pub name: String,
    pub set: SpriteSet,
}

/// Karakterleri bulur: arama dizinlerinden, içinde en az bir karakter olan
/// ilkinin her alt dizini bir karakterdir. Hiç yoksa liste boştur (geometrik
/// çizim); tek karakter varsa rakibi renk çevrimiyle üretilir.
pub fn load_all() -> Vec<Character> {
    for base in search_dirs() {
        let Ok(entries) = std::fs::read_dir(&base) else { continue };
        let mut ids: Vec<String> = entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        let order = |id: &str| KNOWN.iter().position(|k| k.0 == id).unwrap_or(KNOWN.len());
        ids.sort_by(|a, b| order(a).cmp(&order(b)).then_with(|| a.cmp(b)));
        let mut list: Vec<Character> = ids
            .into_iter()
            .filter_map(|id| {
                let set = SpriteSet::load(&base.join(&id))?;
                let name = KNOWN.iter().find(|k| k.0 == id).map_or_else(|| id.replace(['-', '_'], " "), |k| k.1.to_string());
                Some(Character { id, name, set })
            })
            .collect();
        if list.is_empty() {
            continue;
        }
        if list.len() == 1 {
            let c = &list[0];
            let twin = Character { id: format!("{}-esi", c.id), name: format!("{} 2", c.name), set: c.set.recolored(c.id != "oyuncu2") };
            list.push(twin);
        }
        eprintln!("topla: karakter görselleri {} ({} karakter)", base.display(), list.len());
        return list;
    }
    Vec::new()
}

/// Kayıtlı (yoksa varsayılan) seçimi listedeki sıralara çevirir. İki oyuncu
/// aynı karakteri alamaz.
pub fn initial_pick(ids: &[String], saved: &[String]) -> [usize; 2] {
    let find = |id: &str| ids.iter().position(|i| i == id);
    let mut pick = [0usize; 2];
    for p in 0..2 {
        let taken = (p == 1).then_some(pick[0]);
        let want = saved.get(p).and_then(|s| find(s)).filter(|&i| Some(i) != taken);
        let def = || find(DEFAULTS[p]).filter(|&i| Some(i) != taken);
        pick[p] = want.or_else(def).or_else(|| (0..ids.len()).find(|&i| Some(i) != taken)).unwrap_or(p);
    }
    pick
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iki_oyuncu_ayni_karakteri_alamaz() {
        let ids: Vec<String> = KNOWN.iter().map(|k| k.0.to_string()).collect();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let name = |p: [usize; 2]| [ids[p[0]].as_str(), ids[p[1]].as_str()];
        assert_eq!(name(initial_pick(&ids, &[])), DEFAULTS);
        assert_eq!(name(initial_pick(&ids, &s(&["karateci-mavi", "karateci"]))), ["karateci-mavi", "karateci"]);
        for saved in [s(&["karateci", "karateci"]), s(&[DEFAULTS[1]]), s(&["silinmis", "karateci"])] {
            let p = initial_pick(&ids, &saved);
            assert_ne!(p[0], p[1], "{saved:?}");
        }
        assert_eq!(initial_pick(&s(&["a", "b"]), &[]), [0, 1]);
    }

    /// Paketteki her karakterin temel pozları vardır.
    #[test]
    fn paketteki_karakterler_eksiksiz() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/karakter");
        for (id, _) in KNOWN {
            let set = SpriteSet::load(&base.join(id)).unwrap_or_else(|| panic!("{id} yok"));
            for pose in ["bekleme", "tekme", "sersem", "ozel"] {
                assert!(set.raw.contains_key(pose), "{id}/{pose}");
            }
        }
    }

    #[test]
    fn yesil_zemin_saydam_karakter_kalir() {
        let mut pm = Pixmap::new(10, 10).unwrap();
        pm.fill(tiny_skia::Color::from_rgba8(0, 255, 0, 255));
        // 3×6'lık "karakter": kobalt mavi
        for y in 3..9 {
            for x in 4..7 {
                let i = (y * 10 + x) * 4;
                pm.data_mut()[i..i + 4].copy_from_slice(&[0, 0x77, 0xFF, 255]);
            }
        }
        key_green(&mut pm);
        assert_eq!(pm.data()[3], 0, "zemin saydam olmalı");
        let r = crop(&pm).unwrap();
        assert_eq!((r.pm.width(), r.pm.height()), (3, 6));
        assert!((r.anchor_x - 1.0).abs() < 0.01);
        // BGRA: ilk bayt mavi
        assert_eq!(&r.pm.data()[0..4], &[0xFF, 0x77, 0, 255]);
    }
}
