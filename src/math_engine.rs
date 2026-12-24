//! Soru üretimi, çeldiriciler ve maç içi uyarlanabilir tekrar.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Kolay,
    Orta,
    Zor,
}

/// Zorluğa göre süreler (saniye). Üç basamaklı toplama tek basamaklıdan çok
/// daha uzun sürer; aynı süreler Zor'da herkesi "yavaş" bırakırdı.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    /// Bundan hızlı doğru cevap: AĞIR TEKME.
    pub heavy: f32,
    /// Bundan hızlı (ya da eşit): HIZLI YUMRUK; daha yavaşı HAFİF VURUŞ.
    pub quick: f32,
    /// İlk doğru cevaptan sonra rakibin blok yapabileceği süre.
    pub block: f32,
    /// Yanlış cevaptan sonra düğmelerin kilitli kaldığı süre. Hesaplamaktan
    /// uzun sürmeli ki rastgele basmak kazandırmasın.
    pub stun: f32,
    pub question: f32,
    pub round: f32,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Kolay, Difficulty::Orta, Difficulty::Zor];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Kolay => "KOLAY",
            Difficulty::Orta => "ORTA",
            Difficulty::Zor => "ZOR",
        }
    }

    pub fn range_text(self) -> &'static str {
        match self {
            Difficulty::Kolay => "1 – 9",
            Difficulty::Orta => "10 – 99",
            Difficulty::Zor => "100 – 999",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Difficulty::Kolay => "Tek basamaklı sayılar",
            Difficulty::Orta => "İki basamaklı sayılar",
            Difficulty::Zor => "Üç basamaklı sayılar",
        }
    }

    pub fn tempo(self) -> Tempo {
        match self {
            Difficulty::Kolay => Tempo { heavy: 1.5, quick: 3.0, block: 0.5, stun: 1.5, question: 10.0, round: 60.0 },
            Difficulty::Orta => Tempo { heavy: 4.0, quick: 8.0, block: 0.8, stun: 3.0, question: 20.0, round: 90.0 },
            Difficulty::Zor => Tempo { heavy: 8.0, quick: 15.0, block: 1.0, stun: 5.0, question: 40.0, round: 120.0 },
        }
    }
}

/// Bir toplama sorusu: a + b.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fact {
    pub a: u32,
    pub b: u32,
}

impl Fact {
    pub fn answer(self) -> u32 {
        self.a + self.b
    }

    /// 7+8 ile 8+7 aynı soru sayılır.
    pub fn key(self) -> (u32, u32) {
        (self.a.min(self.b), self.a.max(self.b))
    }

    pub fn text(self) -> String {
        format!("{} + {}", self.a, self.b)
    }
}

#[derive(Clone, Debug)]
pub struct Question {
    pub fact: Fact,
    pub answer: u32,
    /// Her oyuncuya aynı dört şık ayrı sırayla gösterilir (yanındakinin
    /// dokunduğu yeri kopyalamak işe yaramaz).
    pub options: [[u32; 4]; 2],
    /// Daha önce yanlış yapılmış bir sorunun tekrarı mı?
    pub is_review: bool,
}

#[derive(Clone, Copy, Debug)]
struct ReviewItem {
    fact: Fact,
    due_at: u32,
}

pub struct MathEngine {
    pub difficulty: Difficulty,
    rng: fastrand::Rng,
    asked: u32,
    review: Vec<ReviewItem>,
    last: Option<(u32, u32)>,
    /// Maç boyunca hangi gerçekte kaç kez yanlış yapıldı.
    pub mistakes: HashMap<(u32, u32), u32>,
}

impl MathEngine {
    pub fn new(difficulty: Difficulty, seed: u64) -> Self {
        Self {
            difficulty,
            rng: fastrand::Rng::with_seed(seed),
            asked: 0,
            review: Vec::new(),
            last: None,
            mistakes: HashMap::new(),
        }
    }

    pub fn next_question(&mut self) -> Question {
        self.asked += 1;
        let due = self
            .review
            .iter()
            .position(|r| r.due_at <= self.asked && Some(r.fact.key()) != self.last);
        let (fact, is_review) = match due {
            Some(i) => (self.review.remove(i).fact, true),
            None => (self.random_fact(), false),
        };
        self.last = Some(fact.key());
        let answer = fact.answer();
        let d = distractors(fact, &mut self.rng);
        let mut base = [answer, d[0], d[1], d[2]];
        let mut options = [[0; 4]; 2];
        for opt in options.iter_mut() {
            self.rng.shuffle(&mut base);
            *opt = base;
        }
        Question { fact, answer, options, is_review }
    }

    /// Soru kapandığında çağrılır. Yanlış yapıldıysa ya da süre dolduysa
    /// gerçek 2–3 soru sonra yeniden sorulmak üzere işaretlenir.
    pub fn report(&mut self, fact: Fact, ok: bool) {
        if ok {
            return;
        }
        *self.mistakes.entry(fact.key()).or_insert(0) += 1;
        let due = self.asked + self.rng.u32(3..=4);
        match self.review.iter_mut().find(|r| r.fact.key() == fact.key()) {
            Some(r) => r.due_at = due,
            None => self.review.push(ReviewItem { fact, due_at: due }),
        }
    }

    /// Cevaplanmadan geçilen soru (ör. özel saldırı araya girdi) hemen geri gelir.
    pub fn requeue(&mut self, fact: Fact) {
        if self.review.iter().any(|r| r.fact.key() == fact.key()) {
            return;
        }
        self.review.push(ReviewItem { fact, due_at: self.asked + 2 });
    }

    #[cfg(test)]
    pub fn pending_reviews(&self) -> usize {
        self.review.len()
    }

    fn random_fact(&mut self) -> Fact {
        let mut fact = Fact { a: 2, b: 2 };
        for _ in 0..30 {
            let mut n = || match self.difficulty {
                // 1 eklemek arada bir gelsin, çoğunlukla 2–9.
                Difficulty::Kolay => if self.rng.u32(0..12) == 0 { 1 } else { self.rng.u32(2..=9) },
                Difficulty::Orta => self.rng.u32(10..=99),
                Difficulty::Zor => self.rng.u32(100..=999),
            };
            fact = Fact { a: n(), b: n() };
            if Some(fact.key()) != self.last {
                break;
            }
        }
        fact
    }
}

fn add_cand(cands: &mut Vec<(i64, u32)>, ans: i64, v: i64, w: u32) {
    if v <= 0 || v == ans {
        return;
    }
    match cands.iter_mut().find(|c| c.0 == v) {
        Some(c) => c.1 = c.1.max(w),
        None => cands.push((v, w)),
    }
}

/// Ağırlığa göre bir aday çeker; `ones` verilirse yalnız birler basamağı o olanlardan.
fn draw(c: &mut Vec<(i64, u32)>, ones: Option<i64>, rng: &mut fastrand::Rng) -> Option<i64> {
    let fits = |v: i64| ones.is_none_or(|o| v % 10 == o);
    let total: u32 = c.iter().filter(|x| fits(x.0)).map(|x| x.1).sum();
    if total == 0 {
        return None;
    }
    let mut r = rng.u32(0..total);
    for i in 0..c.len() {
        if !fits(c[i].0) {
            continue;
        }
        if r < c[i].1 {
            return Some(c.swap_remove(i).0);
        }
        r -= c[i].1;
    }
    None
}

/// Öğrencilerin sık yaptığı hatalardan üç çeldirici üretir.
///
/// Tek basamaklılarda bir iki kayan sayma, unutulan ya da fazla onluk, çıkarma
/// karışıklığı. Büyük sayılarda en olası hata unutulan eldedir (47+38 → 75);
/// ardından fazladan elde, birler basamağında sayma ve basamak yer değiştirme.
///
/// Büyük sayılarda en az bir çeldiricinin birler basamağı doğru cevapla aynıdır:
/// yalnız birler basamağını toplamak doğru şıkkı bulmaya yetmez.
pub fn distractors(f: Fact, rng: &mut fastrand::Rng) -> [u32; 3] {
    let (a, b) = (f.a as i64, f.b as i64);
    let ans = a + b;
    let mut c = Vec::new();
    let mut out: Vec<i64> = Vec::with_capacity(3);
    if a < 10 && b < 10 {
        for (d, w) in [(1, 6), (2, 4), (3, 2), (10, 1)] {
            add_cand(&mut c, ans, ans + d, w);
            add_cand(&mut c, ans, ans - d, w);
        }
        add_cand(&mut c, ans, (a - b).abs(), 1);
    } else {
        // Basamak basamak toplayıp eldenin nerede oluştuğunu bul.
        let (mut place, mut carry, mut no_carry) = (1, 0, 0);
        while place <= a.max(b) {
            let col = a / place % 10 + b / place % 10;
            no_carry += col % 10 * place;
            carry = (col + carry) / 10;
            if carry > 0 {
                add_cand(&mut c, ans, ans - place * 10, 6);
            }
            place *= 10;
        }
        // hiçbir elde eklenmemiş: 47 + 38 → 75, 87 + 45 → 22 değil 122
        add_cand(&mut c, ans, no_carry + if carry > 0 { place } else { 0 }, 5);
        for (d, w) in [(1, 3), (2, 2), (10, 4), (9, 1), (11, 1)] {
            add_cand(&mut c, ans, ans + d, w);
            add_cand(&mut c, ans, ans - d, w);
        }
        if ans >= 200 {
            add_cand(&mut c, ans, ans + 100, 4);
            add_cand(&mut c, ans, ans - 100, 4);
        }
        // son iki basamak yer değiştirmiş: 85 → 58
        add_cand(&mut c, ans, ans / 100 * 100 + ans % 10 * 10 + ans / 10 % 10, 2);
        out.extend(draw(&mut c, Some(ans % 10), rng));
    }
    while out.len() < 3 {
        match draw(&mut c, None, rng) {
            Some(v) => out.push(v),
            None => break,
        }
    }
    let mut k = 4;
    while out.len() < 3 {
        if !out.contains(&(ans + k)) {
            out.push(ans + k);
        }
        k += 1;
    }
    [out[0] as u32, out[1] as u32, out[2] as u32]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_facts() -> Vec<Fact> {
        let mut v = Vec::new();
        for (lo, hi, step) in [(1, 9, 1), (10, 99, 1), (100, 999, 13)] {
            for a in (lo..=hi).step_by(step) {
                v.extend((lo..=hi).step_by(step).map(|b| Fact { a, b }));
            }
        }
        v
    }

    #[test]
    fn celdiriciler_gecerli() {
        let mut rng = fastrand::Rng::with_seed(1);
        for f in all_facts() {
            for _ in 0..5 {
                let d = distractors(f, &mut rng);
                assert!(d.iter().all(|&x| x > 0 && x != f.a + f.b), "{}: {d:?}", f.text());
                assert!(d[0] != d[1] && d[1] != d[2] && d[0] != d[2], "{}: {d:?}", f.text());
                if f.a >= 10 {
                    assert!(d.iter().any(|x| x % 10 == f.answer() % 10), "birler basamağı ele veriyor: {} {d:?}", f.text());
                }
            }
        }
    }

    #[test]
    fn unutulan_elde_celdiricisi() {
        let mut rng = fastrand::Rng::with_seed(7);
        let mut seen = |a, b| {
            let mut s = std::collections::HashSet::new();
            for _ in 0..300 {
                s.extend(distractors(Fact { a, b }, &mut rng));
            }
            s
        };
        assert!(seen(47, 38).contains(&75));
        let s = seen(487, 356); // 843: birlerde ve onlarda elde var
        for v in [833, 743, 733] {
            assert!(s.contains(&v), "{v} hiç çıkmadı");
        }
    }

    #[test]
    fn basamak_sayilari_zorluga_uygun() {
        for (d, lo, hi) in [(Difficulty::Kolay, 1, 9), (Difficulty::Orta, 10, 99), (Difficulty::Zor, 100, 999)] {
            let mut e = MathEngine::new(d, 3);
            for _ in 0..500 {
                let q = e.next_question();
                assert_eq!(q.answer, q.fact.a + q.fact.b);
                for p in 0..2 {
                    assert_eq!(q.options[p].iter().filter(|&&x| x == q.answer).count(), 1);
                }
                let (a, b) = q.fact.key();
                assert!(a >= lo && b <= hi, "{d:?}: {}", q.fact.text());
            }
        }
    }

    #[test]
    fn yanlis_yapilan_soru_geri_gelir() {
        let mut e = MathEngine::new(Difficulty::Zor, 11);
        let q = e.next_question();
        e.report(q.fact, false);
        let mut back = None;
        for i in 1..=6 {
            let n = e.next_question();
            if n.is_review {
                assert_eq!(n.fact.key(), q.fact.key());
                back = Some(i);
                break;
            }
        }
        let i = back.expect("tekrar sorusu gelmedi");
        assert!(i >= 2, "çok erken geldi: {i}");
        assert_eq!(e.mistakes[&q.fact.key()], 1);
        assert_eq!(e.pending_reviews(), 0);
    }
}
