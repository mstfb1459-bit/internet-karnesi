//! Ağa bakan kısım: yankı (ping), modem denetimi, hız ölçümü. Ek kütüphane yok, hepsi Windows'un kendi çağrıları.

use corseus_ortak::win::genis;
use std::{
    net::{Ipv4Addr, SocketAddr, TcpStream},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::*,
    Networking::WinHttp::*,
};

/// Sorulan iki adres: Cloudflare ve Google. İkisi birden susarsa bağlantı kopuktur.
const HEDEF: [Ipv4Addr; 2] = [Ipv4Addr::new(1, 1, 1, 1), Ipv4Addr::new(8, 8, 8, 8)];

fn ham(a: Ipv4Addr) -> u32 {
    u32::from_ne_bytes(a.octets())
}
/// Yankı süresi, milisaniye.
fn yanki(a: u32, sure: u32) -> Option<f32> {
    unsafe {
        let h = IcmpCreateFile();
        if h as isize == -1 {
            return None;
        }
        let veri = [0x61u8; 32];
        let mut cevap = [0u64; 32];
        let t = Instant::now();
        let n = IcmpSendEcho(h, a, veri.as_ptr() as _, 32, null(), cevap.as_mut_ptr() as _, 256, sure);
        let g = t.elapsed().as_secs_f32() * 1000.0;
        IcmpCloseHandle(h);
        let c = &*(cevap.as_ptr() as *const ICMP_ECHO_REPLY);
        // Windows tam milisaniye verir; kısa sürelerde kendi saatimiz daha incedir.
        (n > 0 && c.Status == 0).then(|| if c.RoundTripTime < 3 { g.min(3.0) } else { c.RoundTripTime as f32 })
    }
}
fn kapi(a: Ipv4Addr) -> Option<f32> {
    let t = Instant::now();
    TcpStream::connect_timeout(&SocketAddr::from((a, 443)), Duration::from_millis(1800)).ok()?;
    Some(t.elapsed().as_secs_f32() * 1000.0)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sonuc {
    /// Süre ve ilk sorunun cevapsız kalıp kalmadığı.
    Var(f32, bool),
    /// Modem yanıt veriyor ama internet yok.
    HatYok,
    /// Modeme ulaşılamıyor ya da bilgisayar ağa bağlı değil.
    EvYok,
}
pub fn bak(sira: usize) -> Sonuc {
    // Deneme için sahte kopma: gerçek bağlantı kesilmeden her hâl görülebilsin.
    if let Some(d) = std::env::var_os("KARNE_DENEME") {
        match std::fs::read_to_string(d).unwrap_or_default().trim() {
            "hat" => return Sonuc::HatYok,
            "ev" => return Sonuc::EvYok,
            "iyi" => return Sonuc::Var(17.0 + (sira % 3) as f32, false),
            _ => {}
        }
    }
    let (a, b) = (HEDEF[sira % 2], HEDEF[(sira + 1) % 2]);
    if let Some(m) = yanki(ham(a), 1000) {
        return Sonuc::Var(m, false);
    }
    // Bazı ağlar yankıyı engeller; o zaman kapı açılışına bakılır.
    let k = std::thread::spawn(move || kapi(a).or_else(|| kapi(b)));
    let y = yanki(ham(b), 1500);
    let k = k.join().ok().flatten();
    match (y, k) {
        (Some(m), _) => Sonuc::Var(m, true),
        (None, Some(m)) => Sonuc::Var(m, false),
        _ if modem_var() => Sonuc::HatYok,
        _ => Sonuc::EvYok,
    }
}
fn modem_var() -> bool {
    unsafe {
        let mut r: MIB_IPFORWARDROW = std::mem::zeroed();
        if GetBestRoute(ham(HEDEF[1]), 0, &mut r) != 0 {
            return false;
        }
        if r.dwForwardNextHop == 0 {
            return true;
        }
        if yanki(r.dwForwardNextHop, 700).is_some() {
            return true;
        }
        let (mut mac, mut n) = ([0u32; 2], 6u32);
        SendARP(r.dwForwardNextHop, 0, mac.as_mut_ptr() as _, &mut n) == 0
    }
}
/// Telefon paylaşımı gibi kotalı bağlantı.
pub fn kotali() -> bool {
    use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};
    let c = || NetworkInformation::GetInternetConnectionProfile()?.GetConnectionCost()?.NetworkCostType();
    c().is_ok_and(|t| t == NetworkCostType::Fixed || t == NetworkCostType::Variable)
}

struct Tut(*mut core::ffi::c_void);
impl Drop for Tut {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}
const PARCA: usize = 64 * 1024;
/// Tek bağlantı; geçen her bayt `say`a eklenir. `yolla` sıfırsa indirir.
fn akis(yol: &str, yolla: usize, say: &AtomicU64, dur: &dyn Fn() -> bool) -> Option<()> {
    unsafe {
        let o = Tut(WinHttpOpen(genis("InternetKarnesi/1.0").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        if o.0.is_null() {
            return None;
        }
        WinHttpSetTimeouts(o.0, 4000, 4000, 4000, 4000);
        let b = Tut(WinHttpConnect(o.0, genis("speed.cloudflare.com").as_ptr(), 443, 0));
        if b.0.is_null() {
            return None;
        }
        let i = Tut(WinHttpOpenRequest(b.0, genis(if yolla > 0 { "POST" } else { "GET" }).as_ptr(), genis(yol).as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH));
        if i.0.is_null() || WinHttpSendRequest(i.0, null(), 0, null(), 0, yolla as u32, 0) == 0 {
            return None;
        }
        // Sıkışmayan veri: yol üstünde küçülüp hızı şişirmesin.
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut t: Vec<u8> = (0..PARCA).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect();
        let mut g = 0;
        while g < yolla && !dur() {
            let mut n = 0;
            if WinHttpWriteData(i.0, t.as_ptr() as _, PARCA.min(yolla - g) as u32, &mut n) == 0 {
                return None;
            }
            g += n as usize;
            say.fetch_add(n as u64, Relaxed);
        }
        if yolla > 0 && g < yolla {
            return Some(());
        }
        if WinHttpReceiveResponse(i.0, null_mut()) == 0 {
            return None;
        }
        let (mut kod, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(i.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut kod as *mut _ as _, &mut n, null_mut());
        if kod != 200 {
            return None;
        }
        if yolla > 0 {
            return Some(());
        }
        while !dur() {
            let mut n = 0;
            if WinHttpReadData(i.0, t.as_mut_ptr() as _, PARCA as u32, &mut n) == 0 {
                return None;
            }
            if n == 0 {
                break;
            }
            say.fetch_add(n as u64, Relaxed);
        }
        Some(())
    }
}
/// Mb/sn. İlk üçte bir ısınma sayılır; bağlantı hızlanırken ortalamayı düşürmesin.
fn olc(yukle: bool, sinir: u64, sure: f32, dur: &AtomicBool, canli: &dyn Fn(f32)) -> Option<f32> {
    let say = Arc::new(AtomicU64::new(0));
    let bitti = Arc::new(AtomicBool::new(false));
    let kol = if yukle { 3 } else { 4 };
    let l: Vec<_> = (0..kol)
        .map(|_| {
            let (say, bitti) = (say.clone(), bitti.clone());
            std::thread::spawn(move || {
                let d = || bitti.load(Relaxed);
                let pay = sinir / kol;
                if yukle { akis("/__up", pay as usize, &say, &d) } else { akis(&format!("/__down?bytes={pay}"), 0, &say, &d) }
            })
        })
        .collect();
    let bekle = Instant::now();
    while say.load(Relaxed) == 0 && bekle.elapsed().as_secs() < 5 && !dur.load(Relaxed) && l.iter().any(|h| !h.is_finished()) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let t = Instant::now();
    let mut iz = vec![(0.0f32, say.load(Relaxed))];
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let (g, n) = (t.elapsed().as_secs_f32(), say.load(Relaxed));
        iz.push((g, n));
        let once = iz[iz.len().saturating_sub(12)];
        canli(hiz(once, (g, n)));
        // Kollardan biri erken biterse kalanı hattın tamamını göstermez.
        if g > sure || n >= sinir || dur.load(Relaxed) || l.iter().any(|h| h.is_finished()) {
            break;
        }
    }
    bitti.store(true, Relaxed);
    if dur.load(Relaxed) {
        return None;
    }
    let son = *iz.last()?;
    if son.1 < 50_000 {
        return None;
    }
    let bas = iz.iter().find(|(g, _)| *g >= son.0 / 3.0).copied().filter(|b| son.0 - b.0 > 0.12).unwrap_or(iz[0]);
    Some(hiz(bas, son))
}
fn hiz(a: (f32, u64), b: (f32, u64)) -> f32 {
    (b.1 - a.1) as f32 * 8.0 / 1e6 / (b.0 - a.0).max(0.001)
}
/// İndirme ve yükleme, Mb/sn. En çok 50 MB harcar.
pub fn hiz_olc(dur: &AtomicBool, canli: &dyn Fn(bool, f32)) -> Option<(f32, f32)> {
    let i = olc(false, 40_000_000, 5.0, dur, &|h| canli(false, h))?;
    let y = olc(true, 10_000_000, 4.0, dur, &|h| canli(true, h)).unwrap_or(0.0);
    Some((i, y))
}

#[cfg(test)]
mod test {
    use super::*;
    /// Gerçek ağ ister: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn canli() {
        println!("{:?} {:?} modem {} kotalı {}", bak(0), bak(1), modem_var(), kotali());
        let t = Instant::now();
        println!("{:?} {:?}", hiz_olc(&AtomicBool::new(false), &|_, _| {}), t.elapsed());
        assert_eq!(yanki(ham(Ipv4Addr::new(192, 0, 2, 1)), 300), None);
    }
}