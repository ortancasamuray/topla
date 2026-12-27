# Toplama Dövüşü (topla): Tasarım

BacakOS'taki dokunmatik tahtalar (1920×1080 / 4K) için iki kişilik toplama
dövüşü oyunu. Sol yarı 1. oyuncunun, sağ yarı 2. oyuncunun. Doğru cevaba ilk dokunan
oyuncu saldırır.

## Altyapı seçimi

| Katman | Seçim | Neden |
|---|---|---|
| Pencere + girdi | `winit 0.30` | Wayland `wl_touch` olaylarını her parmak için ayrı `id` ile, sırayla `WindowEvent::Touch` olarak verir. Tahta da aynı yolu kullanıyor. macroquad/miniquad'ın Wayland arka ucunda çoklu dokunma zayıf. |
| Çizim | `tiny-skia` (CPU) + `softbuffer` | GPU sürücüsüne bağımlılık yok, hızlı derlenir. 4K'da tuval yarı çözünürlükte çizilip 2× büyütülür (`TOPLA_OLCEK` ile değiştirilebilir). |
| Yazı | `fontdue` + sistemdeki DejaVu Sans Bold | Türkçe karakterler var; glifler önbellekte tutulur. |
| Rastgelelik | `fastrand` | Tek küçük bağımlılık. |

## 1. Durum makinesi

```mermaid
stateDiagram-v2
    [*] --> Menu
    Menu --> RoundStart: zorluk seçildi
    RoundStart --> Fighting: 2.4 sn (TUR n → DÖVÜŞ!)
    Fighting --> SpecialAttack: ÖZEL düğmesi (süper dolu)
    SpecialAttack --> Fighting: rakibin canı kaldı
    SpecialAttack --> RoundEnd: rakibin canı bitti
    Fighting --> RoundEnd: can 0 ya da tur süresi doldu
    RoundEnd --> RoundStart: kimse 2 tur almadı
    RoundEnd --> MatchOver: biri 2 tur aldı
    MatchOver --> RoundStart: TEKRAR OYNA
    MatchOver --> Menu: ANA MENÜ
    Fighting --> Menu: MENÜ (iki dokunuş)
```

`Fighting` içinde her soru kendi döngüsünden geçer (`game::Exchange`):

```
Asking ──(ilk doğru)──► BlockWindow ──► Impact (0.6 sn) ──► Pause ──► Asking (yeni soru)
   │                       │ rakip doğru → blocked = true
   │                       │ rakip yanlış → sersemler
   ├─(yanlış)─► o oyuncu sersem, soru açık kalır
   └─(soru süresi)──► SÜRE DOLDU, soru tekrar havuzuna, Pause
```

Tur süresi yalnız `Asking` ve `BlockWindow` sırasında akar; canlandırmalar süreden yemez.

## 2. Modüller

| Dosya | Sorumluluk |
|---|---|
| `main.rs` | winit uygulaması: pencere (tam ekran), Touch/fare/klavye olaylarını `TouchRouter`a ve `Game`e iletme, 60 kare/sn zamanlama, `--onizleme` kipi |
| `input.rs` | `TouchRouter`: `touch_id → Side` sahipliği, iniş anında `Press` üretimi, fare öykünmesini bastırma |
| `math_engine.rs` | Zorluk aralıkları, soru üretimi, hata tabanlı çeldiriciler, maç içi uyarlanabilir tekrar |
| `combat.rs` | `Fighter` (can, süper, seri, sersemleme, poz), saldırı türleri, hasar ve blok kuralları |
| `game.rs` | Durum makinesi (`State`, `Exchange`), oyun kurallarının uygulanması, efekt olayları |
| `ui.rs` | `Layout` (tüm dokunma dikdörtgenleri), menü, HUD, paneller, tur/maç sonu ekranları |
| `render.rs` | `Canvas` (tiny-skia çizim yardımcıları, yazı, parça önbelleği; BGRA düzeninde çizer), geometrik dövüşçü iskeleti ve pozları, enerji topu, ekrana kopyalama |
| `sound.rs` | Program içinde üretilen efektler (doğru, yanlış, tekme, yumruk, blok, enerji, gong, bip, fanfar) ve Türkçe anonslar (videolardaki EMA Lightning sesiyle `tools/anons_uret.py` üretir, `assets/ses/*.wav` → `/usr/share/topla/ses`; kayıt yoksa espeak-ng); `game.rs` yalnız `Cue` bırakır, ana döngü çalar. PipeWire'da ALSA köprüsü (`pipewire-alsa`) gerekir |
| `sprite.rs` | PNG dövüşçü pozları: yeşil zemin silme, kırpma, ayak çapası, ölçek/aynalama, karakter listesi ve başlangıç seçimi (bkz. `assets/karakter/ISTEMLER.md`) |

## 3. Çoklu dokunma

```rust
pub struct TouchRouter {
    owners: HashMap<u64, Side>,   // touch_id → parmağın sahibi
    width: f32,
    last_touch: Option<Instant>,  // fare öykünmesini bastırmak için
}

match phase {
    Phase::Down => { let side = Side::from_x(x, width); owners.insert(id, side); Some(Press { id, side, x, y }) }
    Phase::Move => None,                        // sürüklenen parmak sahibini değiştirmez
    Phase::Up | Phase::Cancel => { owners.remove(&id); None }
}
```

* Her parmak **iniş anında** sol/sağ yarıya sahiplenilir. Kilit ya da "tek etkin dokunuş"
  durumu yoktur. İki çocuk aynı anda dokunduğunda iki ayrı `id` gelir, ikisi de işlenir.
* `Game::tap(side, x, y)` yalnız `side` oyuncusunun düğmelerine bakar. Orta çizgiyi geçen
  parmak rakibin düğmesine basamaz (`game::tests::dokunus_yalniz_kendi_tarafina`).
* Basma iniş anında sayılır (bırakmayı beklemez), böylece hız bonusu adil ölçülür.
* Fare tıklaması `MOUSE_ID` ile dokunuş gibi işlenir. Dokunuştan sonraki 0.8 sn içinde gelen
  fare olayları (X11 öykünmesi) yok sayılır.
* Orta çizgiye yakın kenarda panel boşluğu iki kat, iki el çarpışmasın diye.

## 4. Kurallar (`combat.rs`, `game.rs`, süreler `math_engine::Tempo`)

| Kural | Kolay | Orta | Zor |
|---|---|---|---|
| Sayılar | 1–9 | 10–99 | 100–999 |
| ÜÇLÜ TEKME (3 vuruş, toplam 18 hasar) | < 1.5 sn | < 4 sn | < 8 sn |
| ÇİFT TEKME (2 vuruş, toplam 12 hasar) | ≤ 3 sn | ≤ 8 sn | ≤ 15 sn |
| HAFİF VURUŞ (7 hasar) | daha yavaş | daha yavaş | daha yavaş |
| Blok penceresi (hasar %70 azalır) | 0.5 sn | 0.8 sn | 1 sn |
| Yanlış cevap: sersemleme | 1.5 sn | 3 sn | 5 sn |
| Soru süresi | 10 sn | 20 sn | 40 sn |
| Tur süresi | 60 sn | 90 sn | 120 sn |

* Can 100. Üst üste 3 doğru → ÖZEL SALDIRI, 28 hasar, bloklanamaz. 2 tur alan kazanır.
* **Rastgele basmak kazandırmaz:** sersemleme zorlukla uzar ve bir soruda yanlış yapan
  oyuncu aynı soruyu sonra bilse de yalnız HAFİF VURUŞ yapar.

## 5. Eğitsel kısım

* **Çeldiriciler** (`math_engine::distractors`), ağırlıklı seçim. Tek basamaklıda ±1, ±2, ±3,
  ±10 ve çıkarma karışıklığı. Büyük sayılarda unutulan elde (47+38 → 75), hiç eklenmemiş
  eldeler, ±10, ±100, ±1, ±2, ±9, ±11 ve son iki basamağın yer değiştirmesi.
* **Birler basamağı ele vermez:** iki ve üç basamaklıda en az bir çeldiricinin birler
  basamağı doğru cevapla aynıdır.
* **Aynı şıklar, farklı sıra:** iki oyuncu aynı dört sayıyı görür ama yerleri ayrı karışır.
  Yanındakinin dokunduğu yeri kopyalamak işe yaramaz.
* **Uyarlanabilir tekrar:** Yanlış yapılan ya da süresi dolan gerçek 3–4 soru sonra
  "TEKRAR" etiketiyle yeniden sorulur. Yine yanlışsa yeniden sıraya girer. Özel saldırı
  yüzünden yarıda kalan soru da geri gelir.
* **Maç sonu raporu:** Her oyuncu için doğru/yanlış, başarı yüzdesi, en uzun seri, en hızlı
  cevap ve "Tekrar çalış" listesi (ör. `47+38=85`).

## Çalıştırma

```sh
cargo run --release                      # tam ekran
TOPLA_PENCERE=1 cargo run --release        # 1600×900 pencere
cargo run --release -- --onizleme /tmp/k # pencere açmadan 11 örnek kare (PNG)
cargo run --release -- --deneme-karakter /tmp/k  # deneme poz görselleri (yeşil zemin)
cargo test                               # testler
cargo deb                                # Debian paketi
```

Klavye (deneme): 1. oyuncu `Q W A S` + `E` (özel), 2. oyuncu `O P K L` + `I`,
menüde `1 2 3`, `Esc` menü/çıkış, `F11` tam ekran, `M` ses aç/kapa.
Oyun içinde altta ortadaki **MENÜ** düğmesine 2.5 sn içinde iki kez dokunmak menüye döner.
Çocukların yanlışlıkla basmasını önler.

## Karakter seçimi

Zorluk seçilince `State::Select` açılır: her oyuncu kendi yarısındaki kartlardan birine dokunur,
rakipteki karakter alınamaz, DÖVÜŞ! maçı başlatır. Seçim `~/.config/topla/karakter` dosyasında
hatırlanır. Yeni karakter eklemek için `assets/karakter/ISTEMLER.md`.
