//! Sağlayıcıya gösterilecek döküm: seçilen günlerin kopmaları ve hız ölçümleri, PDF olarak.

use crate::gun::*;
use corseus_ortak::{
    chrono::NaiveDate,
    dil::iki,
    ikif,
    kabuk::sayi,
    takvim,
    yazdir::{yazdir, Hiza, Kagit, Nereye},
};
use std::path::Path;

const KOYU: u32 = 0x1E2A4A;
const SONUK: u32 = 0x6A6F80;
const KIRMIZI: u32 = 0xC8323A;
const CIZGI: u32 = 0xC9D3EA;

enum Satir {
    Baslik(String),
    Sutun([String; 4]),
    Veri([String; 4]),
    Not(String),
}
fn satirlar(l: &[(NaiveDate, Gun)], paket: u32) -> Vec<Satir> {
    let mut s = vec![Satir::Baslik(iki("Hattan doğan kopmalar", "Outages on the line").into())];
    let k: Vec<_> = l.iter().flat_map(|(d, g)| g.kopma.iter().filter(|k| !k.ev).map(move |k| (*d, k))).collect();
    if k.is_empty() {
        s.push(Satir::Not(iki("Bu günlerde kopma kaydedilmedi.", "No outages were recorded on these days.").into()));
    } else {
        s.push(Satir::Sutun([iki("Gün", "Date"), iki("Başladı", "Started"), iki("Bitti", "Ended"), iki("Süre", "Duration")].map(String::from)));
        let tam = |sn: u32| format!("{}:{:02}", saat(sn.min(86399)), sn.min(86399) % 60);
        s.extend(k.into_iter().map(|(d, k)| Satir::Veri([takvim::uzun(d), tam(k.bas), tam(k.son), sure(k.sure())])));
    }
    let h: Vec<_> = l.iter().filter(|x| !x.1.hiz.is_empty()).collect();
    if !h.is_empty() {
        s.push(Satir::Baslik(iki("Ölçülen hız, Mb/sn", "Measured speed, Mbps").into()));
        s.push(Satir::Sutun([iki("Gün", "Date"), iki("Ortalama indirme", "Average download"), iki("En düşük", "Lowest"), iki("Ortalama yükleme", "Average upload")].map(String::from)));
        for (d, g) in h {
            let o = g.ozet();
            let en = g.hiz.iter().map(|h| h.inen).fold(f32::MAX, f32::min);
            s.push(Satir::Veri([takvim::uzun(*d), bir(o.inen), bir(Some(en)), bir(o.yuk)]));
        }
        if paket > 0 {
            s.push(Satir::Not(ikif!("Abonelikteki hız: {paket} Mb/sn.", "Speed in the subscription: {paket} Mbps.")));
        }
    }
    s
}
pub fn bir(v: Option<f32>) -> String {
    v.map_or("—".into(), |v| sayi(v as f64, if v < 9.95 { 1 } else { 0 }))
}
pub fn dok(yol: &Path, l: &[(NaiveDate, Gun)], paket: u32) -> Result<(), String> {
    let s = satirlar(l, paket);
    let top = |f: &dyn Fn(&Ozet) -> u32| l.iter().map(|(_, g)| f(&g.ozet())).sum::<u32>();
    let (izle, adet, sn, ev) = (top(&|o| o.izlenen), top(&|o| o.kopma.0 as u32), top(&|o| o.kopma.1), top(&|o| o.ev.0 as u32));
    let aralik = match (l.first(), l.last()) {
        (Some(a), Some(b)) if a.0 != b.0 => format!("{} – {}", takvim::uzun(a.0), takvim::uzun(b.0)),
        (Some(a), _) => takvim::uzun(a.0),
        _ => String::new(),
    };
    const BOY: f32 = 6.6;
    let yuk = |x: &Satir| if let Satir::Baslik(_) = x { 15.0 } else { BOY };
    // Sayfalara bölünüş: ilk sayfada özet kutusu vardır.
    let bol = |k: &Kagit| {
        let (mut l, mut y, mut b) = (vec![], 74.0, 0);
        for (i, x) in s.iter().enumerate() {
            // Başlık sayfanın dibinde tek başına kalmaz.
            let gerek = if let Satir::Baslik(_) = x { 32.0 } else { BOY };
            if y + gerek > k.boy - 22.0 {
                l.push((b, i));
                (b, y) = (i, 20.0);
            }
            y += yuk(x);
        }
        l.push((b, s.len()));
        l
    };
    yazdir(Nereye::Pdf(yol.into()), iki("İnternet karnesi", "Internet report card"), false, |k| bol(k).len(), |no, k| {
        let (sol, en) = (18.0, k.en - 36.0);
        let yaz = |x: f32, y: f32, g: f32, m: &str, p: f32, kalin: bool, h: Hiza, r: u32| k.yazi([x, y, g, 10.0], m, p, "Segoe UI", kalin, h, r, true);
        let mut y = 20.0;
        if no == 0 {
            yaz(sol, 16.0, en, iki("İnternet karnesi", "Internet report card"), 22.0, true, Hiza::Sol, KOYU);
            yaz(sol, 27.0, en, &aralik, 11.5, false, Hiza::Sol, SONUK);
            let g = en / 3.0;
            for (i, (a, b, r)) in [
                (sure(izle), iki("izlendi", "monitored"), KOYU),
                (ikif!("{adet} kez", "{adet}×"), iki("hat koptu", "line dropped"), if adet > 0 { KIRMIZI } else { KOYU }),
                (if sn > 0 { sure(sn) } else { "0".into() }, iki("internet yoktu", "without internet"), if sn > 0 { KIRMIZI } else { KOYU }),
            ]
            .into_iter()
            .enumerate()
            {
                yaz(sol + g * i as f32, 39.0, g - 4.0, &a, 20.0, true, Hiza::Sol, r);
                yaz(sol + g * i as f32, 49.0, g - 4.0, b, 10.5, false, Hiza::Sol, SONUK);
            }
            if ev > 0 {
                yaz(sol, 58.5, en, &ikif!("Ayrıca modeme {ev} kez ulaşılamadı. Bu ev içi bir sorundur, yukarıdaki sayılara katılmadı.", "Times the modem itself was unreachable: {ev}. That is a problem inside the home and is not counted above."), 9.5, false, Hiza::Sol, SONUK);
            }
            k.dolu([sol, 68.0, en, 0.3], CIZGI);
            y = 74.0;
        }
        let sayfa = bol(k);
        let (a, b) = sayfa[no];
        let g = [en * 0.4, en * 0.2, en * 0.2, en * 0.2];
        for x in &s[a..b] {
            match x {
                Satir::Baslik(m) => {
                    yaz(sol, y + 4.0, en, m, 14.0, true, Hiza::Sol, KOYU);
                }
                Satir::Not(m) => {
                    yaz(sol, y + 1.0, en, m, 10.5, false, Hiza::Sol, SONUK);
                }
                Satir::Sutun(h) | Satir::Veri(h) => {
                    let bas = matches!(x, Satir::Sutun(_));
                    let mut sx = sol;
                    for (i, m) in h.iter().enumerate() {
                        yaz(sx, y + 0.8, g[i] - 2.0, m, if bas { 9.0 } else { 10.5 }, bas, Hiza::Sol, if bas { SONUK } else { KOYU });
                        sx += g[i];
                    }
                    k.dolu([sol, y + BOY - 0.2, en, 0.15], CIZGI);
                }
            }
            y += yuk(x);
        }
        yaz(sol, k.boy - 14.0, en * 0.8, iki("Bağlantı 1.1.1.1 ve 8.8.8.8 adreslerine birkaç saniyede bir sorularak, hız speed.cloudflare.com ile ölçüldü.", "Connection checked every few seconds against 1.1.1.1 and 8.8.8.8; speed measured with speed.cloudflare.com."), 8.0, false, Hiza::Sol, SONUK);
        yaz(sol + en * 0.8, k.boy - 14.0, en * 0.2, &format!("{} / {}", no + 1, sayfa.len()), 8.5, false, Hiza::Sag, SONUK);
    })
    .map(|_| ())
}