# Toplama Dövüşü

*Addition fighting game for two players on touch boards.*

[BacakOS](https://github.com/ortancasamuray/BacakOS) dokunmatik tahtaları (1920×1080 / 4K)
için iki kişilik, bölünmüş ekran eğitsel oyun. Sol yarı 1. oyuncunun (mavi),
sağ yarı 2. oyuncunun (turuncu); iki oyuncu aynı anda kendi yarısına dokunur.

Doğru cevaba ilk dokunan oyuncunun karakteri saldırır. Sayıların basamak sayısı zorluğa göre değişir; iki tur alan maçı kazanır.

- Kolay: tek basamaklı, Orta: iki basamaklı, Zor: üç basamaklı sayılar
- Süreler zorluğa göre ayarlanır; çeldiriciler unutulan elde gibi sık yapılan hatalardan gelir
- Çabuk cevaba ÜÇLÜ TEKME, biraz yavaşına ÇİFT TEKME
- Karakter seçimi: karateci, tekvandocu ve mavi kıyafetli eşleri
- Blok, süper göstergesi ve ÖZEL saldırı
- Doğru cevaplara sesli övgü ve anonslar
- MENÜ ekranın altında ortada (iki kez dokunma); düğmeler kenarlarda
- Çoklu dokunma: her parmak kendi yarısına yönlendirilir

## Kurulum

```sh
sudo apt install ./topla_0.1.0-3_amd64.deb
```

## Derleme

Rust (2021) gerekir. Çizim CPU'da yapılır (`winit` + `softbuffer` + `tiny-skia`
+ `fontdue`), ses `rodio` ile; GPU sürücüsü ya da oyun motoru gerekmez. Yazı
için sistemde DejaVu Sans Bold (`fonts-dejavu-core`) bulunmalıdır.

```sh
cargo run --release          # çalıştır
cargo test --release         # testler
cargo deb                    # Debian paketi (cargo-deb)
```

Tasarım, durum makinesi, modüller ve kurallar: [TASARIM.md](TASARIM.md).

## Lisans

[GNU Genel Kamu Lisansı 3.0](LICENSE) ya da (isteğe bağlı olarak) daha sonraki bir sürümü
(GPL-3.0-or-later).
