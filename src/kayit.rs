//! Yer imleri, geçmiş ve notlar. Hepsi yalnız bu cihazda.
use std::{fs, io::Write, path::PathBuf, process::Command};

pub type Kayit = (String, String); // adres, başlık

pub fn ev() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into())
}

pub fn dosya(ad: &str) -> PathBuf {
    ev().join(".local/share/hilal").join(ad)
}

pub fn oku(ad: &str) -> Vec<Kayit> {
    let s = fs::read_to_string(dosya(ad)).unwrap_or_default();
    s.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.into(), b.into())).collect()
}

fn yaz(ad: &str, k: &[Kayit]) -> std::io::Result<()> {
    let p = dosya(ad);
    fs::create_dir_all(p.parent().unwrap())?;
    let s: String = k.iter().map(|(u, t)| format!("{u}\t{}\n", t.replace(['\t', '\n'], " "))).collect();
    let gecici = p.with_extension(format!("{}.yeni", std::process::id()));
    fs::write(&gecici, s)?;
    fs::rename(gecici, p)
}

pub fn gecmise(url: &str, baslik: &str) {
    let mut k = oku("gecmis.tsv");
    k.retain(|x| x.0 != url);
    k.insert(0, (url.into(), baslik.into()));
    k.truncate(500);
    let _ = yaz("gecmis.tsv", &k); // geçmiş yazılamazsa okumayı kesmeye değmez
}

pub fn gecmisi_sil() -> std::io::Result<()> {
    yaz("gecmis.tsv", &[])
}

/// Varsa çıkarır, yoksa ekler; eklendiyse true.
pub fn imle(url: &str, baslik: &str) -> std::io::Result<bool> {
    let mut k = oku("yerimleri.tsv");
    let n = k.len();
    k.retain(|x| x.0 != url);
    let ekle = k.len() == n;
    if ekle {
        k.insert(0, (url.into(), baslik.into()));
    }
    yaz("yerimleri.tsv", &k)?;
    Ok(ekle)
}

/// `yaz` komutuyla aynı günlük dosyaya ekler.
pub fn not(url: &str, baslik: &str) -> std::io::Result<()> {
    let z = Command::new("date").arg("+%Y-%m-%d %H:%M").output()?.stdout;
    let z = String::from_utf8_lossy(&z);
    let (gun, saat) = z.trim().split_once(' ').ok_or_else(|| std::io::Error::other("tarih okunamadı"))?;
    let d = ev().join("notlar");
    fs::create_dir_all(&d)?;
    let mut f = fs::OpenOptions::new().create(true).append(true).open(d.join(format!("{gun}.md")))?;
    writeln!(f, "- {saat} [{}]({url})", baslik.replace(['[', ']'], ""))
}
