#![windows_subsystem = "windows"]
//! İnternet Karnesi: bağlantıyı gün boyu izler, kopmaları ve hızı deftere yazar, güne not verir.

mod ag;
mod dokum;
mod gun;
mod izle;

use corseus_ortak::{
    chrono::{Local, NaiveDate, Timelike},
    depo::{bitti, Depo, Is},
    dil::iki,
    dosya,
    egui::{self, pos2, vec2, Align, Align2, Color32, Id, Layout, Rect, ScrollArea, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType},
    ikif,
    kabuk::{self, sayi, Bilgi, Kabuk, Uygulama},
    takvim,
    tema::{self, ikon, ince, kalin, yazi, Tur},
    ton, win,
};
use gun::*;
use izle::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::Ordering::Relaxed,
    time::Duration,
};

static BILGI: Bilgi = Bilgi {
    kimlik: "InternetKarnesi",
    ad: ("İnternet Karnesi", "Internet Report Card"),
    surum: env!("CARGO_PKG_VERSION"),
    simge: include_bytes!(concat!(env!("OUT_DIR"), "/simge64.rgba")),
    takim: [0xFBF7EC, 0xF3ECD9, 0xFFFDF6, 0xF6F0DF, 0xDDD3BC, 0x1E2A4A, 0x5F6577, 0x2F5FC4, 0x2149A0, 0x8FB0F5, 0x1E2A4A],
    boy: [960.0, 690.0],
    en_az: [820.0, 620.0],
    tepsili: true,
    yazilar: &[],
};
/// Defter çizgilerinin aralığı.
const CIZGI: f32 = 28.0;
const GUN_SAYISI: i64 = 30;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Veri {
    /// Abonelikteki hız, Mb/sn; 0: yazılmamış.
    paket: u32,
    /// Kaç saatte bir hız ölçülür; 0: yalnız istenince.
    ara: u32,
    haber: bool,
    hiz_grafik: bool,
}
impl Default for Veri {
    fn default() -> Self {
        Self { paket: 0, ara: 3, haber: true, hiz_grafik: false }
    }
}
struct Program {
    d: Depo<Veri>,
    klasor: PathBuf,
    iz: Izleyici,
    /// Geçmiş günler; bugün bekçiden gelir.
    eski: BTreeMap<NaiveDate, Gun>,
    oku: Option<Is<BTreeMap<NaiveDate, Gun>>>,
    bugun: Gun,
    tarih: NaiveDate,
    hal: Hal,
    olcum: Option<(bool, f32)>,
    surum: u32,
    /// Bakılan gün; boşsa bugün.
    bak: Option<NaiveDate>,
    gunler: u32,
    yer: Option<Is<Option<PathBuf>>>,
    yaz: Option<Is<Result<PathBuf, String>>>,
    cikti: Option<PathBuf>,
}

fn main() {
    kabuk::calistir(&BILGI, |k| {
        let d: Depo<Veri> = Depo::ac(k.veri.join("secim.json"));
        let klasor = k.veri.join("gunler");
        let iz = Izleyici::basla(klasor.clone(), d.ara, k.ctx.clone(), k.sahip);
        let mut p = Program { d, klasor, iz, eski: BTreeMap::new(), oku: None, bugun: Gun::default(), tarih: takvim::bugun(), hal: Hal::Basliyor, olcum: None, surum: u32::MAX, bak: None, gunler: 7, yer: None, yaz: None, cikti: None };
        p.gecmis(k);
        p
    });
}
fn kirmizi() -> Color32 {
    ton::okunur(Color32::from_rgb(0xC8, 0x32, 0x3A), ton::zemin(), 4.5)
}

impl Program {
    fn gecmis(&mut self, k: &Kabuk) {
        let (y, t) = (self.klasor.clone(), self.tarih);
        self.oku = Some(Is::basla(&k.ctx, move |_| (1..=60).filter_map(|i| { let d = t - corseus_ortak::chrono::Duration::days(i); Some((d, Gun::oku(&y, d)?)) }).collect()));
    }
    fn gun(&self, d: NaiveDate) -> Option<&Gun> {
        if d == self.tarih { Some(&self.bugun) } else { self.eski.get(&d) }
    }
    fn dok(&mut self, k: &Kabuk, y: PathBuf) {
        let bas = self.tarih - corseus_ortak::chrono::Duration::days(self.gunler as i64 - 1);
        let mut l: Vec<(NaiveDate, Gun)> = self.eski.range(bas..).map(|(d, g)| (*d, g.clone())).collect();
        l.push((self.tarih, self.bugun.clone()));
        let paket = self.d.paket;
        self.yaz = Some(Is::basla(&k.ctx, move |_| dokum::dok(&y, &l, paket).map(|_| y)));
    }

    fn grafik(&self, ui: &mut Ui, r: Rect, g: &Gun, bugun: bool) {
        let p = ui.painter();
        let x = |sn: f32| r.left() + sn / 86400.0 * r.width();
        let hiz = self.d.hiz_grafik;
        let en = if hiz { g.hiz.iter().map(|h| h.inen).fold(self.d.paket as f32, f32::max).max(10.0) * 1.12 } else {
            let mut l: Vec<f32> = g.dk.iter().map(|d| d.1).collect();
            l.sort_by(f32::total_cmp);
            // Tek tük fırlamalar bütün çizgiyi yere yapıştırmasın.
            (l.get(l.len() * 98 / 100).copied().unwrap_or(0.0) * 1.35).max(34.0)
        };
        let y = |v: f32| r.bottom() - (v / en).clamp(0.0, 1.0) * r.height();
        // Kopmalar sayfayı boydan boya boyar.
        for k in &g.kopma {
            let q = Rect::from_min_max(pos2(x(k.bas as f32), r.top()), pos2(x(k.son as f32).max(x(k.bas as f32) + 2.5), r.bottom()));
            p.rect_filled(q, 1.0, if k.ev { ton::sonuk().gamma_multiply(0.35) } else { kirmizi().gamma_multiply(0.38) });
        }
        p.hline(r.x_range(), r.bottom(), Stroke::new(1.2_f32, ton::sonuk()));
        for s in (0..=24).step_by(3) {
            let sx = x(s as f32 * 3600.0);
            p.vline(sx, (r.bottom() - 4.0)..=(r.bottom() + 3.0), Stroke::new(1.0_f32, ton::sonuk()));
            p.text(pos2(sx, r.bottom() + 6.0), if s == 0 { Align2::LEFT_TOP } else if s == 24 { Align2::RIGHT_TOP } else { Align2::CENTER_TOP }, format!("{s:02}"), yazi(12.5), ton::sonuk());
        }
        // Ölçek: yüksekliğin yarısına yakın yuvarlak bir değer.
        let b = [5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0].into_iter().rev().find(|b| *b < en * 0.7).unwrap_or(5.0);
        p.hline((r.left() - 7.0)..=(r.left() - 1.0), y(b), Stroke::new(1.0_f32, ton::sonuk()));
        p.text(pos2(r.left() + 3.0, y(b)), Align2::LEFT_CENTER, format!("{} {}", sayi(b as f64, 0), if hiz { iki("Mb/sn", "Mbps") } else { "ms" }), yazi(12.5), ton::sonuk());
        let kalem = Stroke::new(2.0_f32, ton::bakir());
        if hiz {
            if self.d.paket > 0 {
                let py = y(self.d.paket as f32);
                p.extend(Shape::dashed_line(&[pos2(r.left(), py), pos2(r.right(), py)], Stroke::new(1.3_f32, ton::sonuk()), 6.0, 5.0));
                p.text(pos2(r.right(), py - 3.0), Align2::RIGHT_BOTTOM, ikif!("paketin {} Mb/sn", "your plan: {} Mbps", self.d.paket), yazi(12.0), ton::sonuk());
            }
            let l: Vec<_> = g.hiz.iter().map(|h| pos2(x(h.sn as f32), y(h.inen))).collect();
            p.add(Shape::line(l.clone(), kalem));
            for (q, h) in l.iter().zip(&g.hiz) {
                p.circle_filled(*q, 4.5, ton::bakir());
                p.circle_filled(*q, 2.0, ton::zemin());
                let sag = q.x > r.right() - 30.0;
                p.text(*q + vec2(if sag { -4.0 } else { 0.0 }, -8.0), if sag { Align2::RIGHT_BOTTOM } else { Align2::CENTER_BOTTOM }, dokum::bir(Some(h.inen)), kalin(12.5), ton::yazi());
            }
            if l.is_empty() {
                p.text(r.center(), Align2::CENTER_CENTER, iki("Bu gün hız ölçülmedi", "Speed wasn't measured this day"), yazi(15.0), ton::sonuk());
            }
        } else {
            // Piksel başına bir nokta yeter; izlenmeyen aralıkta çizgi kopar.
            let mut l: Vec<egui::Pos2> = vec![];
            let mut son = 0u16;
            let adim = (1440.0 / r.width() * 2.0).ceil().max(1.0) as usize;
            for d in g.dk.chunks(adim) {
                let (n, t) = d.iter().filter(|d| d.1 > 0.0).fold((0, 0.0), |a, d| (a.0 + 1, a.1 + d.1));
                if d[0].0 > son + 3 || n == 0 {
                    p.add(Shape::line(std::mem::take(&mut l), kalem));
                }
                son = d[d.len() - 1].0;
                if n > 0 {
                    l.push(pos2(x(d[0].0 as f32 * 60.0), y(t / n as f32)));
                }
            }
            if l.len() == 1 {
                p.circle_filled(l[0], 2.0, ton::bakir());
            }
            p.add(Shape::line(l, kalem));
            if g.dk.is_empty() && !bugun {
                p.text(r.center(), Align2::CENTER_CENTER, iki("Bu gün izlenmedi", "Not monitored this day"), yazi(15.0), ton::sonuk());
            }
        }
        // Fareyle gezince o dakikanın değeri.
        let c = ui.interact(r, Id::new("grafik"), Sense::hover());
        if let Some(q) = c.hover_pos() {
            let sn = ((q.x - r.left()) / r.width() * 86400.0) as u32;
            let m = if let Some(k) = g.kopma.iter().find(|k| x(k.bas as f32) - 3.0 <= q.x && q.x <= x(k.son as f32) + 3.0) {
                format!("{}  {}  {}", saat(k.bas), sure(k.sure()), if k.ev { iki("modeme ulaşılamadı", "modem unreachable") } else { iki("internet yoktu", "no internet") })
            } else if let Ok(i) = g.dk.binary_search_by_key(&((sn / 60) as u16), |d| d.0) {
                format!("{}  {} ms", saat(sn), sayi(g.dk[i].1 as f64, 0))
            } else {
                return;
            };
            let p = ui.painter();
            p.vline(q.x, r.y_range(), Stroke::new(1.0_f32, ton::sonuk().gamma_multiply(0.6)));
            c.on_hover_text_at_pointer(m);
        }
    }
    fn damga(&self, ui: &Ui, o: egui::Pos2, k: Option<&Karne>) {
        let p = ui.painter();
        let c = kirmizi();
        match k {
            Some(k) => {
                p.circle_stroke(o, 51.0, Stroke::new(3.6_f32, c));
                p.circle_stroke(o, 45.5, Stroke::new(1.0_f32, c));
                p.text(o + vec2(0.0, -9.0), Align2::CENTER_CENTER, k.not, kalin(42.0), c);
                p.text(o + vec2(0.0, 23.0), Align2::CENTER_CENTER, not_adi(k.not), kalin(14.0), c);
            }
            None => {
                let l: Vec<_> = (0..=48).map(|i| o + egui::Vec2::angled(i as f32 / 48.0 * std::f32::consts::TAU) * 50.0).collect();
                p.extend(Shape::dashed_line(&l, Stroke::new(1.5_f32, ton::sonuk()), 6.0, 5.0));
                let g = p.layout(iki("Not birazdan", "Grade coming soon").into(), yazi(13.5), ton::sonuk(), 76.0);
                p.galley(o - vec2(38.0, g.size().y / 2.0), g, ton::sonuk());
            }
        }
    }
    fn sayilar(&self, ui: &Ui, r: Rect, o: &Ozet) {
        let p = ui.painter();
        let mut x = r.left();
        let mut yaz = |a: String, b: String, c: Color32| {
            let g = p.layout_no_wrap(a, kalin(25.0), c);
            let h = p.layout_no_wrap(b, yazi(15.0), if c == ton::yazi() { ton::sonuk() } else { c });
            let (gw, hw) = (g.size().x, h.size().x);
            p.galley(pos2(x, r.bottom() - g.size().y), g, c);
            p.galley(pos2(x + gw + 6.0, r.bottom() - h.size().y - 4.0), h, c);
            x += gw + hw + 36.0;
        };
        if o.inen.is_some() {
            yaz(dokum::bir(o.inen), iki("Mb/sn indirme", "Mbps down").into(), ton::yazi());
        }
        if o.yuk.is_some() {
            yaz(dokum::bir(o.yuk), iki("Mb/sn yükleme", "Mbps up").into(), ton::yazi());
        }
        if let Some(g) = o.gecikme {
            yaz(sayi(g as f64, 0), iki("ms gecikme", "ms delay").into(), ton::yazi());
        }
        if o.kopma.0 > 0 {
            let u = sure(o.kopma.1);
            yaz(o.kopma.0.to_string(), if o.kopma.0 == 1 { ikif!("kopma, {u}", "outage, {u}") } else { ikif!("kopma, {u}", "outages, {u}") }, kirmizi());
        } else if o.izlenen > 0 {
            yaz("0".into(), iki("kopma", "outages").into(), ton::yazi());
        }
    }
    fn kopmalar(&self, ui: &mut Ui, r: Rect, g: &Gun, karne: Option<&Karne>, bugun: bool) {
        let p = ui.painter().clone();
        let satir = |i: usize| r.top() + (i as f32 + 0.5) * CIZGI;
        if let Some(k) = karne {
            let q = p.layout(k.neden.clone(), kalin(15.5), kirmizi(), r.width());
            p.galley(pos2(r.left(), satir(0) - 11.0), q, kirmizi());
        } else {
            let m = if bugun { iki("Birkaç dakika izledikten sonra not verilir.", "A grade appears after a few minutes of watching.") } else { iki("Bu gün not verecek kadar izlenmedi.", "Not enough data for a grade this day.") };
            p.text(pos2(r.left(), satir(0)), Align2::LEFT_CENTER, m, yazi(15.0), ton::sonuk());
        }
        let l = Rect::from_min_max(pos2(r.left(), r.top() + CIZGI), r.max);
        ui.allocate_new_ui(UiBuilder::new().max_rect(l), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().id_salt("kopmalar").auto_shrink(false).show(ui, |ui| {
                for k in g.kopma.iter().rev() {
                    let q = ui.allocate_space(vec2(ui.available_width(), CIZGI)).1;
                    let p = ui.painter();
                    let c = if k.ev { ton::sonuk() } else { ton::yazi() };
                    p.text(pos2(q.left(), q.center().y), Align2::LEFT_CENTER, saat(k.bas), kalin(15.0), c);
                    p.text(pos2(q.left() + 60.0, q.center().y), Align2::LEFT_CENTER, sure(k.sure()), yazi(15.0), c);
                    p.text(pos2(q.left() + 148.0, q.center().y), Align2::LEFT_CENTER, if k.ev { iki("modeme ulaşılamadı", "modem unreachable") } else { iki("internet yoktu", "no internet") }, yazi(15.0), c);
                }
            });
        });
    }
    fn takvim_ciz(&mut self, ui: &mut Ui, r: Rect, secili: NaiveDate) {
        let en = (r.width() + 5.0) / 10.0;
        ui.painter().text(pos2(r.left(), r.top() + CIZGI / 2.0), Align2::LEFT_CENTER, iki("Son 30 gün", "Last 30 days"), kalin(15.0), ton::yazi());
        for i in 0..GUN_SAYISI {
            let d = self.tarih - corseus_ortak::chrono::Duration::days(GUN_SAYISI - 1 - i);
            let q = Rect::from_min_size(pos2(r.left() + (i % 10) as f32 * en, r.top() + CIZGI + 4.0 + (i / 10) as f32 * (en + 1.0)), vec2(en - 5.0, en - 5.0));
            let not = self.gun(d).and_then(|g| g.karne(self.d.paket)).map(|k| k.not);
            let c = ui.interact(q, Id::new(("gun", d)), Sense::click());
            let p = ui.painter();
            if let Some(n) = not {
                // Kötü gün koyu kırmızı, iyi gün boş kâğıt.
                p.rect_filled(q, 5.0, ton::karistir(ton::kart(), Color32::from_rgb(0xC8, 0x32, 0x3A), (10 - n) as f32 / 10.0 * 0.75));
                let z = ton::karistir(ton::kart(), Color32::from_rgb(0xC8, 0x32, 0x3A), (10 - n) as f32 / 10.0 * 0.75);
                p.text(q.center(), Align2::CENTER_CENTER, n, kalin(14.5), ton::okunur(ton::yazi(), z, 4.5));
            }
            p.rect_stroke(q, 5.0, if d == secili { Stroke::new(2.0_f32, ton::bakir()) } else { Stroke::new(1.0_f32, if c.hovered() { ton::sonuk() } else { ton::kenar() }) });
            let ad = takvim::uzun(d);
            c.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, d == secili, &ad));
            if c.on_hover_text(ad).clicked() {
                self.git(d);
            }
        }
    }
    fn git(&mut self, d: NaiveDate) {
        self.bak = (d < self.tarih).then_some(d);
    }
}

impl Uygulama for Program {
    fn her_kare(&mut self, k: &mut Kabuk) {
        self.d.tik(&k.ctx);
        if k.cevap(1) {
            if let Some(y) = &self.cikti {
                dosya::ac(y);
            }
        }
        if let Some(l) = bitti(&mut self.oku, &k.ctx) {
            self.eski = l;
        }
        let (haber, olmadi);
        {
            let mut d = self.iz.d.lock().unwrap();
            haber = d.haber.take();
            olmadi = std::mem::take(&mut d.olmadi);
            self.olcum = d.olcum;
            if d.surum != self.surum {
                self.surum = d.surum;
                self.hal = d.hal;
                if d.tarih != self.tarih {
                    let eski = std::mem::replace(&mut self.bugun, d.gun.clone());
                    self.eski.insert(self.tarih, eski);
                    self.tarih = d.tarih;
                } else {
                    self.bugun.clone_from(&d.gun);
                }
            }
        }
        if olmadi {
            k.soyle(iki("Hız ölçülemedi. Bağlantın var mı bakıp yeniden dene.", "Couldn't measure the speed. Check your connection and try again."));
        }
        if let Some(h) = haber.filter(|h| h.sure() >= 60 && self.d.haber) {
            let u = sure(h.sure());
            let m = if h.ev { ikif!("{u} boyunca modeme ulaşılamadı.", "The modem was unreachable for {u}.") } else { ikif!("{u} boyunca internet yoktu.", "There was no internet for {u}.") };
            if win::gorunur(k.sahip) {
                k.soyle(m);
            } else if let Some(t) = &k.tepsi {
                t.bildir(iki("İnternet geri geldi", "The internet is back"), &m);
            }
        }
        if let Some(Some(y)) = bitti(&mut self.yer, &k.ctx) {
            self.dok(k, y);
        }
        match bitti(&mut self.yaz, &k.ctx) {
            Some(Ok(y)) => {
                k.soyle_dugme(ikif!("{} hazır.", "{} is ready.", dosya::ad(&y)), iki("Aç", "Open"), 1);
                self.cikti = Some(y);
            }
            Some(Err(h)) if !h.is_empty() => k.soyle(h),
            _ => {}
        }
    }
    fn ciz(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let r = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, ton::zemin());
        // Defter sayfası: mavi satırlar, kırmızı kenar çizgisi.
        let cizgi = ton::karistir(ton::zemin(), ton::bakir(), 0.13);
        let mut y = r.top() + 96.0;
        while y < r.bottom() {
            p.hline(r.x_range(), y.round() + 0.5, Stroke::new(1.0_f32, cizgi));
            y += CIZGI;
        }
        let sol = r.left() + 70.0;
        p.vline(sol.round() + 0.5, r.y_range(), Stroke::new(1.5_f32, ton::karistir(ton::zemin(), kirmizi(), 0.45)));
        let (x0, x1) = (sol + 24.0, r.right() - 30.0);
        let bugun = self.bak.is_none();
        let d = self.bak.unwrap_or(self.tarih);
        let g = self.gun(d).cloned().unwrap_or_default();
        let (o, karne) = (g.ozet(), g.karne(self.d.paket));

        p.text(pos2(x0, r.top() + 24.0), Align2::LEFT_TOP, iki("İnternet karnesi", "Internet report card"), kalin(27.0), ton::yazi());
        let s = Rect::from_min_size(pos2(x0 - 8.0, r.top() + 62.0), vec2(x1 - x0 - 150.0, 32.0));
        ui.allocate_new_ui(UiBuilder::new().max_rect(s).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let bir = corseus_ortak::chrono::Duration::days(1);
            if tema::ikon_dugme(ui, ikon::SOL, iki("Önceki gün", "Previous day"), Tur::Sade, 30.0, false).clicked() && self.tarih - d < bir * 59 {
                self.git(d - bir);
            }
            ui.label(egui::RichText::new(takvim::uzun(d)).font(yazi(16.0)).color(ton::yazi()));
            ui.add_enabled_ui(!bugun, |ui| {
                if tema::ikon_dugme(ui, ikon::SAG, iki("Sonraki gün", "Next day"), Tur::Sade, 30.0, false).clicked() {
                    self.git(d + bir);
                }
            });
            if !bugun {
                if tema::dugme(ui, "", iki("Bugün", "Today"), Tur::Sade, 30.0, 0.0).clicked() {
                    self.bak = None;
                }
                return;
            }
            ui.add_space(10.0);
            let (m, c) = match (self.olcum, self.hal) {
                (Some((y, h)), _) => (if y { ikif!("Yükleme ölçülüyor: {} Mb/sn", "Testing upload: {} Mbps", dokum::bir(Some(h))) } else { ikif!("İndirme ölçülüyor: {} Mb/sn", "Testing download: {} Mbps", dokum::bir(Some(h))) }, ton::bakir()),
                (_, Hal::Basliyor) => (iki("Bağlantıya bakılıyor", "Checking the connection").into(), ton::sonuk()),
                (_, Hal::Var(ms)) => (ikif!("Şu an bağlı, {} ms", "Online now, {} ms", sayi(ms as f64, 0)), Color32::from_rgb(0x2E, 0x8B, 0x57)),
                (_, Hal::Yok(bas, ev)) => {
                    let u = sure(Local::now().num_seconds_from_midnight().saturating_sub(bas));
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                    (if ev { ikif!("Modeme ulaşılamıyor, {u}", "Modem unreachable for {u}") } else { ikif!("İnternet yok, {u}", "No internet for {u}") }, kirmizi())
                }
            };
            let q = ui.allocate_space(vec2(12.0, 12.0)).1;
            ui.painter().circle_filled(q.center(), 4.5, c);
            ui.label(egui::RichText::new(m).font(yazi(14.5)).color(ton::okunur(c, ton::zemin(), 4.5)));
        });
        self.damga(ui, pos2(x1 - 96.0, r.top() + 72.0), karne.as_ref());
        ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_min_size(pos2(x1 - 20.0, r.top() + 16.0), vec2(36.0, 36.0))), |ui| k.ayar_dugmesi(ui, 36.0));

        // Alt yarı sabit boydadır, artan yer grafiğe gider.
        let alt = r.bottom() - 212.0;
        let cr = Rect::from_min_size(pos2(x0, r.top() + 108.0), vec2(300.0, 30.0));
        ui.allocate_new_ui(UiBuilder::new().max_rect(cr).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (h, m) in [(false, iki("Gecikme", "Delay")), (true, iki("Hız", "Speed"))] {
                if kabuk::cip(ui, m, self.d.hiz_grafik == h, 28.0).clicked() {
                    self.d.yaz().hiz_grafik = h;
                }
            }
        });
        self.grafik(ui, Rect::from_min_max(pos2(x0, r.top() + 158.0), pos2(x1, alt - 82.0)), &g, bugun);
        self.sayilar(ui, Rect::from_min_max(pos2(x0, alt - 50.0), pos2(x1, alt - 12.0)), &o);

        let orta = x1 - 330.0;
        self.kopmalar(ui, Rect::from_min_max(pos2(x0, alt), pos2(orta - 24.0, r.bottom() - 14.0)), &g, karne.as_ref(), bugun);
        self.takvim_ciz(ui, Rect::from_min_max(pos2(orta, alt), pos2(x1, alt + 130.0)), d);
        let b = Rect::from_min_max(pos2(orta, r.bottom() - 58.0), pos2(x1, r.bottom() - 16.0));
        let mut ver = 0;
        ui.allocate_new_ui(UiBuilder::new().max_rect(b).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let c = tema::dugme(ui, "\u{E8A5}", if self.yaz.is_some() { iki("Yazılıyor", "Writing") } else { iki("PDF döküm", "PDF report") }, Tur::Yan, 42.0, 155.0);
            let id = c.id.with("dokum");
            if c.on_hover_text(iki("İnternet sağlayıcına göstermek için kopmaların listesi", "A list of outages to show your provider")).clicked() && self.yaz.is_none() {
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            let c = ui.interact(b.with_max_x(b.left() + 155.0), id.with("yer"), Sense::hover());
            egui::popup::popup_above_or_below_widget(ui, id, &c, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_width(180.0);
                for (n, m) in [(7, iki("Son 7 gün", "Past 7 days")), (30, iki("Son 30 gün", "Past 30 days"))] {
                    if tema::menu_satiri(ui, "\u{E787}", m, false).clicked() {
                        ver = n;
                    }
                }
            });
            ui.add_enabled_ui(self.olcum.is_none() && matches!(self.hal, Hal::Var(_)), |ui| {
                if tema::dugme(ui, "\u{EC4A}", if self.olcum.is_some() { iki("Ölçülüyor", "Testing") } else { iki("Hızı ölç", "Test speed") }, Tur::Ana, 42.0, 165.0).clicked() {
                    self.iz.iste.store(true, Relaxed);
                    self.bak = None;
                }
            });
        });
        if ver > 0 {
            self.gunler = ver;
            self.yer = Some(k.kaydet_yeri(iki("Dökümü kaydet", "Save the report"), &ikif!("İnternet karnesi {}.pdf", "Internet report {}.pdf", self.tarih.format("%Y-%m-%d")), "PDF", "pdf"));
        }
    }
    fn ayarlar(&mut self, ui: &mut Ui, _: &mut Kabuk) {
        kabuk::baslik(ui, iki("Ölçüm", "Measuring"));
        let mut v = self.d.clone();
        ui.horizontal(|ui| {
            let en = ui.available_width() - 172.0;
            let q = ui.allocate_space(vec2(en, 48.0)).1;
            let p = ui.painter();
            p.text(q.left_center() + vec2(0.0, -9.0), Align2::LEFT_CENTER, iki("Paketinin hızı", "Speed you pay for"), yazi(15.0), ton::yazi());
            p.text(q.left_center() + vec2(0.0, 11.0), Align2::LEFT_CENTER, iki("Mb/sn. Not buna göre verilir.", "Mbps. The grade uses it."), ince(12.5), ton::sonuk());
            let mut n = v.paket;
            let adim = if n >= 200 { 50 } else if n >= 50 { 10 } else { 5 };
            if tema::sayac(ui, &mut n, 0, 10000, adim, iki("Paketinin hızı", "Speed you pay for"), |n| if n == 0 { "—".into() } else { n.to_string() }) {
                v.paket = n;
            }
        });
        ui.add_space(6.0);
        ui.label(egui::RichText::new(iki("Hız kendiliğinden ölçülsün", "Measure speed automatically")).font(yazi(15.0)).color(ton::yazi()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (a, m) in [(1, iki("Saatte bir", "Hourly")), (3, iki("3 saatte bir", "Every 3 hours")), (0, iki("Hayır", "Never"))] {
                if kabuk::cip(ui, m, v.ara == a, 32.0).clicked() {
                    v.ara = a;
                }
            }
        });
        let m = match v.ara {
            0 => iki("Yalnız sen düğmeye basınca ölçer.", "It measures only when you press the button.").to_string(),
            a => ikif!("Her ölçüm en çok 50 MB harcar, günde {} MB'ı geçmez. Kotalı bağlantıda ölçmez.", "Each test uses up to 50 MB, at most {} MB a day. It never runs on a metered connection.", sayi((24 / a * 50) as f64, 0)),
        };
        ui.label(egui::RichText::new(m).font(ince(12.5)).color(ton::sonuk()));
        ui.add_space(6.0);
        kabuk::satir_anahtar(ui, &mut v.haber, iki("Kopunca haber ver", "Tell me about outages"), iki("İnternet geri gelince ne kadar yok olduğunu söyler", "Says how long it was gone once it is back"));
        if v.paket != self.d.paket || v.ara != self.d.ara || v.haber != self.d.haber {
            self.iz.ara.store(v.ara, Relaxed);
            *self.d.yaz() = v;
        }
    }
}