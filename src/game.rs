//! Oyun durum makinesi.
//!
//! ```text
//! Menu ──(zorluk)──► Select ──(DÖVÜŞ!)──► RoundStart ──(2.4 sn)──► Fighting ◄──────────────┐
//!   ▲                        ▲                    │  │                    │
//!   │                        │       (ÖZEL düğmesi)  │ (can 0 / süre bitti)│
//!   │                        │                    ▼  ▼                    │
//!   │                        │          SpecialAttack──(can kaldı)────────┘
//!   │                        │                    │ (can 0)
//!   │                        │                    ▼
//!   │                        └──(kimse 2 tur almadı)── RoundEnd
//!   │                                                 │ (biri 2 tur aldı)
//!   └──────────(MENÜ)──── MatchOver ◄─────────────────┘
//!                           │ (TEKRAR OYNA) ──► RoundStart
//! ```
//!
//! `Fighting` içinde her soru kendi küçük döngüsünden geçer (`Exchange`):
//! `Asking → BlockWindow → Impact → Pause → Asking …`

use bacak_dil::trt;
use crate::combat::{self, AttackKind, Fighter, Pose};
use crate::input::Side;
use crate::math_engine::{Difficulty, MathEngine, Question, Tempo};
use crate::sound::{praise, round_phrase, Cue, Sfx};
use crate::ui::Layout;

pub const WINS_NEEDED: u32 = 2;
pub const ROUND_START_TIME: f32 = 2.4;
pub const ROUND_END_TIME: f32 = 3.4;
pub const SPECIAL_CHARGE: f32 = 0.35;
pub const SPECIAL_HIT_AT: f32 = 0.95;
pub const SPECIAL_TIME: f32 = 1.6;
/// Maç sonu düğmeleri bu süreden önce dokunuşa kapalı (yanlışlıkla basma).
pub const OVER_LOCK: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Menu,
    /// Karakter seçimi (zorluk seçildikten sonra, `Game::difficulty`).
    Select,
    RoundStart { t: f32 },
    Fighting,
    SpecialAttack { attacker: usize, t: f32, applied: bool },
    RoundEnd { t: f32, winner: Option<usize> },
    MatchOver { winner: usize, t: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exchange {
    /// Soru ekranda, iki oyuncu da cevaplayabilir.
    Asking,
    /// Biri doğru cevapladı; rakip `left` saniye içinde doğru cevaplarsa bloklar.
    BlockWindow { attacker: usize, kind: AttackKind, left: f32, blocked: bool },
    /// Saldırı canlandırması; `hits` vuruş değdi (her biri `impact_at` anında).
    Impact { attacker: usize, kind: AttackKind, blocked: bool, t: f32, hits: u32 },
    /// Yeni sorudan önce kısa nefes.
    Pause { left: f32 },
}

#[derive(Clone, Debug)]
pub enum EffectKind {
    Text { text: String, size: f32, color: u32 },
    Burst { color: u32, radius: f32 },
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub kind: EffectKind,
    pub x: f32,
    pub y: f32,
    pub t: f32,
    pub dur: f32,
}

pub const P_COLORS: [u32; 2] = [0x2F80ED, 0xF2552C];
pub const P_NAMES: [&str; 2] = ["1. OYUNCU", "2. OYUNCU"];

pub struct Game {
    pub state: State,
    pub exchange: Exchange,
    pub difficulty: Difficulty,
    pub engine: MathEngine,
    pub fighters: [Fighter; 2],
    pub question: Option<Question>,
    /// Soru başladığından beri geçen süre (hız bonusu için).
    pub q_elapsed: f32,
    q_reported: bool,
    any_wrong: bool,
    /// Bu soruda yanlış yapan oyuncu sonradan bilse de yalnız HAFİF VURUŞ yapar.
    wrong_now: [bool; 2],
    /// Bu soruyu doğru cevaplamış ve düğmeleri kilitli oyuncular.
    pub answered: [bool; 2],
    pub round: u32,
    pub round_timer: f32,
    pub effects: Vec<Effect>,
    pub shake: f32,
    pub time: f32,
    /// Basılan düğmenin kısa parlaması: (kalan süre, doğru mu).
    pub button_flash: [[(f32, bool); 4]; 2],
    /// MENÜ düğmesine ilk dokunuştan sonra onay için kalan süre.
    pub pause_armed: f32,
    /// Seçilebilen karakterlerin adları; boşsa seçim ekranı atlanır.
    pub roster: Vec<String>,
    /// Oyuncuların karakteri (`roster` sırası); ikisi hep farklıdır.
    pub pick: [usize; 2],
    pub layout: Layout,
    pub quit: bool,
    /// Menüde Hakkında kartı açık.
    pub about: bool,
    /// Çalınması istenen sesler; ana döngü her karede boşaltır.
    pub cues: Vec<Cue>,
    /// Menüdeki SES düğmesi.
    pub sound_on: bool,
    seed: u64,
    /// Oyuncunun son cevabı yanlış mıydı ("İşte böyle!" övgüsü için).
    last_wrong: [bool; 2],
    praise_n: u32,
}

impl Game {
    pub fn new(layout: Layout, seed: u64) -> Self {
        Self {
            state: State::Menu,
            exchange: Exchange::Asking,
            difficulty: Difficulty::Kolay,
            engine: MathEngine::new(Difficulty::Kolay, seed),
            fighters: [Fighter::new(), Fighter::new()],
            question: None,
            q_elapsed: 0.0,
            q_reported: true,
            any_wrong: false,
            wrong_now: [false; 2],
            answered: [false; 2],
            round: 1,
            round_timer: Difficulty::Kolay.tempo().round,
            effects: Vec::new(),
            shake: 0.0,
            time: 0.0,
            button_flash: [[(0.0, false); 4]; 2],
            pause_armed: 0.0,
            roster: Vec::new(),
            pick: [0, 1],
            layout,
            quit: false,
            about: false,
            cues: Vec::new(),
            sound_on: true,
            seed,
            last_wrong: [false; 2],
            praise_n: 0,
        }
    }

    // ───────────────────────── geçişler ─────────────────────────

    /// Seçili zorluğun süreleri.
    pub fn tempo(&self) -> Tempo {
        self.difficulty.tempo()
    }

    /// Zorluk seçildi: karakter seçimine, seçenek yoksa doğrudan maça geçer.
    pub fn choose_mode(&mut self, d: Difficulty) {
        if self.roster.len() < 2 {
            self.start_match(d);
        } else {
            self.difficulty = d;
            self.state = State::Select;
        }
    }

    /// Oyuncu `p`, `i`. karakteri ister; rakipteki karakter alınamaz.
    pub fn choose(&mut self, p: usize, i: usize) {
        if i < self.roster.len() && self.pick[1 - p] != i && self.pick[p] != i {
            self.pick[p] = i;
            self.sfx(Sfx::Tap);
        }
    }

    pub fn start_match(&mut self, d: Difficulty) {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.difficulty = d;
        self.engine = MathEngine::new(d, self.seed);
        for f in &mut self.fighters {
            f.reset_match();
        }
        self.round = 1;
        self.begin_round();
    }

    fn begin_round(&mut self) {
        for f in &mut self.fighters {
            f.reset_round();
        }
        self.round_timer = self.tempo().round;
        self.last_wrong = [false; 2];
        self.question = None;
        self.q_reported = true;
        self.answered = [false; 2];
        self.effects.clear();
        self.exchange = Exchange::Asking;
        self.state = State::RoundStart { t: 0.0 };
        let last = self.fighters.iter().all(|f| f.round_wins == WINS_NEEDED - 1);
        self.say(round_phrase(self.round, last));
    }

    fn sfx(&mut self, s: Sfx) {
        self.cues.push(Cue::Sfx(s));
    }

    fn say(&mut self, text: &'static str) {
        self.cues.push(Cue::Say(text));
    }

    pub fn go_menu(&mut self) {
        self.close_question(None);
        self.state = State::Menu;
        self.effects.clear();
        self.pause_armed = 0.0;
        for f in &mut self.fighters {
            f.reset_match();
        }
    }

    fn new_question(&mut self) {
        self.question = Some(self.engine.next_question());
        self.q_elapsed = 0.0;
        self.q_reported = false;
        self.any_wrong = false;
        self.wrong_now = [false; 2];
        self.answered = [false; 2];
        self.exchange = Exchange::Asking;
    }

    /// Soruyu kapatır. `Some(ok)`: sonuç bildirilir; `None`: soru yarıda kaldı.
    fn close_question(&mut self, resolved: Option<bool>) {
        if self.q_reported {
            return;
        }
        self.q_reported = true;
        if let Some(q) = &self.question {
            match resolved {
                Some(ok) => self.engine.report(q.fact, ok && !self.any_wrong),
                None if self.any_wrong => self.engine.report(q.fact, false),
                None => self.engine.requeue(q.fact),
            }
        }
    }

    fn end_round(&mut self, winner: Option<usize>) {
        self.close_question(None);
        for f in &mut self.fighters {
            f.stun = 0.0;
        }
        self.sfx(Sfx::Ko);
        match winner {
            Some(w) => {
                self.fighters[w].round_wins += 1;
                self.fighters[w].set_pose(Pose::Victory, 0.0);
                self.fighters[1 - w].set_pose(Pose::Ko, 0.0);
                // Maçı bitiren turda "kazandı" anonsu maç sonunda yapılır.
                if self.fighters[w].round_wins < WINS_NEEDED {
                    self.say(if w == 0 { "Birinci oyuncu turu aldı" } else { "İkinci oyuncu turu aldı" });
                }
            }
            None => {
                for f in &mut self.fighters {
                    f.set_pose(Pose::Idle, 0.0);
                }
                self.say("Berabere!");
            }
        }
        self.state = State::RoundEnd { t: 0.0, winner };
    }

    // ───────────────────────── girdi ─────────────────────────

    /// Yönlendiriciden gelen parmak inişi. `side`, parmağın sahibi olan oyuncu.
    pub fn tap(&mut self, side: Side, x: f32, y: f32) {
        let l = self.layout;
        let pause_visible = !matches!(self.state, State::Menu | State::Select | State::MatchOver { .. });
        if pause_visible && l.pause.contains(x, y) {
            if self.pause_armed > 0.0 {
                self.go_menu();
            } else {
                self.pause_armed = 2.5;
            }
            return;
        }
        match self.state {
            State::Menu => {
                if self.about {
                    if crate::hakkinda::dokun(l.w, l.h, l.s, x, y) {
                        self.about = false;
                        self.sfx(Sfx::Tap);
                    }
                    return;
                }
                if l.about.contains(x, y) {
                    self.about = true;
                    self.sfx(Sfx::Tap);
                    return;
                }
                if l.quit.contains(x, y) {
                    self.quit = true;
                    return;
                }
                if l.mute.contains(x, y) {
                    self.sound_on = !self.sound_on;
                    self.sfx(Sfx::Tap);
                    return;
                }
                for (i, r) in l.menu_modes.iter().enumerate() {
                    if r.contains(x, y) {
                        self.sfx(Sfx::Tap);
                        self.choose_mode(Difficulty::ALL[i]);
                        return;
                    }
                }
            }
            State::Select => {
                if l.select_go.contains(x, y) {
                    self.sfx(Sfx::Tap);
                    self.start_match(self.difficulty);
                } else if l.select_back.contains(x, y) {
                    self.sfx(Sfx::Tap);
                    self.go_menu();
                } else {
                    // Herkes yalnız kendi yarısındaki kartlardan seçer.
                    let p = side.player();
                    if let Some(i) = (0..self.roster.len()).find(|&i| l.select_card(p, i, self.roster.len()).contains(x, y)) {
                        self.choose(p, i);
                    }
                }
            }
            State::MatchOver { t, .. } => {
                if t < OVER_LOCK {
                    return;
                }
                if l.over_buttons[0].contains(x, y) {
                    self.sfx(Sfx::Tap);
                    self.start_match(self.difficulty);
                } else if l.over_buttons[1].contains(x, y) {
                    self.go_menu();
                }
            }
            State::Fighting => {
                // Yalnız parmağın sahibi olan oyuncunun düğmelerine bakılır.
                let p = side.player();
                for (i, r) in l.answers[p].iter().enumerate() {
                    if r.contains(x, y) {
                        self.answer(p, i);
                        return;
                    }
                }
                if l.special[p].contains(x, y) {
                    self.special(p);
                }
            }
            _ => {}
        }
    }

    /// Esc: menüde çıkış, oyunda menüye dönüş. Çıkılacaksa `true`.
    pub fn escape(&mut self) -> bool {
        if self.about {
            self.about = false;
            return false;
        }
        if self.state == State::Menu {
            self.quit = true;
            true
        } else {
            self.go_menu();
            false
        }
    }

    pub fn answer(&mut self, p: usize, idx: usize) {
        if self.state != State::Fighting || self.answered[p] || self.fighters[p].is_stunned() {
            return;
        }
        let Some(q) = &self.question else { return };
        let correct = q.options[p][idx] == q.answer;
        let fact_key = q.fact.key();
        match self.exchange {
            Exchange::Asking => {
                self.button_flash[p][idx] = (0.4, correct);
                if correct {
                    let secs = self.q_elapsed;
                    let kind = if self.wrong_now[p] { AttackKind::LightHit } else { AttackKind::from_response(secs, &self.tempo()) };
                    self.answered[p] = true;
                    let was_ready = self.fighters[p].super_ready();
                    self.fighters[p].register_correct(secs);
                    self.fighters[p].set_pose(Pose::WindUp(kind), 0.0);
                    let f = &self.fighters[p];
                    let super_now = !was_ready && f.super_ready();
                    let (say, shown) = praise(kind == AttackKind::TripleKick, f.streak, super_now, self.last_wrong[p], self.praise_n);
                    self.praise_n = self.praise_n.wrapping_add(1);
                    self.last_wrong[p] = false;
                    let (x, y) = self.head_pos(p);
                    self.text(trt("{} {} sn", &[&shown, &format!("{:.1}", secs)]), x, y - 40.0 * self.layout.s, 46.0, 0x7CFF6B);
                    self.sfx(Sfx::Correct);
                    self.say(say);
                    self.exchange = Exchange::BlockWindow { attacker: p, kind, left: self.tempo().block, blocked: false };
                } else {
                    self.wrong(p, fact_key);
                }
            }
            Exchange::BlockWindow { attacker, kind, left, blocked: false } if attacker != p => {
                self.button_flash[p][idx] = (0.4, correct);
                if correct {
                    self.answered[p] = true;
                    let secs = self.q_elapsed;
                    self.fighters[p].register_correct(secs);
                    self.last_wrong[p] = false;
                    self.fighters[p].set_pose(Pose::Block, 0.0);
                    let (x, y) = self.head_pos(p);
                    self.text("BLOK!".into(), x, y - 40.0 * self.layout.s, 64.0, 0x5CE1FF);
                    self.sfx(Sfx::Correct);
                    self.say("Blok!");
                    self.exchange = Exchange::BlockWindow { attacker, kind, left, blocked: true };
                } else {
                    self.wrong(p, fact_key);
                }
            }
            _ => {}
        }
    }

    fn wrong(&mut self, p: usize, fact_key: (u32, u32)) {
        self.any_wrong = true;
        self.wrong_now[p] = true;
        self.last_wrong[p] = true;
        self.fighters[p].register_wrong(fact_key, self.tempo().stun);
        let (x, y) = self.head_pos(p);
        self.text("SERSEMLEDİ!".into(), x, y - 40.0 * self.layout.s, 50.0, 0xFFD23F);
        self.sfx(Sfx::Wrong);
    }

    pub fn special(&mut self, p: usize) {
        if self.state != State::Fighting || self.exchange != Exchange::Asking {
            return;
        }
        if self.fighters[p].is_stunned() || !self.fighters[p].super_ready() {
            return;
        }
        self.close_question(None);
        self.fighters[p].super_meter = 0;
        self.fighters[p].stats.specials += 1;
        self.fighters[p].set_pose(Pose::Special, SPECIAL_TIME);
        let (x, y) = self.head_pos(p);
        self.text("ENERJİ DALGASI!".into(), x, y - 60.0 * self.layout.s, 60.0, 0xFFE45C);
        self.sfx(Sfx::SpecialCharge);
        self.say("Enerji dalgası!");
        self.state = State::SpecialAttack { attacker: p, t: 0.0, applied: false };
    }

    // ───────────────────────── güncelleme ─────────────────────────

    pub fn update(&mut self, dt: f32) {
        let dt = dt.min(0.1);
        self.time += dt;
        for f in &mut self.fighters {
            f.update(dt);
        }
        for e in &mut self.effects {
            e.t += dt;
        }
        self.effects.retain(|e| e.t < e.dur);
        self.shake = (self.shake - dt).max(0.0);
        self.pause_armed = (self.pause_armed - dt).max(0.0);
        for side in &mut self.button_flash {
            for b in side.iter_mut() {
                b.0 = (b.0 - dt).max(0.0);
            }
        }

        match self.state {
            State::Menu | State::Select => {}
            State::RoundStart { t: t0 } => {
                let t = t0 + dt;
                // "DÖVÜŞ!" yazısının çıktığı an (ui ile aynı eşik)
                let fight_at = ROUND_START_TIME * 0.55;
                if t0 < fight_at && t >= fight_at {
                    self.sfx(Sfx::Gong);
                    self.say("Dövüş!");
                }
                if t >= ROUND_START_TIME {
                    self.state = State::Fighting;
                    self.new_question();
                } else {
                    self.state = State::RoundStart { t };
                }
            }
            State::Fighting => self.update_fighting(dt),
            State::SpecialAttack { attacker, t, applied } => self.update_special(attacker, t + dt, applied),
            State::RoundEnd { t, winner } => {
                let t = t + dt;
                if t < ROUND_END_TIME {
                    self.state = State::RoundEnd { t, winner };
                } else if let Some(w) = self.fighters.iter().position(|f| f.round_wins >= WINS_NEEDED) {
                    self.fighters[w].set_pose(Pose::Victory, 0.0);
                    self.fighters[1 - w].set_pose(Pose::Ko, 0.0);
                    self.state = State::MatchOver { winner: w, t: 0.0 };
                    self.sfx(Sfx::Fanfare);
                    self.say(if w == 0 { "Birinci oyuncu kazandı!" } else { "İkinci oyuncu kazandı!" });
                } else {
                    self.round += 1;
                    self.begin_round();
                }
            }
            State::MatchOver { winner, t } => self.state = State::MatchOver { winner, t: t + dt },
        }
    }

    fn update_fighting(&mut self, dt: f32) {
        if matches!(self.exchange, Exchange::Asking | Exchange::BlockWindow { .. }) {
            self.q_elapsed += dt;
            let before = self.round_timer;
            self.round_timer -= dt;
            // Son 5 saniyede her saniye bip
            if before <= 5.0 && before.ceil() != self.round_timer.ceil() && self.round_timer > 0.0 {
                self.sfx(Sfx::Beep);
            }
            if self.round_timer <= 0.0 {
                self.round_timer = 0.0;
                self.time_up();
                return;
            }
        }
        match self.exchange {
            Exchange::Asking => {
                if self.q_elapsed >= self.tempo().question {
                    self.close_question(Some(false));
                    let l = self.layout;
                    self.text("SÜRE DOLDU — SIRADAKİ SORU".into(), l.w * 0.5, l.question_y + 110.0 * l.s, 44.0, 0xFFFFFF);
                    self.exchange = Exchange::Pause { left: 1.0 };
                }
            }
            Exchange::BlockWindow { attacker, kind, left, blocked } => {
                let left = left - dt;
                if left <= 0.0 {
                    self.fighters[attacker].set_pose(Pose::Attack(kind), kind.duration());
                    self.exchange = Exchange::Impact { attacker, kind, blocked, t: 0.0, hits: 0 };
                } else {
                    self.exchange = Exchange::BlockWindow { attacker, kind, left, blocked };
                }
            }
            Exchange::Impact { attacker, kind, blocked, t, hits } => {
                let t = t + dt;
                let mut hits = hits;
                while hits < kind.hits() && t >= kind.impact_at(hits) {
                    self.hit(attacker, kind, blocked, hits);
                    hits += 1;
                }
                if t >= kind.duration() {
                    self.close_question(Some(true));
                    if self.fighters[1 - attacker].hp <= 0.0 {
                        self.end_round(Some(attacker));
                    } else {
                        self.exchange = Exchange::Pause { left: 0.35 };
                    }
                } else {
                    self.exchange = Exchange::Impact { attacker, kind, blocked, t, hits };
                }
            }
            Exchange::Pause { left } => {
                let left = left - dt;
                if left <= 0.0 {
                    self.new_question();
                } else {
                    self.exchange = Exchange::Pause { left };
                }
            }
        }
    }

    /// Saldırının `i`. vuruşu rakibe değer.
    fn hit(&mut self, attacker: usize, kind: AttackKind, blocked: bool, i: u32) {
        let d = 1 - attacker;
        let s = self.layout.s;
        let last = i + 1 == kind.hits();
        let dmg = combat::hit_damage(kind, blocked, i);
        self.fighters[d].take_damage(dmg);
        if !last {
            // Art arda tam beyaz parlama gözü yorar; yalnız son vuruş tam parlar.
            self.fighters[d].flash = 0.35;
        }
        let total = combat::damage(kind, blocked) as i32;
        let (x, y) = self.head_pos(d);
        // Vuruşlar gövdenin değişik yerlerine değer.
        let hy = y + [30.0, 85.0, 45.0][i as usize % 3] * s;
        let color = if blocked { 0x5CE1FF } else { 0xFFD23F };
        if !last {
            self.text(format!("{}", i + 1), x, hy, 60.0, color);
        }
        if blocked {
            self.fighters[d].set_pose(Pose::Block, 0.35);
            self.sfx(Sfx::Block);
            self.burst(self.layout.fighter_x[d], hy, color, 60.0);
            self.shake = 0.1;
            if last {
                self.text(trt("BLOKLANDI  -{}", &[&total]), x, y - 90.0 * s, 50.0, color);
            }
            return;
        }
        self.fighters[d].set_pose(Pose::Hit, 0.45);
        self.sfx(match kind {
            AttackKind::LightHit => Sfx::Jab,
            _ if last => Sfx::Kick,
            _ => Sfx::Punch,
        });
        let heavy = last && kind == AttackKind::TripleKick;
        self.burst(self.layout.fighter_x[d], hy, color, if heavy { 120.0 } else { 80.0 });
        self.shake = if heavy { 0.35 } else { 0.15 };
        if last {
            self.text(trt("{}!  -{}", &[&kind.label(), &total]), x, y - 90.0 * s, 54.0, 0xFFFFFF);
        }
    }

    fn update_special(&mut self, attacker: usize, t: f32, applied: bool) {
        let d = 1 - attacker;
        let mut applied = applied;
        if !applied && t >= SPECIAL_HIT_AT {
            applied = true;
            let dmg = combat::damage(AttackKind::Special, false);
            self.fighters[d].take_damage(dmg);
            self.fighters[d].set_pose(Pose::Hit, 0.6);
            let (x, y) = self.head_pos(d);
            self.text(format!("-{}", dmg as i32), x, y - 90.0 * self.layout.s, 80.0, 0xFFE45C);
            self.sfx(Sfx::SpecialHit);
            self.burst(self.layout.fighter_x[d], y + 40.0 * self.layout.s, P_COLORS[attacker], 170.0);
            self.shake = 0.5;
        }
        if t >= SPECIAL_TIME {
            if self.fighters[d].hp <= 0.0 {
                self.end_round(Some(attacker));
            } else {
                self.state = State::Fighting;
                self.new_question();
            }
        } else {
            self.state = State::SpecialAttack { attacker, t, applied };
        }
    }

    fn time_up(&mut self) {
        let (a, b) = (self.fighters[0].hp, self.fighters[1].hp);
        let winner = if (a - b).abs() < 0.5 {
            None
        } else if a > b {
            Some(0)
        } else {
            Some(1)
        };
        let l = self.layout;
        self.text("SÜRE BİTTİ!".into(), l.w * 0.5, l.question_y + 110.0 * l.s, 70.0, 0xFFD23F);
        self.say("Süre bitti!");
        self.end_round(winner);
    }

    // ───────────────────────── yardımcılar ─────────────────────────

    /// Dövüşçünün baş hizası (etki yazılarının çıkış noktası).
    pub fn head_pos(&self, p: usize) -> (f32, f32) {
        let l = &self.layout;
        // Yazılar ortadaki soru kutusuna binmesin diye biraz dışa kaydırılır.
        // Üç basamaklılarda kutu geniştir.
        let out = if self.difficulty == Difficulty::Zor { 115.0 } else { 60.0 } * l.s;
        let out = if p == 0 { -out } else { out };
        (l.fighter_x[p] + out, l.floor_y - l.fighter_h * 0.95)
    }

    fn text(&mut self, text: String, x: f32, y: f32, size: f32, color: u32) {
        let s = self.layout.s;
        self.effects.push(Effect { kind: EffectKind::Text { text, size: size * s, color }, x, y, t: 0.0, dur: 1.1 });
    }

    fn burst(&mut self, x: f32, y: f32, color: u32, radius: f32) {
        let s = self.layout.s;
        self.effects.push(Effect { kind: EffectKind::Burst { color, radius: radius * s }, x, y, t: 0.0, dur: 0.45 });
    }

    pub fn set_layout(&mut self, l: Layout) {
        self.layout = l;
    }

    /// Önizleme/test için: belirli bir dövüşçünün süper gücünü doldurur.
    pub fn debug_fill_super(&mut self, p: usize) {
        self.fighters[p].super_meter = combat::COMBO_FOR_SUPER;
    }

    /// Önizleme/test için: doğru şıkkın oyuncunun ekranındaki sırası.
    pub fn correct_index(&self, p: usize) -> Option<usize> {
        let q = self.question.as_ref()?;
        q.options[p].iter().position(|&v| v == q.answer)
    }

    /// Maç sonunda oyuncuya yazılacak söz (bir ya da iki satır).
    pub fn end_message(&self, p: usize, winner: usize) -> (&'static str, Option<&'static str>) {
        if p != winner {
            ("Çok çalışmalısın!", None)
        } else if self.fighters[p].stats.wrong == 0 {
            ("TEBRİKLER!", None)
        } else {
            ("TEBRİKLER!", Some("Daha çok çalışmalısın!"))
        }
    }

    pub fn wrong_index(&self, p: usize) -> Option<usize> {
        let q = self.question.as_ref()?;
        q.options[p].iter().position(|&v| v != q.answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let mut g = Game::new(Layout::new(1920.0, 1080.0), 42);
        g.start_match(Difficulty::Kolay);
        run(&mut g, ROUND_START_TIME + 0.05);
        assert_eq!(g.state, State::Fighting);
        g
    }

    fn run(g: &mut Game, secs: f32) {
        let mut t = 0.0;
        while t < secs {
            g.update(1.0 / 60.0);
            t += 1.0 / 60.0;
        }
    }

    #[test]
    fn hizli_dogru_uclu_tekme() {
        let mut g = game();
        run(&mut g, 0.5);
        let i = g.correct_index(0).unwrap();
        g.answer(0, i);
        assert!(matches!(g.exchange, Exchange::BlockWindow { kind: AttackKind::TripleKick, .. }));
        run(&mut g, Difficulty::Kolay.tempo().block + AttackKind::TripleKick.duration() + 0.1);
        assert_eq!(g.fighters[1].hp, 100.0 - 18.0);
    }

    #[test]
    fn blok_hasari_azaltir() {
        let mut g = game();
        run(&mut g, 2.0);
        let i = g.correct_index(0).unwrap();
        g.answer(0, i);
        run(&mut g, 0.2);
        let j = g.correct_index(1).unwrap();
        g.answer(1, j);
        run(&mut g, 1.3);
        assert_eq!(g.fighters[1].hp, 100.0 - 4.0);
        assert_eq!(g.fighters[1].super_meter, 1);
    }

    #[test]
    fn zorda_dusunmeye_sure_var() {
        let mut g = Game::new(Layout::new(1920.0, 1080.0), 42);
        g.start_match(Difficulty::Zor);
        assert_eq!(g.round_timer, 120.0);
        run(&mut g, ROUND_START_TIME + 0.05);
        run(&mut g, 12.0);
        assert_eq!(g.exchange, Exchange::Asking, "soru 12 saniyede kapanmamalı");
        let i = g.correct_index(0).unwrap();
        g.answer(0, i);
        assert!(matches!(g.exchange, Exchange::BlockWindow { kind: AttackKind::DoubleKick, .. }));
        run(&mut g, 0.9);
        let j = g.correct_index(1).unwrap();
        g.answer(1, j);
        assert!(matches!(g.exchange, Exchange::BlockWindow { blocked: true, .. }));
    }

    #[test]
    fn blok_penceresi_kacarsa_blok_yok() {
        let mut g = game();
        let i = g.correct_index(0).unwrap();
        g.answer(0, i);
        run(&mut g, Difficulty::Kolay.tempo().block + 0.05);
        let j = g.correct_index(1).unwrap();
        g.answer(1, j);
        run(&mut g, 1.0);
        assert_eq!(g.fighters[1].hp, 100.0 - 18.0);
    }

    #[test]
    fn yanlis_cevap_kilitler() {
        let mut g = game();
        let w = g.wrong_index(0).unwrap();
        g.answer(0, w);
        assert!(g.fighters[0].is_stunned());
        let i = g.correct_index(0).unwrap();
        g.answer(0, i);
        assert_eq!(g.exchange, Exchange::Asking, "sersemken cevap kabul edilmemeli");
        run(&mut g, 1.6);
        g.answer(0, i);
        assert!(matches!(g.exchange, Exchange::BlockWindow { kind: AttackKind::LightHit, .. }), "yanlıştan sonra yalnız hafif vuruş");
    }

    #[test]
    fn ozel_saldiri() {
        let mut g = game();
        g.debug_fill_super(1);
        g.special(1);
        assert!(matches!(g.state, State::SpecialAttack { attacker: 1, .. }));
        run(&mut g, SPECIAL_TIME + 0.05);
        assert_eq!(g.fighters[0].hp, 100.0 - 28.0);
        assert_eq!(g.state, State::Fighting);
        assert!(!g.fighters[1].super_ready());
    }

    #[test]
    fn iki_tur_alan_kazanir() {
        let mut g = game();
        for round in 0..2 {
            while !matches!(g.state, State::RoundEnd { .. } | State::MatchOver { .. }) {
                if g.state == State::Fighting && g.exchange == Exchange::Asking {
                    let i = g.correct_index(0).unwrap();
                    g.answer(0, i);
                }
                g.update(1.0 / 60.0);
            }
            assert!(matches!(g.state, State::RoundEnd { winner: Some(0), .. }));
            assert_eq!(g.fighters[0].round_wins, round + 1);
            run(&mut g, ROUND_END_TIME + 0.05);
            if round == 0 {
                assert!(matches!(g.state, State::RoundStart { .. }));
                run(&mut g, ROUND_START_TIME + 0.05);
            }
        }
        assert!(matches!(g.state, State::MatchOver { winner: 0, .. }));
    }

    #[test]
    fn karakter_secimi() {
        let mut g = Game::new(Layout::new(1920.0, 1080.0), 5);
        g.choose_mode(Difficulty::Orta);
        assert!(matches!(g.state, State::RoundStart { .. }), "karakter yoksa seçim atlanır");
        g.go_menu();
        g.roster = ["A", "B", "C", "D"].map(String::from).to_vec();
        let l = g.layout;
        let m = l.menu_modes[1];
        g.tap(Side::Left, m.cx(), m.cy());
        assert_eq!((g.state, g.difficulty), (State::Select, Difficulty::Orta));
        let tap = |g: &mut Game, side: Side, p: usize, i: usize| {
            let r = l.select_card(p, i, 4);
            g.tap(side, r.cx(), r.cy());
        };
        tap(&mut g, Side::Left, 0, 2);
        assert_eq!(g.pick, [2, 1]);
        tap(&mut g, Side::Right, 1, 2);
        assert_eq!(g.pick, [2, 1], "rakibin karakteri alınamaz");
        tap(&mut g, Side::Left, 1, 3);
        assert_eq!(g.pick, [2, 1], "başkasının yarısından seçilemez");
        tap(&mut g, Side::Right, 1, 3);
        assert_eq!(g.pick, [2, 3]);
        g.tap(Side::Left, l.select_go.cx(), l.select_go.cy());
        assert!(matches!(g.state, State::RoundStart { .. }));
        assert_eq!(g.pick, [2, 3]);
        g.go_menu();
        assert_eq!(g.pick, [2, 3], "seçim menüde de korunur");
    }

    #[test]
    fn secim_dugmeleri_cakismaz() {
        for (w, h) in [(1920.0, 1080.0), (1280.0, 800.0), (800.0, 600.0)] {
            let l = Layout::new(w, h);
            for n in 2..=8 {
                let mut r = vec![l.select_go, l.select_back];
                for p in 0..2 {
                    r.extend((0..n).map(|i| l.select_card(p, i, n)));
                }
                for (i, a) in r.iter().enumerate() {
                    assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= w && a.y + a.h <= h, "{w}x{h} {n}: {a:?}");
                    for b in &r[i + 1..] {
                        let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                        assert!(apart, "{w}x{h} {n}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn mac_sonu_sozleri() {
        let mut g = Game::new(Layout::new(1920.0, 1080.0), 5);
        g.start_match(Difficulty::Kolay);
        assert_eq!(g.end_message(0, 0), ("TEBRİKLER!", None));
        assert_eq!(g.end_message(1, 0), ("Çok çalışmalısın!", None));
        g.fighters[0].stats.wrong = 2;
        assert_eq!(g.end_message(0, 0), ("TEBRİKLER!", Some("Daha çok çalışmalısın!")));
    }

    #[test]
    fn sesler_dogru_anlarda() {
        let mut g = Game::new(Layout::new(1920.0, 1080.0), 5);
        g.start_match(Difficulty::Kolay);
        assert!(g.cues.contains(&Cue::Say("Birinci tur")));
        run(&mut g, ROUND_START_TIME + 0.05);
        assert!(g.cues.contains(&Cue::Say("Dövüş!")));
        assert!(g.cues.contains(&Cue::Sfx(Sfx::Gong)));
        g.cues.clear();
        let w = g.wrong_index(1).unwrap();
        g.answer(1, w);
        let i = g.correct_index(0).unwrap();
        g.answer(0, i);
        run(&mut g, 1.4);
        assert_eq!(g.cues, vec![Cue::Sfx(Sfx::Wrong), Cue::Sfx(Sfx::Correct), Cue::Say("Şimşek gibi!"), Cue::Sfx(Sfx::Punch), Cue::Sfx(Sfx::Punch), Cue::Sfx(Sfx::Kick)]);
    }

    #[test]
    fn dokunus_yalniz_kendi_tarafina() {
        let mut g = game();
        let l = g.layout;
        let i = g.correct_index(1).unwrap();
        let r = l.answers[1][i];
        // Sol yarının sahibi olan parmak sağ panele dokunsa da sayılmaz.
        g.tap(Side::Left, r.x + 5.0, r.y + 5.0);
        assert_eq!(g.exchange, Exchange::Asking);
        g.tap(Side::Right, r.x + 5.0, r.y + 5.0);
        assert!(matches!(g.exchange, Exchange::BlockWindow { attacker: 1, .. }));
    }
}
