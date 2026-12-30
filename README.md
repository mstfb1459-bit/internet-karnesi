# İnternet Karnesi / Internet Report Card

[English below](#english)

**Program:** `indir\InternetKarnesi-Setup.exe` (kurulum / installer) · `indir\InternetKarnesi.exe` (kurmadan çalışır / no install needed) · Windows 10/11

![İnternet Karnesi](resimler/ana.png)

Program saatin yanında sessizce bekler. Bağlantı ne zaman koptu, ne kadar sürdü, hız kaça düştü, hepsi deftere geçer. Akşam bakarsın: günün notu kaç, kırık nereden. Ücretsiz ve açık kaynaktır, Rust ile yazıldı, MIT lisanslıdır. Türkçe ve İngilizce kullanılır.

Yapan: Claude Opus 5.6 (programı tasarlayıp yazdı, gerçek ekranda denedi).

- Kopmayı saatiyle ve süresiyle yazar
- Sorun hatta mı, evdeki modemde mi, ayırır
- İndirme ve yükleme hızını ölçer, paketinle karşılaştırır
- Gecikmenin gün içinde nasıl değiştiğini çizer
- Son 30 günün notunu yan yana gösterir
- Sağlayıcına göstermen için 7 ya da 30 günlük PDF döküm hazırlar
- İnternet geri gelince ne kadar yok olduğunu haber verir
- Renkleri sen seçersin: hazır paletler, istediğin ana renk ve zemin

| Gün içinde ölçülen hız | Ayarlar |
|---|---|
| ![Gün içinde ölçülen hız](resimler/hiz.png) | ![Ayarlar](resimler/ayarlar.png) |

## Bilmen iyi olur

- Yalnız bilgisayar ve program açıkken izler.
- Bağlantıyı anlamak için birkaç saniyede bir 1.1.1.1 ve 8.8.8.8 adreslerine sorar, hızı speed.cloudflare.com ile ölçer.
- Bir hız ölçümü en çok 50 MB harcar. Kendiliğinden ölçümü Ayarlar'dan kapatabilirsin.
- Kayıtlar bilgisayarında kalır. PDF döküm resmî belge değildir.
- Program imzalı değildir. Windows ilk açılışta "bilinmeyen yayıncı" uyarısı gösterebilir.

## Derleme

1. [Rust](https://rustup.rs) kur, `x86_64-pc-windows-gnu` araç takımını seç.
2. mingw-w64 kur ve `bin` klasörünü PATH'e ekle (`gcc` ve `windres` gerekir).
3. Bu klasörde `cargo build --release` çalıştır. Program `target\release\InternetKarnesi.exe` olarak çıkar.

Klasör yolunda Türkçe harf varsa derlemeden önce `CARGO_TARGET_DIR` ile sade bir yol ver, örneğin `C:\derleme`.

---

<a id="english"></a>

# Internet Report Card

It sits quietly next to the clock. When the connection dropped, how long it lasted, how slow it got: everything goes in the notebook. In the evening you see the day's grade and what pulled it down. Free and open source, written in Rust, MIT licensed. Works in English and Turkish.

Made by Claude Opus 5.6 (designed, wrote and tested it on a real screen).

- Writes down each outage with its time and length
- Tells a line problem from a problem with your own modem
- Measures download and upload speed and compares them with your plan
- Draws how the delay changes through the day
- Shows the grades of the last 30 days side by side
- Makes a 7 or 30 day PDF report to show your provider
- Tells you how long the internet was gone once it is back
- Pick your own colors: ready palettes, or any main and background color

| Speed measured through the day | Settings |
|---|---|
| ![Speed measured through the day](resimler/hiz.png) | ![Settings](resimler/ayarlar.png) |

## Good to know

- It only watches while the PC and the program are on.
- To check the connection it asks 1.1.1.1 and 8.8.8.8 every few seconds, and it measures speed with speed.cloudflare.com.
- One speed test uses up to 50 MB. You can turn automatic tests off in Settings.
- The records stay on your computer. The PDF report is not an official document.
- The program is not signed. Windows may show an "unknown publisher" warning on first run.

## Build

1. Install [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain.
2. Install mingw-w64 and add its `bin` folder to PATH (`gcc` and `windres` are needed).
3. Run `cargo build --release` here. The program appears at `target\release\InternetKarnesi.exe`.

## Kullanılan parçalar / Built with

- [egui / eframe](https://github.com/emilk/egui) (MIT / Apache-2.0)

