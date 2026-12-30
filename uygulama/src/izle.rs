//! Arka plandaki bekçi: birkaç saniyede bir bağlantıya bakar, günün kaydını tutar.

use crate::{
    ag::{self, Sonuc},
    gun::*,
};
use corseus_ortak::{
    chrono::{Local, NaiveDate, Timelike},
    depo::guvenli_yaz,
    egui, serde_json, win,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const ARA: u64 = 3;
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Hal {
    #[default]
    Basliyor,
    Var(f32),
    /// Günün saniyesi, ev içi mi.
    Yok(u32, bool),
}
#[derive(Default)]
pub struct Durum {
    pub gun: Gun,
    pub tarih: NaiveDate,
    pub hal: Hal,
    /// Hız ölçümü sürüyor: yükleme mi, şu anki hız.
    pub olcum: Option<(bool, f32)>,
    /// Elle istenen ölçüm sonuç vermedi.
    pub olmadi: bool,
    /// Biten kopma: arayüz haber versin.
    pub haber: Option<Kopma>,
    pub surum: u32,
}
pub struct Izleyici {
    pub d: Arc<Mutex<Durum>>,
    pub iste: Arc<AtomicBool>,
    /// Kaç saatte bir hız ölçülsün; 0: yalnız istenince.
    pub ara: Arc<AtomicU32>,
    dur: Arc<AtomicBool>,
    is: Option<std::thread::JoinHandle<()>>,
}
fn simdi() -> (NaiveDate, u32) {
    let n = Local::now();
    (n.date_naive(), n.num_seconds_from_midnight())
}
impl Izleyici {
    pub fn basla(klasor: PathBuf, ara: u32, ctx: egui::Context, pencere: isize) -> Self {
        let _ = std::fs::create_dir_all(&klasor);
        let t = simdi().0;
        let d = Arc::new(Mutex::new(Durum { gun: Gun::oku(&klasor, t).unwrap_or_default(), tarih: t, ..Default::default() }));
        let (iste, ara, dur) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(ara)), Arc::new(AtomicBool::new(false)));
        let is = {
            let (d, iste, ara, dur) = (d.clone(), iste.clone(), ara.clone(), dur.clone());
            std::thread::spawn(move || Bekci { d, iste, ara, dur, klasor, ctx, pencere, dk: None, kop: None, yazildi: Instant::now(), kirli: false, sonra: None }.calis())
        };
        Self { d, iste, ara, dur, is: Some(is) }
    }
}
impl Drop for Izleyici {
    fn drop(&mut self) {
        self.dur.store(true, Relaxed);
        if let Some(i) = self.is.take() {
            let _ = i.join();
        }
    }
}
struct Bekci {
    d: Arc<Mutex<Durum>>,
    iste: Arc<AtomicBool>,
    ara: Arc<AtomicU32>,
    dur: Arc<AtomicBool>,
    klasor: PathBuf,
    ctx: egui::Context,
    pencere: isize,
    /// Toplanan dakika: hangisi, süreler, bakış ve cevapsız sayısı.
    dk: Option<(u16, f32, u32, u32, u32)>,
    /// Şüpheli ya da kesin kopma: başlangıcı, bakış sayısı, ev içi görülme sayısı.
    kop: Option<(u32, u32, u32)>,
    yazildi: Instant,
    kirli: bool,
    /// Kendiliğinden ölçüm bundan önce denenmez.
    sonra: Option<Instant>,
}
impl Bekci {
    fn haber(&self, zorla: bool) {
        self.d.lock().unwrap().surum += 1;
        if zorla || win::gorunur(self.pencere) {
            self.ctx.request_repaint();
        }
    }
    fn yaz(&mut self) {
        if !std::mem::take(&mut self.kirli) {
            return;
        }
        self.yazildi = Instant::now();
        let (y, b) = {
            let d = self.d.lock().unwrap();
            (Gun::yol(&self.klasor, d.tarih), serde_json::to_vec(&d.gun))
        };
        if let Ok(b) = b {
            if guvenli_yaz(&y, &b).is_err() {
                self.kirli = true;
            }
        }
    }
    fn dakika_kapat(&mut self) {
        if let Some((m, top, say, bak, yok)) = self.dk.take() {
            let mut d = self.d.lock().unwrap();
            let v = (m, if say > 0 { (top / say as f32 * 10.0).round() / 10.0 } else { 0.0 }, (yok * 100 / bak.max(1)) as u8);
            match d.gun.dk.binary_search_by_key(&m, |x| x.0) {
                Ok(i) => d.gun.dk[i] = v,
                Err(i) => d.gun.dk.insert(i, v),
            }
            drop(d);
            self.kirli = true;
        }
    }
    /// Kopmayı kayda geçirir; süren kopma her bakışta uzar.
    fn kopma_yaz(&mut self, son: u32) {
        let Some((bas, n, ev)) = self.kop else { return };
        let k = Kopma { bas, son: son.max(bas + 1), ev: ev * 2 > n };
        let mut d = self.d.lock().unwrap();
        match d.gun.kopma.iter_mut().find(|x| x.bas == bas) {
            Some(x) => *x = k,
            None => d.gun.kopma.push(k),
        }
        d.hal = Hal::Yok(bas, k.ev);
        drop(d);
        self.kirli = true;
    }
    fn ara_ver(&mut self) {
        self.dakika_kapat();
        self.kop = None;
    }
    fn calis(&mut self) {
        let mut sira = 0;
        let mut son_bakis = Instant::now();
        let mut son_saat = std::time::SystemTime::now();
        // Yeni uyanan bilgisayarın ağa bağlanması birkaç saniye sürer; o kopma sayılmaz.
        let mut tanis = true;
        let mut tanis_t = Instant::now();
        while !self.dur.load(Relaxed) {
            let gecen = son_saat.elapsed().unwrap_or(Duration::ZERO).max(son_bakis.elapsed());
            let (t, _) = simdi();
            if gecen > Duration::from_secs(45) {
                if let Some((_, n, _)) = self.kop {
                    if n < 2 { self.kop = None; }
                }
                self.ara_ver();
                (tanis, tanis_t) = (true, Instant::now());
            }
            son_bakis = Instant::now();
            son_saat = std::time::SystemTime::now();
            if t != self.d.lock().unwrap().tarih {
                // Gece yarısı: eski gün kapanır, süren kopma yeni günde sıfırdan sürer.
                self.dakika_kapat();
                let suren = self.kop.filter(|k| k.1 >= 2);
                if suren.is_some() {
                    self.kopma_yaz(86400);
                }
                self.yaz();
                let mut d = self.d.lock().unwrap();
                d.gun = Gun::oku(&self.klasor, t).unwrap_or_default();
                d.tarih = t;
                drop(d);
                self.kop = suren.map(|(_, n, e)| (0, n, e));
            }
            let s = ag::bak(sira);
            sira += 1;
            let (t2, sn) = simdi();
            if t2 != t {
                continue;
            }
            let m = (sn / 60) as u16;
            if self.dk.is_some_and(|x| x.0 != m) {
                self.dakika_kapat();
            }
            let bagli = matches!(s, Sonuc::Var(..));
            if tanis && !bagli && tanis_t.elapsed().as_secs() < 40 {
                self.uyu();
                continue;
            }
            tanis = false;
            let x = self.dk.get_or_insert((m, 0.0, 0, 0, 0));
            x.3 += 1;
            match s {
                Sonuc::Var(ms, kayip) => {
                    x.1 += ms;
                    x.2 += 1;
                    x.4 += kayip as u32;
                    if let Some((bas, n, _)) = self.kop {
                        if n >= 2 {
                            self.kopma_yaz(sn);
                            let mut d = self.d.lock().unwrap();
                            d.haber = d.gun.kopma.iter().find(|k| k.bas == bas).copied();
                            drop(d);
                            self.yazildi = Instant::now() - Duration::from_secs(600);
                        }
                        self.kop = None;
                    }
                    self.d.lock().unwrap().hal = Hal::Var(ms);
                }
                _ => {
                    x.4 += 1;
                    let e = (s == Sonuc::EvYok) as u32;
                    let k = self.kop.get_or_insert((sn.saturating_sub(2), 0, 0));
                    k.1 += 1;
                    k.2 += e;
                    // Tek cevapsız bakış kopma değildir.
                    if k.1 >= 2 {
                        let ilk = k.1 == 2;
                        self.kopma_yaz(sn);
                        if ilk {
                            self.haber(true);
                        }
                    }
                }
            }
            let zorla = self.d.lock().unwrap().haber.is_some();
            self.haber(zorla);
            if self.yazildi.elapsed().as_secs() >= 300 {
                self.yaz();
            }
            if bagli {
                self.hiz(sn);
            }
            self.uyu();
        }
        self.dakika_kapat();
        self.yaz();
    }
    fn hiz(&mut self, sn: u32) {
        let elle = self.iste.swap(false, Relaxed);
        let ara = self.ara.load(Relaxed) * 3600;
        let son = self.d.lock().unwrap().gun.hiz.last().map(|h| h.sn);
        let vakti = ara > 0 && son.map_or(sn > 60, |s| sn >= s + ara);
        if !elle {
            if !vakti || self.sonra.is_some_and(|t| Instant::now() < t) {
                return;
            }
            // Kotalı bağlantıda ya da ölçüm olmayınca hemen yeniden denenmez.
            self.sonra = Some(Instant::now() + Duration::from_secs(600));
            if ag::kotali() {
                return;
            }
        }
        let d = self.d.clone();
        d.lock().unwrap().olcum = Some((false, 0.0));
        self.haber(false);
        let (ctx, p) = (self.ctx.clone(), self.pencere);
        let r = ag::hiz_olc(&self.dur, &|y, h| {
            d.lock().unwrap().olcum = Some((y, h));
            if win::gorunur(p) {
                ctx.request_repaint();
            }
        });
        let mut d = self.d.lock().unwrap();
        d.olcum = None;
        match r {
            Some((inen, yuk)) => {
                let y = |v: f32| (v * 10.0).round() / 10.0;
                d.gun.hiz.push(Hiz { sn, inen: y(inen), yuk: y(yuk) });
                self.kirli = true;
            }
            None if elle => d.olmadi = true,
            None => {}
        }
        drop(d);
        self.haber(false);
    }
    fn uyu(&self) {
        let t = Instant::now();
        while t.elapsed().as_secs() < ARA && !self.dur.load(Relaxed) && !self.iste.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}