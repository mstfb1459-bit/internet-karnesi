//! Bir günün kaydı ve karnesi.

use corseus_ortak::{chrono::NaiveDate, dil::iki, ikif, kabuk::sayi};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Kopma {
    /// Günün saniyesi.
    pub bas: u32,
    pub son: u32,
    /// Modem de yanıt vermedi: sorun hatta değil, evin içinde.
    pub ev: bool,
}
impl Kopma {
    pub fn sure(&self) -> u32 {
        self.son.saturating_sub(self.bas)
    }
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Hiz {
    pub sn: u32,
    pub inen: f32,
    pub yuk: f32,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Gun {
    /// Dakika, ortalama gecikme (ms), cevapsız kalan yüzde. Yalnız izlenen dakikalar.
    pub dk: Vec<(u16, f32, u8)>,
    pub kopma: Vec<Kopma>,
    pub hiz: Vec<Hiz>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Karne {
    pub not: u8,
    /// Notu en çok kıran neden.
    pub neden: String,
}
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Ozet {
    /// İzlenen süre, saniye.
    pub izlenen: u32,
    pub gecikme: Option<f32>,
    pub kayip: f32,
    pub inen: Option<f32>,
    pub yuk: Option<f32>,
    /// Hattan doğan kopmalar: kaç kez, kaç saniye.
    pub kopma: (usize, u32),
    pub ev: (usize, u32),
}

impl Gun {
    pub fn yol(k: &Path, d: NaiveDate) -> PathBuf {
        k.join(format!("{}.json", d.format("%Y-%m-%d")))
    }
    pub fn oku(k: &Path, d: NaiveDate) -> Option<Gun> {
        corseus_ortak::serde_json::from_slice(&std::fs::read(Self::yol(k, d)).ok()?).ok()
    }
    pub fn ozet(&self) -> Ozet {
        let ort = |l: Vec<f32>| (!l.is_empty()).then(|| l.iter().sum::<f32>() / l.len() as f32);
        let mut g: Vec<f32> = self.dk.iter().filter(|d| d.1 > 0.0).map(|d| d.1).collect();
        g.sort_by(f32::total_cmp);
        let top = |ev: bool| self.kopma.iter().filter(|k| k.ev == ev).fold((0, 0), |a, k| (a.0 + 1, a.1 + k.sure()));
        let calisan: Vec<f32> = self.dk.iter().filter(|d| d.1 > 0.0).map(|d| d.2 as f32).collect();
        Ozet {
            izlenen: self.dk.len() as u32 * 60,
            // Ortanca: tek bir takılma günü kötü göstermesin.
            gecikme: g.get(g.len() / 2).copied(),
            kayip: ort(calisan).unwrap_or(0.0),
            inen: ort(self.hiz.iter().map(|h| h.inen).collect()),
            yuk: ort(self.hiz.iter().filter(|h| h.yuk > 0.0).map(|h| h.yuk).collect()),
            kopma: top(false),
            ev: top(true),
        }
    }
    /// `paket`: abonelikte söz verilen hız, Mb/sn; 0 ise bilinmiyor.
    pub fn karne(&self, paket: u32) -> Option<Karne> {
        let o = self.ozet();
        if self.dk.len() < 5 {
            return None;
        }
        let kademe = |v: f32, l: &[(f32, f32)]| l.iter().rev().find(|(s, _)| v >= *s).map_or(0.0, |x| x.1);
        let mut l: Vec<(f32, String)> = vec![];
        if o.kopma.0 > 0 {
            let en = self.kopma.iter().filter(|k| !k.ev).max_by_key(|k| k.sure()).unwrap();
            let (s, u) = (saat(en.bas), sure(en.sure()));
            let k = (o.kopma.0 as f32 * 0.6).min(3.0) + (o.kopma.1 as f32 / o.izlenen as f32 * 60.0).min(5.0);
            l.push((k, if o.kopma.0 == 1 { ikif!("Saat {s} kopması {u} sürdü.", "The outage at {s} lasted {u}.") } else { ikif!("{} kez koptu, en uzunu {s} saatinde {u}.", "It dropped {} times, longest at {s} for {u}.", o.kopma.0) }));
        }
        if let Some(g) = o.gecikme {
            l.push((kademe(g, &[(40.0, 0.5), (60.0, 1.0), (90.0, 1.5), (130.0, 2.5), (220.0, 3.5)]), ikif!("Gecikme yüksek: {} ms.", "The delay is high: {} ms.", sayi(g as f64, 0))));
        }
        l.push((kademe(o.kayip, &[(1.0, 0.5), (3.0, 1.5), (8.0, 3.0)]), ikif!("Her 100 istekten {} tanesi cevapsız kaldı.", "{} of every 100 requests got no answer.", sayi(o.kayip.ceil() as f64, 0))));
        if let Some(h) = o.inen {
            if paket > 0 {
                let y = h / paket as f32;
                let k = if y < 0.25 { 4.0 } else if y < 0.5 { 2.5 } else if y < 0.8 { 1.0 } else { 0.0 };
                l.push((k, ikif!("Hız paketinin yüzde {} kadarı.", "You get {}% of the speed you pay for.", sayi(y as f64 * 100.0, 0))));
            } else {
                let k = if h < 8.0 { 3.0 } else if h < 16.0 { 1.5 } else if h < 25.0 { 0.7 } else { 0.0 };
                l.push((k, ikif!("İndirme yavaş: {} Mb/sn.", "Downloads are slow: {} Mbps.", sayi(h as f64, 0))));
            }
        }
        let kir: f32 = l.iter().map(|x| x.0).sum();
        let not = (10.0 - kir).round().clamp(1.0, 10.0) as u8;
        let en = l.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 > 0.0);
        Some(Karne { not, neden: en.map_or_else(|| iki("Kopma yok, gecikme düşük. Böyle devam.", "No outages, low delay. Keep it up.").into(), |x| x.1) })
    }
}
pub fn not_adi(n: u8) -> &'static str {
    match n {
        9.. => iki("Pekiyi", "Excellent"),
        7..=8 => iki("İyi", "Good"),
        5..=6 => iki("Orta", "Fair"),
        3..=4 => iki("Geçer", "Poor"),
        _ => iki("Zayıf", "Failing"),
    }
}
pub fn saat(sn: u32) -> String {
    format!("{:02}:{:02}", sn / 3600, sn / 60 % 60)
}
pub fn sure(sn: u32) -> String {
    match sn {
        0..60 => ikif!("{sn} sn", "{sn} sec"),
        60..3600 => ikif!("{} dk", "{} min", (sn + 30) / 60),
        _ => {
            let (s, d) = ((sn + 30) / 3600, (sn + 30) / 60 % 60);
            if d == 0 { ikif!("{s} sa", "{s} h") } else { ikif!("{s} sa {d} dk", "{s} h {d} min") }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    fn gun() -> Gun {
        Gun { dk: (0..1440).map(|i| (i, 18.0, 0)).collect(), ..Default::default() }
    }
    #[test]
    fn notlar() {
        let mut g = gun();
        assert_eq!(g.karne(0).unwrap().not, 10);
        g.kopma = vec![Kopma { bas: 35000, son: 35540, ev: false }, Kopma { bas: 64800, son: 64920, ev: false }, Kopma { bas: 100, son: 4000, ev: true }];
        g.hiz = vec![Hiz { sn: 0, inen: 74.0, yuk: 9.0 }];
        // İki kopma, 11 dakika; ev içi kopma notu kırmaz.
        assert_eq!((g.karne(0).unwrap().not, g.ozet().kopma), (8, (2, 660)));
        assert_eq!(g.karne(100).unwrap().not, 7);
        assert_eq!(g.karne(400).unwrap().not, 4);
        assert_eq!(Gun::default().karne(0), None);
        let kotu = Gun { dk: (0..60).map(|i| (i, 300.0, 20)).collect(), hiz: vec![Hiz { sn: 0, inen: 2.0, yuk: 0.0 }], ..Default::default() };
        assert_eq!(kotu.karne(0).unwrap().not, 1);
    }
    #[test]
    fn yazilar() {
        assert_eq!((sure(45), sure(400), sure(3600), sure(5400), saat(52320)), ("45 sn".into(), "7 dk".into(), "1 sa".into(), "1 sa 30 dk".into(), "14:32".into()));
    }
}