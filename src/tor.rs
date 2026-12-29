//! Tor: gez kendi tor sürecini başlatır, sayfalar onun SOCKS kapısından geçer.
//! Tor açıkken hazır değilse hata döner; hiçbir yerde doğrudan bağlantıya düşülmez.
use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed},
        mpsc::{self, RecvTimeoutError},
        Mutex,
    },
    time::{Duration, Instant},
};
use url::Url;

/// DuckDuckGo'nun onion adresi: arama Tor ağından hiç çıkmaz.
pub const ARAMA: &str = "https://duckduckgogg42xjoc72x3sjasowoarfbgcmvfimaftt6twagswzczad.onion/html/";
const SURE: Duration = Duration::from_secs(75);

static ACIK: AtomicBool = AtomicBool::new(false);
static YUZDE: AtomicU8 = AtomicU8::new(0);
static KIMLIK: AtomicU32 = AtomicU32::new(0);
/// tor süreci, kapısı ve veri klasörünün kilidi.
static SUREC: Mutex<Option<(Child, u16, fs::File)>> = Mutex::new(None);

pub fn acik() -> bool {
    ACIK.load(Relaxed)
}
pub fn ayarla(a: bool) {
    ACIK.store(a, Relaxed)
}
/// Bağlanma yüzdesi; 100 hazır demektir.
pub fn yuzde() -> u8 {
    YUZDE.load(Relaxed)
}
/// Sonraki sayfalar yeni devreden, yani büyük olasılıkla başka bir çıkıştan gider.
pub fn yeni_kimlik() {
    KIMLIK.fetch_add(1, Relaxed);
}

/// Cihazın kendisi. Tor bu adreslere gitmez.
pub fn yerel(u: &Url) -> bool {
    match u.host() {
        Some(url::Host::Domain(d)) => d == "localhost",
        Some(url::Host::Ipv4(i)) => i.is_loopback(),
        Some(url::Host::Ipv6(i)) => i.is_loopback(),
        None => false,
    }
}

/// socks5h: site adını Tor çözer, cihaz DNS sorgusu yapmaz. Kullanıcı adı site
/// olduğundan Tor her siteye ayrı devre kurar (IsolateSOCKSAuth).
pub fn vekil(u: &Url) -> Result<String, String> {
    let port = kapi()?;
    let site: String = u.host_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).collect();
    let site = &site[..site.len().min(200)];
    Ok(format!("socks5h://{site}:{}@127.0.0.1:{port}", KIMLIK.load(Relaxed)))
}

/// Tor hazır olana dek bekler, SOCKS kapısını verir.
pub fn kapi() -> Result<u16, String> {
    let mut s = SUREC.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((c, port, _)) = s.as_mut() {
        if matches!(c.try_wait(), Ok(None)) {
            return Ok(*port);
        }
    }
    *s = None;
    let taban = crate::kayit::dosya("tor");
    fs::create_dir_all(&taban).map_err(|e| format!("Tor klasörü açılamadı: {e}"))?;
    let bitis = Instant::now() + SURE;
    let mut hata = "Çok sayıda gez açık; birini kapat.".to_string();
    // Veri klasörünü tek tor kullanabilir; aynı anda açık başka bir gez varsa sıradaki alınır.
    for i in 0..4 {
        let Ok(kilit) = fs::File::create(taban.join(format!("{i}.kilit"))) else { continue };
        if kilit.try_lock().is_err() {
            continue;
        }
        match baslat(taban.join(i.to_string()), bitis) {
            Ok((c, port)) => {
                *s = Some((c, port, kilit));
                return Ok(port);
            }
            // Ansızın ölen bir gez'in tor'u birkaç saniye daha yaşar.
            Err((e, kilitli)) => {
                hata = e;
                if !kilitli {
                    break;
                }
            }
        }
    }
    YUZDE.store(0, Relaxed);
    Err(hata)
}

fn baslat(veri: PathBuf, bitis: Instant) -> Result<(Child, u16), (String, bool)> {
    YUZDE.store(0, Relaxed);
    let torrc = crate::kayit::ev().join(".config/hilal/torrc"); // köprü ayarı buraya yazılır
    let mut c = Command::new("tor");
    c.args(["--ignore-missing-torrc", "--defaults-torrc", "/dev/null", "-f"]).arg(torrc);
    c.args(["--SocksPort", "127.0.0.1:auto", "--ClientOnly", "1", "--Log", "notice stdout", "--DataDirectory"]).arg(veri);
    // gez ansızın ölürse tor da kapansın.
    c.args(["__OwningControllerProcess", &std::process::id().to_string()]);
    let mut c = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| {
        let m = if e.kind() == std::io::ErrorKind::NotFound {
            "Tor kurulu değil. Termux'ta: pkg install tor libandroid-execinfo".to_string()
        } else {
            format!("Tor başlatılamadı: {e}")
        };
        (m, false)
    })?;
    let (tx, rx) = mpsc::channel();
    for boru in [Box::new(c.stdout.take().unwrap()) as Box<dyn std::io::Read + Send>, Box::new(c.stderr.take().unwrap())] {
        let tx = tx.clone();
        // Hazır olduktan sonra da okunur: dolan boru tor'u durdururdu.
        std::thread::spawn(move || {
            for l in BufReader::new(boru).lines().map_while(Result::ok) {
                let _ = tx.send(l);
            }
        });
    }
    drop(tx);
    let (mut port, mut son) = (0, String::new());
    loop {
        match rx.recv_timeout(bitis.saturating_duration_since(Instant::now())) {
            Ok(l) => {
                if let Some(p) = port_bul(&l) {
                    port = p;
                }
                if let Some(y) = yuzde_bul(&l) {
                    YUZDE.store(y, Relaxed);
                    if y == 100 && port != 0 {
                        return Ok((c, port));
                    }
                }
                if l.contains("already running") || l.contains("another Tor process") {
                    let _ = c.kill();
                    let _ = c.wait();
                    return Err(("Çok sayıda gez açık; birini kapat.".into(), true));
                }
                if ["[warn]", "[err]", "CANNOT LINK"].iter().any(|x| l.contains(x)) {
                    son = l.split_once("] ").map_or(l.as_str(), |x| x.1).to_string();
                }
            }
            Err(e) => {
                let _ = c.kill();
                let _ = c.wait();
                let ne = if e == RecvTimeoutError::Timeout {
                    format!("Tor %{} seviyesinde takıldı. İnternet yok ya da bu ağ Tor'u engelliyor olabilir.", yuzde())
                } else {
                    "Tor açılamadı.".into()
                };
                return Err((if son.is_empty() { ne } else { format!("{ne} ({son})") }, false));
            }
        }
    }
}

fn port_bul(l: &str) -> Option<u16> {
    l.contains("Opened Socks listener").then(|| l.rsplit(':').next()?.trim().parse().ok()).flatten()
}

fn yuzde_bul(l: &str) -> Option<u8> {
    l.split_once("Bootstrapped ")?.1.split('%').next()?.parse().ok()
}

pub fn kapat() {
    // Kilit doluysa tor hala bağlanıyordur; onu sahibinin ölümünü izleyen tor'un kendisi kapatır.
    if let Ok(mut s) = SUREC.try_lock() {
        if let Some((mut c, ..)) = s.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Kalıcı seçim; dosya yoksa Tor açıktır.
pub fn secim() -> bool {
    fs::read_to_string(crate::kayit::dosya("tor-secim")).map_or(true, |s| s.trim() != "kapali")
}
pub fn sec(a: bool) -> std::io::Result<()> {
    let p = crate::kayit::dosya("tor-secim");
    fs::create_dir_all(p.parent().unwrap())?;
    fs::write(p, if a { "acik\n" } else { "kapali\n" })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gunluk_okunur() {
        assert_eq!(port_bul("Dec 29 [notice] Opened Socks listener connection (ready) on 127.0.0.1:37791"), Some(37791));
        assert_eq!(port_bul("Dec 29 [notice] Opening Socks listener on 127.0.0.1:0"), None);
        assert_eq!(yuzde_bul("x [notice] Bootstrapped 100% (done): Done"), Some(100));
        assert_eq!(yuzde_bul("x [notice] Bootstrapped 5% (conn): Connecting"), Some(5));
    }
    #[test]
    fn yalniz_cihaz_yereldir() {
        for (u, y) in [("http://localhost:80/", true), ("http://127.0.0.1/", true), ("http://[::1]/", true), ("http://localhost.a.com/", false), ("http://127.0.0.1.a.com/", false), ("http://192.168.1.1/", false)] {
            assert_eq!(yerel(&Url::parse(u).unwrap()), y, "{u}");
        }
    }
}
