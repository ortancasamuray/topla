//! Dövüşçü durumu ve hasar kuralları. Süreler zorluğa bağlıdır: `math_engine::Tempo`.

use crate::math_engine::Tempo;

pub const MAX_HP: f32 = 100.0;
/// Blok hasarı bu oranda azaltır.
pub const BLOCK_REDUCTION: f32 = 0.7;
/// Süper gücü dolduran üst üste doğru sayısı.
pub const COMBO_FOR_SUPER: u32 = 3;
/// İlk vuruşun değdiği an ve art arda vuruşların arası (saniye).
pub const IMPACT_AT: f32 = 0.22;
pub const KICK_GAP: f32 = 0.28;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttackKind {
    TripleKick,
    DoubleKick,
    LightHit,
    Special,
}

impl AttackKind {
    /// Cevaplama süresine göre saldırı türü.
    pub fn from_response(secs: f32, t: &Tempo) -> AttackKind {
        if secs < t.heavy {
            AttackKind::TripleKick
        } else if secs <= t.quick {
            AttackKind::DoubleKick
        } else {
            AttackKind::LightHit
        }
    }

    /// Art arda kaç vuruş yapılır (toplam hasar vuruşlara bölünür).
    pub fn hits(self) -> u32 {
        match self {
            AttackKind::TripleKick => 3,
            AttackKind::DoubleKick => 2,
            _ => 1,
        }
    }

    /// `i`. vuruşun rakibe değdiği an.
    pub fn impact_at(self, i: u32) -> f32 {
        IMPACT_AT + i as f32 * KICK_GAP
    }

    /// Canlandırmanın toplam süresi.
    pub fn duration(self) -> f32 {
        self.impact_at(self.hits() - 1) + 0.38
    }

    /// `t` anında (kaçıncı vuruş, ayağın/yumruğun uzaması 0..1).
    pub fn phase(self, t: f32) -> (u32, f32) {
        let last = self.hits() - 1;
        // Bir önceki vuruştan bu kadar sonra ayak geri çekilip yenisi başlar.
        let first_end = IMPACT_AT + 0.14;
        let i = if t < first_end { 0 } else { (1 + ((t - first_end) / KICK_GAP) as u32).min(last) };
        let start = if i == 0 { 0.0 } else { first_end + (i - 1) as f32 * KICK_GAP };
        let out = ((t - start) / if i == 0 { 0.2 } else { 0.1 }).clamp(0.0, 1.0);
        let back = if i == last { (1.0 - (t - self.impact_at(last) - 0.16) / 0.2).clamp(0.0, 1.0) } else { 1.0 };
        (i, out.min(back))
    }

    pub fn base_damage(self) -> f32 {
        match self {
            AttackKind::TripleKick => 18.0,
            AttackKind::DoubleKick => 12.0,
            AttackKind::LightHit => 7.0,
            AttackKind::Special => 28.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AttackKind::TripleKick => "ÜÇLÜ TEKME",
            AttackKind::DoubleKick => "ÇİFT TEKME",
            AttackKind::LightHit => "HAFİF VURUŞ",
            AttackKind::Special => "ENERJİ DALGASI",
        }
    }
}

pub fn damage(kind: AttackKind, blocked: bool) -> f32 {
    let d = kind.base_damage();
    if blocked {
        (d * (1.0 - BLOCK_REDUCTION)).round()
    } else {
        d
    }
}

/// Toplam hasarın `i`. vuruşa düşen payı; payların toplamı `damage` eder.
pub fn hit_damage(kind: AttackKind, blocked: bool, i: u32) -> f32 {
    let (d, n) = (damage(kind, blocked), kind.hits() as f32);
    (d * (i + 1) as f32 / n).round() - (d * i as f32 / n).round()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    Idle,
    /// Doğru cevap verildi, blok penceresi boyunca güç toplanıyor.
    WindUp(AttackKind),
    Attack(AttackKind),
    Block,
    Hit,
    Stunned,
    Special,
    Victory,
    Ko,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub correct: u32,
    pub wrong: u32,
    pub best_streak: u32,
    pub specials: u32,
    pub fastest: Option<f32>,
    /// Bu oyuncunun yanlış yaptığı gerçekler (a, b), tekrarsız.
    pub missed: Vec<(u32, u32)>,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub hp: f32,
    /// Can çubuğunda geriden gelen beyaz iz.
    pub shown_hp: f32,
    pub super_meter: u32,
    pub streak: u32,
    pub stun: f32,
    pub pose: Pose,
    pub pose_t: f32,
    pose_dur: f32,
    pub round_wins: u32,
    pub flash: f32,
    pub stats: Stats,
}

impl Default for Fighter {
    fn default() -> Self {
        Self::new()
    }
}

impl Fighter {
    pub fn new() -> Self {
        Self {
            hp: MAX_HP,
            shown_hp: MAX_HP,
            super_meter: 0,
            streak: 0,
            stun: 0.0,
            pose: Pose::Idle,
            pose_t: 0.0,
            pose_dur: 0.0,
            round_wins: 0,
            flash: 0.0,
            stats: Stats::default(),
        }
    }

    pub fn reset_match(&mut self) {
        *self = Self::new();
    }

    pub fn reset_round(&mut self) {
        self.hp = MAX_HP;
        self.shown_hp = MAX_HP;
        self.super_meter = 0;
        self.streak = 0;
        self.stun = 0.0;
        self.flash = 0.0;
        self.set_pose(Pose::Idle, 0.0);
    }

    /// `dur` 0 ise poz bir sonraki değişikliğe kadar kalır.
    pub fn set_pose(&mut self, pose: Pose, dur: f32) {
        self.pose = pose;
        self.pose_t = 0.0;
        self.pose_dur = dur;
    }

    pub fn update(&mut self, dt: f32) {
        self.pose_t += dt;
        if self.stun > 0.0 {
            self.stun = (self.stun - dt).max(0.0);
        }
        if self.pose_dur > 0.0 && self.pose_t >= self.pose_dur {
            let next = if self.stun > 0.0 { Pose::Stunned } else { Pose::Idle };
            self.set_pose(next, 0.0);
        }
        if self.pose == Pose::Stunned && self.stun <= 0.0 {
            self.set_pose(Pose::Idle, 0.0);
        }
        self.flash = (self.flash - dt * 3.0).max(0.0);
        if self.shown_hp > self.hp {
            self.shown_hp = (self.shown_hp - 35.0 * dt).max(self.hp);
        } else {
            self.shown_hp = self.hp;
        }
    }

    pub fn is_stunned(&self) -> bool {
        self.stun > 0.0
    }

    pub fn super_ready(&self) -> bool {
        self.super_meter >= COMBO_FOR_SUPER
    }

    pub fn register_correct(&mut self, secs: f32) {
        self.streak += 1;
        self.super_meter = (self.super_meter + 1).min(COMBO_FOR_SUPER);
        self.stats.correct += 1;
        self.stats.best_streak = self.stats.best_streak.max(self.streak);
        self.stats.fastest = Some(self.stats.fastest.map_or(secs, |f| f.min(secs)));
    }

    pub fn register_wrong(&mut self, fact_key: (u32, u32), stun: f32) {
        self.streak = 0;
        // Dolmuş süper güç kaybolmaz; dolmamışsa seri bozulur.
        if !self.super_ready() {
            self.super_meter = 0;
        }
        self.stun = stun;
        self.stats.wrong += 1;
        if !self.stats.missed.contains(&fact_key) {
            self.stats.missed.push(fact_key);
        }
        self.set_pose(Pose::Stunned, 0.0);
    }

    /// Hasar uygular; can bittiyse `true`.
    pub fn take_damage(&mut self, amount: f32) -> bool {
        self.hp = (self.hp - amount).max(0.0);
        self.flash = 1.0;
        self.hp <= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saldiri_turu_hiza_gore() {
        use crate::math_engine::Difficulty;
        let kind = |d: Difficulty, secs| AttackKind::from_response(secs, &d.tempo());
        assert_eq!(kind(Difficulty::Kolay, 0.9), AttackKind::TripleKick);
        assert_eq!(kind(Difficulty::Kolay, 3.0), AttackKind::DoubleKick);
        assert_eq!(kind(Difficulty::Kolay, 4.2), AttackKind::LightHit);
        assert_eq!(kind(Difficulty::Orta, 4.2), AttackKind::DoubleKick);
        assert_eq!(kind(Difficulty::Zor, 4.2), AttackKind::TripleKick);
    }

    #[test]
    fn coklu_tekmenin_toplam_hasari_degismez() {
        for kind in [AttackKind::TripleKick, AttackKind::DoubleKick, AttackKind::LightHit] {
            for blocked in [false, true] {
                let parts: Vec<f32> = (0..kind.hits()).map(|i| hit_damage(kind, blocked, i)).collect();
                assert_eq!(parts.iter().sum::<f32>(), damage(kind, blocked));
                assert!(parts.iter().all(|&d| d >= 1.0), "{kind:?} {parts:?}");
            }
        }
    }

    #[test]
    fn her_vurusta_ayak_uzanmis() {
        for kind in [AttackKind::TripleKick, AttackKind::DoubleKick, AttackKind::LightHit] {
            for i in 0..kind.hits() {
                assert_eq!(kind.phase(kind.impact_at(i)), (i, 1.0));
            }
            assert!(kind.phase(kind.duration()).1 < 0.01);
        }
    }

    #[test]
    fn blok_yuzde_yetmis_azaltir() {
        assert_eq!(damage(AttackKind::TripleKick, false), 18.0);
        assert_eq!(damage(AttackKind::TripleKick, true), 5.0);
        assert_eq!(damage(AttackKind::DoubleKick, true), 4.0);
    }

    #[test]
    fn uc_dogru_super_doldurur_yanlis_sifirlar() {
        let mut f = Fighter::new();
        f.register_correct(1.0);
        f.register_correct(1.0);
        f.register_wrong((7, 8), 1.5);
        assert_eq!(f.super_meter, 0);
        assert!(f.is_stunned());
        for _ in 0..3 {
            f.register_correct(1.0);
        }
        assert!(f.super_ready());
        f.register_wrong((7, 8), 1.5);
        assert!(f.super_ready(), "dolu süper güç yanlışla gitmemeli");
        assert_eq!(f.stats.missed, vec![(7, 8)]);
    }

    #[test]
    fn sersemleme_bitince_bekleme_pozu() {
        let mut f = Fighter::new();
        f.register_wrong((2, 3), 1.5);
        for _ in 0..16 {
            f.update(0.1);
        }
        assert!(!f.is_stunned());
        assert_eq!(f.pose, Pose::Idle);
    }
}
