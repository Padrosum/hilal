//! HTML'i okunacak bloklara çevirir.
use scraper::{node::Element, ElementRef, Html, Node, Selector};
use std::collections::HashMap;
use url::Url;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bicim {
    pub kalin: bool,
    pub egik: bool,
    pub kod: bool,
    pub soluk: bool,
    pub link: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tur {
    Baslik(u8),
    Paragraf,
    Satir,
    Madde,
    Tablo,
    Kod,
    Cizgi,
    Ay,
}

#[derive(Clone, Debug)]
pub struct Blok {
    pub tur: Tur,
    pub parca: Vec<(String, Bicim)>,
    pub girinti: usize,
    pub alinti: usize,
    pub isaret: String,
}

#[derive(Clone, Debug, Default)]
pub struct Belge {
    pub baslik: String,
    pub bloklar: Vec<Blok>,
    pub linkler: Vec<Url>,
    pub capalar: HashMap<String, usize>,
}

pub fn kacis(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Sayfadan gelen metin terminale komut yollayamasın, yazı yönünü çeviremesin.
pub fn temizle(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            c == '\n' || c == '\t'
                || !(c.is_control()
                    || matches!(c, '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
        })
        .collect()
}

fn sec(s: &str) -> Selector {
    Selector::parse(s).unwrap()
}

fn tek_satir(s: &str) -> String {
    temizle(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

const HIC: &[&str] = &[
    "script", "style", "noscript", "template", "svg", "iframe", "canvas", "audio", "video", "object", "head",
    "select", "textarea", "button", "input", "dialog",
];
const KALABALIK: &[&str] = &[
    "sidebar", "navbar", "navbox", "nav", "menu", "footer", "breadcrumb", "breadcrumbs", "cookie", "cookies",
    "cookie-banner", "ad", "ads", "advert", "advertisement", "social", "share", "sharing", "newsletter", "popup",
    "modal", "related", "comments", "noprint", "mw-editsection", "mw-jump-link", "toc", "skip-link", "sr-only",
    "visually-hidden", "screen-reader-text",
];

fn atla(e: &Element, okuma: bool) -> bool {
    let ad = e.name();
    let gizli = e.attr("hidden").is_some()
        || e.attr("style").is_some_and(|s| s.replace(' ', "").to_ascii_lowercase().contains("display:none"));
    if HIC.contains(&ad) || gizli {
        return true;
    }
    if !okuma || matches!(ad, "html" | "body" | "main" | "article") {
        return false;
    }
    matches!(ad, "nav" | "aside" | "footer")
        || e.attr("aria-hidden") == Some("true")
        || e.attr("role").is_some_and(|r| {
            matches!(r, "navigation" | "banner" | "contentinfo" | "search" | "complementary" | "dialog")
        })
        || e.classes().chain(e.id()).any(|c| KALABALIK.contains(&c.to_ascii_lowercase().as_str()))
}

fn uzunluk(e: ElementRef) -> usize {
    e.descendants()
        .filter_map(|n| {
            let t = n.value().as_text()?;
            let p = n.parent()?.value().as_element().map_or("", |p| p.name());
            (!HIC.contains(&p)).then(|| t.trim().chars().count())
        })
        .sum()
}

/// Yazısı ve resmi olmayan süs kutuları satırı bölmesin.
fn bos(e: ElementRef) -> bool {
    !e.descendants().any(|n| match n.value() {
        Node::Text(t) => !t.trim().is_empty(),
        Node::Element(e) => matches!(e.name(), "img" | "hr"),
        _ => false,
    })
}

struct Kurucu {
    d: Belge,
    taban: Url,
    parca: Vec<(String, Bicim)>,
    isaret: String,
    okuma: bool,
    /// Tabloda yeni hücreye geçildi; ayraç ancak yazı gelirse konur.
    hucre: bool,
    sira: HashMap<Url, usize>,
}

#[derive(Clone)]
struct Baglam {
    b: Bicim,
    tur: Tur,
    girinti: usize,
    alinti: usize,
    pre: bool,
    derinlik: usize,
}

impl Kurucu {
    fn yaz(&mut self, s: String, b: &Bicim) {
        if self.hucre && !s.trim().is_empty() {
            self.hucre = false;
            if self.parca.iter().any(|(t, _)| !t.trim().is_empty()) {
                self.parca.push((" · ".into(), Bicim { soluk: true, ..Default::default() }));
            }
        }
        match self.parca.last_mut() {
            Some((t, x)) if x == b => t.push_str(&s),
            _ => self.parca.push((s, b.clone())),
        }
    }

    fn bitir(&mut self, c: &Baglam) {
        self.hucre = false;
        let parca = std::mem::take(&mut self.parca);
        if parca.iter().all(|(t, _)| t.trim().is_empty()) {
            return;
        }
        self.d.bloklar.push(Blok {
            tur: c.tur,
            parca,
            girinti: c.girinti,
            alinti: c.alinti,
            isaret: std::mem::take(&mut self.isaret),
        });
    }

    fn link(&mut self, href: &str) -> Option<usize> {
        let mut u = self.taban.join(href.trim()).ok()?;
        // Arama motorunun izleme köprüsü yerine asıl adres.
        if u.host_str().is_some_and(|h| h.ends_with("duckduckgo.com")) && u.path() == "/l/" {
            let asil = u.query_pairs().find(|(k, _)| k == "uddg").map(|(_, v)| v.into_owned())?;
            u = Url::parse(&asil).ok()?;
        }
        if !matches!(u.scheme(), "http" | "https") {
            return None;
        }
        if let Some(i) = self.sira.get(&u) {
            return Some(*i);
        }
        let i = self.d.linkler.len();
        self.d.linkler.push(u.clone());
        self.sira.insert(u, i);
        Some(i)
    }

    fn cocuklar(&mut self, e: ElementRef, c: &Baglam) {
        for n in e.children() {
            match n.value() {
                Node::Text(t) => {
                    let t = temizle(t);
                    let t = if c.pre { t.replace('\t', "    ") } else { t.replace(['\n', '\t'], " ") };
                    self.yaz(t, &c.b);
                }
                Node::Element(_) => self.oge(ElementRef::wrap(n).unwrap(), c),
                _ => {}
            }
        }
    }

    fn oge(&mut self, r: ElementRef, ust: &Baglam) {
        let e = r.value();
        // Kötü niyetli derin iç içelik yığını taşırmasın.
        if ust.derinlik > 250 || atla(e, self.okuma) {
            return;
        }
        let mut c = ust.clone();
        c.derinlik += 1;
        let ad = e.name();
        let satirici = matches!(
            ad,
            "a" | "b" | "strong" | "i" | "em" | "cite" | "dfn" | "var" | "code" | "kbd" | "samp" | "tt" | "small" | "sub"
                | "sup" | "span" | "br" | "img" | "td" | "th" | "abbr" | "time" | "mark" | "u" | "s" | "del" | "ins" | "q"
                | "font" | "label" | "bdi" | "bdo" | "wbr" | "picture" | "data" | "big" | "ruby" | "rt" | "rp"
        );
        let satirici = satirici || (ad != "hr" && bos(r));
        if !satirici {
            self.bitir(ust);
        }
        for k in [e.attr("id"), e.attr("name").filter(|_| ad == "a")].into_iter().flatten() {
            self.d.capalar.entry(k.into()).or_insert(self.d.bloklar.len());
        }
        match ad {
            "br" => return self.yaz("\n".into(), &c.b),
            "hr" => {
                self.d.bloklar.push(Blok { tur: Tur::Cizgi, parca: vec![], girinti: c.girinti, alinti: c.alinti, isaret: String::new() });
                return;
            }
            "img" => {
                let alt = tek_satir(e.attr("alt").unwrap_or(""));
                if alt.chars().count() > 2 {
                    c.b.soluk = true;
                    self.yaz(format!("[resim: {alt}] "), &c.b);
                }
                return;
            }
            "a" => {
                if let Some(l) = e.attr("href").and_then(|h| self.link(h)) {
                    c.b.link = Some(l);
                }
            }
            "b" | "strong" | "dt" => c.b.kalin = true,
            "i" | "em" | "cite" | "dfn" | "var" => c.b.egik = true,
            "code" | "kbd" | "samp" | "tt" => c.b.kod = true,
            "small" | "sub" | "sup" | "figcaption" | "caption" => c.b.soluk = true,
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => c.tur = Tur::Baslik(ad.as_bytes()[1] - b'0'),
            "p" => {
                if matches!(c.tur, Tur::Satir) {
                    c.tur = Tur::Paragraf
                }
            }
            "blockquote" => {
                c.alinti += 1;
                c.tur = Tur::Paragraf
            }
            "pre" => {
                c.pre = true;
                c.tur = Tur::Kod
            }
            "ul" | "ol" | "dd" => c.girinti += 1,
            "li" => {
                let ata = r.parent().and_then(ElementRef::wrap);
                self.isaret = match ata {
                    Some(p) if p.value().name() == "ol" => {
                        let bas: usize = p.value().attr("start").and_then(|s| s.parse().ok()).unwrap_or(1);
                        let once = r.prev_siblings().filter(|n| n.value().as_element().is_some_and(|e| e.name() == "li")).count();
                        format!("{}.", bas.saturating_add(once))
                    }
                    _ => "•".into(),
                };
                c.tur = Tur::Madde;
            }
            "tr" => c.tur = Tur::Tablo,
            "td" | "th" => {
                self.hucre = true;
                c.b.kalin |= ad == "th";
            }
            _ => {}
        }
        self.cocuklar(r, &c);
        if !satirici {
            self.bitir(&c);
            if ad == "li" {
                self.isaret.clear();
            }
        }
    }
}

fn kur(html: &Html, kok: ElementRef, taban: &Url, baslik: &str, okuma: bool) -> Belge {
    let mut k = Kurucu {
        d: Belge { baslik: baslik.into(), ..Default::default() },
        taban: taban.clone(),
        parca: vec![],
        isaret: String::new(),
        okuma,
        hucre: false,
        sira: HashMap::new(),
    };
    let c = Baglam { b: Bicim::default(), tur: Tur::Satir, girinti: 0, alinti: 0, pre: false, derinlik: 0 };
    let h1 = sec("h1");
    if okuma && kok.select(&h1).next().is_none() {
        let t = html.select(&h1).map(|e| tek_satir(&e.text().collect::<String>())).find(|t| !t.is_empty());
        k.yaz(t.unwrap_or(baslik.into()), &c.b);
        k.bitir(&Baglam { tur: Tur::Baslik(1), ..c.clone() });
    }
    k.cocuklar(kok, &c);
    k.bitir(&c);
    k.d
}

fn harf(d: &Belge) -> usize {
    d.bloklar.iter().flat_map(|b| &b.parca).map(|(t, _)| t.trim().len()).sum()
}

/// `tam` değilse menü ve reklam kalabalığı ayıklanır.
pub fn html(metin: &str, url: &Url, tam: bool) -> Belge {
    let h = Html::parse_document(metin);
    if url.host_str() == Some("html.duckduckgo.com") {
        return arama(&h, url);
    }
    let baslik = h
        .select(&sec("title"))
        .map(|e| tek_satir(&e.text().collect::<String>()))
        .find(|t| !t.is_empty())
        .unwrap_or_else(|| url.host_str().unwrap_or("").into());
    let taban = h
        .select(&sec("base[href]"))
        .next()
        .and_then(|b| url.join(b.value().attr("href")?).ok())
        .unwrap_or_else(|| url.clone());
    let govde = h.select(&sec("body")).next().unwrap_or(h.root_element());
    let hepsi = || kur(&h, govde, &taban, &baslik, false);
    if tam {
        return hepsi();
    }
    let viki = h.select(&sec("#mw-content-text")).next();
    let ana = viki
        .into_iter()
        .chain(h.select(&sec("main, [role=main]")).filter(|_| viki.is_none()))
        .max_by_key(|e| uzunluk(*e))
        .filter(|e| uzunluk(*e) > 200)
        .unwrap_or(govde);
    let kok = h
        .select(&sec("article"))
        .max_by_key(|e| uzunluk(*e))
        .filter(|e| uzunluk(*e) * 2 > uzunluk(ana))
        .unwrap_or(ana);
    let d = kur(&h, kok, &taban, &baslik, true);
    if harf(&d) < 200 {
        let t = hepsi();
        if harf(&t) > harf(&d) * 3 / 2 {
            return t;
        }
    }
    d
}

fn arama(h: &Html, url: &Url) -> Belge {
    let soru = url.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.into_owned()).unwrap_or_default();
    let mut s = format!("<h1>{}</h1>", kacis(&soru));
    let (a, o) = (sec(".result__a"), sec(".result__snippet"));
    let mut n = 0;
    for r in h.select(&sec(".result")).filter(|r| !r.value().classes().any(|c| c == "result--ad")) {
        let Some(b) = r.select(&a).next() else { continue };
        let yazi = |e: ElementRef| kacis(&tek_satir(&e.text().collect::<String>()));
        let ozet = r.select(&o).next().map(yazi).unwrap_or_default();
        s += &format!("<h3><a href=\"{}\">{}</a></h3><div>{ozet}</div>", kacis(b.value().attr("href").unwrap_or("")), yazi(b));
        n += 1;
    }
    if n == 0 {
        s += "<p>Sonuç gelmedi. Arama motoru bazen metin tarayıcılarını geri çevirir; biraz sonra <b>r</b> ile yenile ya da <b>d</b> ile telefonun tarayıcısında aç.</p>";
    }
    let mut d = ic(&s, &format!("{soru} · arama"), url);
    // Hangi siteye gideceğin tıklamadan görünsün.
    let mut i = 0;
    while i < d.bloklar.len() {
        let l = d.bloklar[i].parca.iter().find_map(|(_, b)| b.link);
        if let (Tur::Baslik(3), Some(l)) = (d.bloklar[i].tur, l) {
            let ev = d.linkler[l].host_str().unwrap_or("").trim_start_matches("www.").to_string();
            d.bloklar.insert(
                i + 1,
                Blok { tur: Tur::Satir, parca: vec![(ev, Bicim { soluk: true, ..Default::default() })], girinti: 0, alinti: 0, isaret: String::new() },
            );
            i += 1;
        }
        i += 1;
    }
    d
}

/// Kendi sayfalarımız (ana sayfa, yardım, arama sonuçları).
pub fn ic(s: &str, baslik: &str, url: &Url) -> Belge {
    let h = Html::parse_document(s);
    let govde = h.select(&sec("body")).next().unwrap_or(h.root_element());
    kur(&h, govde, url, &temizle(baslik), false)
}

pub fn duz(metin: &str, url: &Url) -> Belge {
    let ad = url.path_segments().and_then(|mut p| p.next_back()).filter(|s| !s.is_empty());
    ic(&format!("<pre>\n{}</pre>", kacis(metin)), ad.or(url.host_str()).unwrap_or(""), url)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn u() -> Url {
        Url::parse("https://ornek.org/a/b").unwrap()
    }
    fn yazi(d: &Belge) -> String {
        d.bloklar.iter().map(|b| b.parca.iter().map(|(t, _)| t.as_str()).collect::<String>()).collect::<Vec<_>>().join("|")
    }
    #[test]
    fn kalabalik_ayiklanir_tam_gorunumde_kalir() {
        let s = format!("<title>T</title><body><nav>MENÜ</nav><article><h1>B</h1><p>{}</p><div class='share x'>PAYLAŞ</div></article><script>KOD</script><footer>ALT</footer>", "söz ".repeat(120));
        let d = yazi(&html(&s, &u(), false));
        assert!(d.contains("söz") && !["MENÜ", "PAYLAŞ", "KOD", "ALT"].iter().any(|x| d.contains(x)), "{d}");
        let t = yazi(&html(&s, &u(), true));
        assert!(t.contains("MENÜ") && t.contains("ALT") && !t.contains("KOD"));
    }
    #[test]
    fn linkler() {
        let d = html("<a href='../c'>x</a><a href='/c'>y</a><a href='javascript:x()'>z</a><a href='file:///etc/passwd'>w</a><a href='//duckduckgo.com/l/?uddg=https%3A%2F%2Fa.b%2Fc'>q</a>", &u(), true);
        assert_eq!(d.linkler.iter().map(|u| u.as_str()).collect::<Vec<_>>(), ["https://ornek.org/c", "https://a.b/c"]);
    }
    #[test]
    fn terminal_komutu_gecemez() {
        let d = html("<title>a\x1b]0;x\x07</title><p>a&#27;[2Jb\u{202e}c</p>", &u(), true);
        assert_eq!(yazi(&d), "a[2Jbc");
        assert!(!d.baslik.contains('\x1b'));
    }
    #[test]
    fn liste_ve_kod() {
        let d = html("<ol start=3><li>a</li><li>b<ul><li>c</li></ul></li></ol><pre>x\n  y</pre>", &u(), true);
        let i: Vec<_> = d.bloklar.iter().map(|b| (b.isaret.as_str(), b.girinti)).collect();
        assert_eq!(i, [("3.", 1), ("4.", 1), ("•", 2), ("", 0)]);
        assert!(yazi(&d).ends_with("x\n  y"));
    }
    #[test]
    fn asiri_derin_sayfa_cokertmez() {
        html(&"<div>".repeat(50_000), &u(), false);
    }
}
