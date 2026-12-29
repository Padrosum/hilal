//! Adres çözme ve sayfa indirme.
use crate::tor;
use std::{io::Read, time::Duration};
use ureq::ResponseExt;
use url::Url;

const SINIR: u64 = 8 * 1024 * 1024;

pub struct Yanit {
    pub url: Url,
    pub metin: String,
    pub html: bool,
}

/// Yazılanı adrese çevirir; adrese benzemiyorsa arama yapar.
pub fn adres(s: &str) -> Url {
    let s = s.trim();
    if s.starts_with("http://") || s.starts_with("https://") {
        if let Ok(u) = Url::parse(s) {
            return u;
        }
    }
    let ev = s.split(['/', '?', '#']).next().unwrap_or("");
    let yerel = ev.split(':').next() == Some("localhost") || ev.starts_with("127.0.0.1");
    let alan = ev.contains('.') && !ev.starts_with('.') && !ev.ends_with('.');
    if !s.contains(char::is_whitespace) && (yerel || alan) {
        // Onion bağlantısını zaten Tor şifreler; çoğu onion sitesinde sertifika yoktur.
        let onion = ev.split(':').next().is_some_and(|h| h.to_ascii_lowercase().ends_with(".onion"));
        let sema = if yerel || onion { "http" } else { "https" };
        if let Ok(u) = Url::parse(&format!("{sema}://{s}")) {
            return u;
        }
    }
    let mut u = Url::parse(if tor::acik() { tor::ARAMA } else { "https://html.duckduckgo.com/html/" }).unwrap();
    u.query_pairs_mut().append_pair("q", s).append_pair("kl", "tr-tr");
    u
}

pub fn indir(url: &Url) -> Result<Yanit, String> {
    let yerel = tor::yerel(url);
    let torla = tor::acik() && !yerel;
    if !torla && url.host_str().is_some_and(|h| h.ends_with(".onion")) {
        return Err("Onion siteleri yalnız Tor'la açılır. T ile Tor'u aç.".into());
    }
    let ayar = ureq::Agent::config_builder().http_status_as_error(false);
    let ayar = if torla {
        let vekil = ureq::Proxy::new(&tor::vekil(url)?).map_err(|e| format!("Tor kapısı kurulamadı: {e}"))?;
        // Tor Browser gibi görün: "Hilal" yazmak seni öbür Tor kullanıcılarından ayırırdı.
        ayar.proxy(Some(vekil))
            .timeout_global(Some(Duration::from_secs(60)))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0")
    } else {
        ayar.timeout_global(Some(Duration::from_secs(25)))
            .user_agent(concat!("Hilal/", env!("CARGO_PKG_VERSION"), " (metin tarayicisi)"))
            // Cihazdaki bir sayfa, Tor açıkken dışarıya doğrudan yönlendiremesin.
            .max_redirects(if tor::acik() { 0 } else { 10 })
    };
    let ajan: ureq::Agent = ayar.build().into();
    let mut hedef = url.clone();
    hedef.set_fragment(None);
    let r = ajan
        .get(hedef.as_str())
        .header("Accept", "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5")
        .header("Accept-Language", if torla { "en-US,en;q=0.5" } else { "tr,en;q=0.7" })
        .call()
        .map_err(|e| acikla(&e, torla))?;
    let durum = r.status();
    if torla && matches!(durum.as_u16(), 403 | 429 | 503) {
        return Err(format!("Site Tor'dan geleni kabul etmedi ({}). Y başka çıkışla dener, T Tor'suz açar.", durum.as_u16()));
    }
    let mut son = Url::parse(&r.get_uri().to_string()).unwrap_or(hedef);
    son.set_fragment(url.fragment());
    let tur = r
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_ascii_lowercase();
    let html = tur.contains("html");
    if !html && !["text/", "json", "xml"].iter().any(|t| tur.contains(t)) {
        return Err(format!("Bu bir sayfa değil ({tur}). d ile telefonun tarayıcısında aç."));
    }
    let mut ham = Vec::new();
    r.into_body()
        .into_reader()
        .take(SINIR)
        .read_to_end(&mut ham)
        .map_err(|e| format!("Sayfa yarıda kesildi: {e}"))?;
    let metin = coz(&ham, &tur);
    if metin.contains("bots use DuckDuckGo too") {
        return Err(if torla {
            "DuckDuckGo robot doğrulaması istedi; Hilal bunu gösteremez. Adresi biliyorsan g ile doğrudan yaz ya da T ile bu aramayı Tor'suz yap.".into()
        } else {
            "DuckDuckGo robot doğrulaması istedi. d ile telefonun tarayıcısında aç.".into()
        });
    }
    if !durum.is_success() && metin.trim().is_empty() {
        return Err(format!("Site {} yanıtı verdi.", durum.as_u16()));
    }
    Ok(Yanit { url: son, metin, html })
}

fn acikla(e: &ureq::Error, torla: bool) -> String {
    match e {
        ureq::Error::TooManyRedirects => "Site sürekli başka adrese yolluyor.".into(),
        ureq::Error::Timeout(_) if torla => "Site Tor üstünden 60 saniyede cevap vermedi. Y başka çıkışla dener.".into(),
        e if torla => format!("Tor bu siteye ulaşamadı. Adresi kontrol et ya da Y ile başka çıkış dene. ({e})"),
        ureq::Error::HostNotFound => "Site bulunamadı. Adresi ve interneti kontrol et.".into(),
        ureq::Error::Timeout(_) => "Site 25 saniyede cevap vermedi.".into(),
        e if e.to_string().contains("lookup") => "Site bulunamadı. Adresi ve interneti kontrol et.".into(),
        e => format!("Bağlanamadım: {e}"),
    }
}

fn coz(ham: &[u8], tur: &str) -> String {
    let bas = String::from_utf8_lossy(&ham[..ham.len().min(2048)]).to_ascii_lowercase();
    let ad = [tur, &bas].iter().find_map(|s| {
        let k = s.split_once("charset=")?.1.trim_start_matches(['"', '\'', ' ']);
        encoding_rs::Encoding::for_label(
            k.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).next()?.as_bytes(),
        )
    });
    // Kodlamasını söylemeyen eski Türkçe siteler çoğunlukla windows-1254.
    let kod = ad.unwrap_or(if std::str::from_utf8(ham).is_ok() {
        encoding_rs::UTF_8
    } else {
        encoding_rs::WINDOWS_1254
    });
    kod.decode(ham).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adres_mi_arama_mi() {
        assert_eq!(adres("padrosum.uk/x").as_str(), "https://padrosum.uk/x");
        assert_eq!(adres("localhost:8000").as_str(), "http://localhost:8000/");
        assert_eq!(adres(" http://a.b/ ").as_str(), "http://a.b/");
        assert_eq!(adres("ABC.onion/x").as_str(), "http://abc.onion/x");
        for s in ["aristoteles", "ruh nedir?", "bitti.", "site.com nedir", "javascript:alert(1)", "file:///etc/passwd"] {
            assert_eq!(adres(s).host_str(), Some("html.duckduckgo.com"), "{s}");
        }
    }
    #[test]
    fn torsuz_onion_acilmaz() {
        assert!(indir(&adres("abc.onion")).err().unwrap().contains("yalnız Tor'la"));
    }
    #[test]
    fn eski_turkce_kodlama() {
        assert_eq!(coz(b"\xfeeker", "text/html"), "şeker");
        assert_eq!(coz("şeker".as_bytes(), "text/html"), "şeker");
        assert_eq!(coz(b"<meta charset=\"iso-8859-9\">\xfd", "text/html"), "<meta charset=\"iso-8859-9\">ı");
    }
}
