//! Blokları ekran genişliğine göre satırlara dizer.
use crate::doc::{Belge, Bicim, Blok, Tur};
use unicode_width::UnicodeWidthChar;

pub type Renk = (u8, u8, u8);
pub const ZEMIN: Renk = (16, 15, 33);
pub const YAZI: Renk = (226, 220, 255);
pub const LAVANTA: Renk = (197, 164, 255);
pub const MAVI: Renk = (131, 149, 253);
pub const AMBER: Renk = (255, 211, 138);
pub const NANE: Renk = (143, 227, 180);
pub const SOLUK: Renk = (134, 128, 176);
pub const CIZGI: Renk = (74, 69, 112);
pub const KUTU: Renk = (28, 26, 53);

#[derive(Clone, Debug, PartialEq)]
pub struct Parca {
    pub t: String,
    pub on: Renk,
    pub arka: Option<Renk>,
    pub kalin: bool,
    pub egik: bool,
    pub alti: bool,
    pub link: Option<usize>,
}

impl Parca {
    pub fn yeni(t: impl Into<String>, on: Renk) -> Self {
        Parca { t: t.into(), on, arka: None, kalin: false, egik: false, alti: false, link: None }
    }
}

pub type Satir = Vec<Parca>;

pub fn en(s: &str) -> usize {
    s.chars().map(|c| c.width().unwrap_or(0)).sum()
}

pub fn kisalt(s: &str, n: usize) -> String {
    if en(s) <= n {
        return s.into();
    }
    let (mut o, mut w) = (String::new(), 0);
    for c in s.chars() {
        w += c.width().unwrap_or(0);
        if w + 1 > n {
            break;
        }
        o.push(c);
    }
    if n > 0 {
        o.push('…');
    }
    o
}

fn numara(n: usize) -> String {
    n.to_string().bytes().map(|b| char::from_u32(0x2080 + (b - b'0') as u32).unwrap()).collect()
}

fn parca(b: &Bicim, tur: Tur) -> Parca {
    let mut p = Parca::yeni("", YAZI);
    p.kalin = b.kalin;
    p.egik = b.egik;
    match tur {
        Tur::Baslik(n) => {
            p.kalin = true;
            p.on = match n {
                1 => LAVANTA,
                2 => AMBER,
                _ => NANE,
            }
        }
        Tur::Kod => p.on = NANE,
        _ if b.kod => {
            p.on = NANE;
            p.arka = Some(KUTU)
        }
        _ if b.soluk => p.on = SOLUK,
        _ => {}
    }
    if b.link.is_some() {
        p.link = b.link;
        p.alti = true;
        if !matches!(tur, Tur::Baslik(_)) {
            p.on = MAVI
        }
    }
    p
}

/// (karakter, biçim sırası) dizisi; boşluklar tekilleştirilmiş, link numaraları eklenmiş.
fn akit(b: &Blok) -> (Vec<(char, usize)>, Vec<Parca>) {
    let (mut o, mut bicim): (Vec<(char, usize)>, Vec<Parca>) = (vec![], vec![]);
    let kod = b.tur == Tur::Kod;
    bicim.push(Parca::yeni("", YAZI)); // linkin kenarındaki boşluk linke ait değil
    for (i, (t, f)) in b.parca.iter().enumerate() {
        bicim.push(parca(f, b.tur));
        let k = bicim.len() - 1;
        for c in t.chars() {
            if kod || !c.is_whitespace() || c == '\u{a0}' {
                o.push((if c == '\u{a0}' { ' ' } else { c }, k));
            } else if c == '\n' {
                while o.last().is_some_and(|x| x.0 == ' ') {
                    o.pop();
                }
                o.push(('\n', k));
            } else if o.last().is_some_and(|x| !x.0.is_whitespace()) {
                let icinde = bicim[k].link.is_none() || bicim[o.last().unwrap().1].link == bicim[k].link;
                o.push((' ', if icinde { k } else { 0 }));
            }
        }
        if let Some(l) = f.link {
            if b.parca.get(i + 1).and_then(|n| n.1.link) != Some(l) {
                bicim.push(Parca { link: Some(l), ..Parca::yeni("", SOLUK) });
                let bosluk = o.last().is_some_and(|x| x.0 == ' ').then(|| o.pop().unwrap());
                o.extend(numara(l + 1).chars().map(|c| (c, bicim.len() - 1)));
                o.extend(bosluk.map(|_| (' ', 0)));
            }
        }
    }
    while o.last().is_some_and(|x| x.0.is_whitespace()) {
        o.pop();
    }
    if kod {
        let bas = o.iter().take_while(|x| x.0 == '\n').count();
        o.drain(..bas);
    }
    (o, bicim)
}

fn sar(o: &[(char, usize)], w: usize, kod: bool) -> Vec<Vec<(char, usize)>> {
    let w = w.max(4);
    let mut son = vec![];
    for dilim in o.split(|x| x.0 == '\n') {
        let (mut bas, mut g, mut bosluk) = (0, 0, None);
        let mut i = 0;
        while i < dilim.len() {
            let cw = dilim[i].0.width().unwrap_or(0);
            if dilim[i].0 == ' ' && !kod {
                bosluk = Some(i);
            }
            if g + cw > w {
                let (kes, devam) = match bosluk {
                    Some(b) if b > bas => (b, b + 1),
                    _ => (i, i),
                };
                son.push(dilim[bas..kes].to_vec());
                bas = devam;
                bosluk = None;
                g = 0;
                i = devam;
                continue;
            }
            g += cw;
            i += 1;
        }
        son.push(dilim[bas..].to_vec());
    }
    son
}

pub struct Dizilmis {
    pub satirlar: Vec<Satir>,
    /// Her bloğun ilk satırı.
    pub baslar: Vec<usize>,
}

pub fn diz(d: &Belge, w: usize, simdi: u64) -> Dizilmis {
    let mut s: Vec<Satir> = vec![];
    let mut baslar = vec![];
    let mut once: Option<Tur> = None;
    for b in &d.bloklar {
        let sik = matches!(
            (once, b.tur),
            (Some(Tur::Satir), Tur::Satir) | (Some(Tur::Madde), Tur::Madde) | (Some(Tur::Tablo), Tur::Tablo) | (Some(Tur::Baslik(3..)), Tur::Satir | Tur::Madde)
        );
        if once.is_some() && !sik {
            s.push(vec![]);
        }
        once = Some(b.tur);
        baslar.push(s.len());
        match b.tur {
            Tur::Ay => {
                s.extend(ay(simdi, w, &b.isaret));
                continue;
            }
            Tur::Cizgi => {
                s.push(vec![Parca::yeni("─".repeat(w), CIZGI)]);
                continue;
            }
            _ => {}
        }
        // Dar ekranda iç içe listeler metne yer bıraksın.
        let girinti = (b.girinti.saturating_sub(1) * 2).min(w / 3);
        let isaret = if b.isaret.is_empty() && b.girinti > 0 { "  ".into() } else if b.isaret.is_empty() { String::new() } else { format!("{} ", b.isaret) };
        let alinti = b.alinti.min(4);
        let kod = b.tur == Tur::Kod;
        let on = girinti + en(&isaret) + alinti * 2 + if kod { 2 } else { 0 };
        let (o, bicim) = akit(b);
        for (n, sat) in sar(&o, w.saturating_sub(on), kod).into_iter().enumerate() {
            let mut l: Satir = vec![];
            if alinti > 0 {
                l.push(Parca::yeni("▎ ".repeat(alinti), LAVANTA));
            }
            if girinti > 0 {
                l.push(Parca::yeni(" ".repeat(girinti), YAZI));
            }
            if !isaret.is_empty() {
                l.push(if n == 0 { Parca::yeni(isaret.clone(), MAVI) } else { Parca::yeni(" ".repeat(en(&isaret)), YAZI) });
            }
            if kod {
                l.push(Parca { arka: Some(KUTU), ..Parca::yeni(" ", NANE) });
            }
            let mut dolu = 0;
            let mut eski = usize::MAX;
            for (c, k) in sat {
                if k != eski {
                    l.push(bicim[k].clone());
                    eski = k;
                }
                l.last_mut().unwrap().t.push(c);
                dolu += c.width().unwrap_or(0);
            }
            if kod {
                l.push(Parca { arka: Some(KUTU), ..Parca::yeni(" ".repeat((w.saturating_sub(on) + 1).saturating_sub(dolu)), NANE) });
            }
            s.push(l);
        }
        if b.tur == Tur::Baslik(1) {
            s.push(vec![Parca::yeni("━".repeat(w.min(12)), CIZGI)]);
        }
    }
    baslar.push(s.len().saturating_sub(1));
    Dizilmis { satirlar: s, baslar }
}

/// Gerçek ay evresiyle hilal; yanında `yan` satırları.
fn ay(simdi: u64, w: usize, yan: &str) -> Vec<Satir> {
    const TUR: f64 = 29.530588853;
    let f = ((simdi as f64 - 947_182_440.0) / 86400.0 / TUR).rem_euclid(1.0);
    let c = (f * std::f64::consts::TAU).cos();
    let nokta = |x: i32, y: i32| -> Renk {
        let (u, v) = ((x as f64 - 7.5) / 7.2, (y as f64 - 7.5) / 7.2);
        if u * u + v * v > 1.0 {
            return if (x * 7 + y * 13) % 41 == 3 { YAZI } else { ZEMIN };
        }
        let k = (1.0 - v * v).sqrt();
        if if f < 0.5 { u > c * k } else { u < -c * k } {
            let t = if (x * 5 + y * 3) % 11 == 0 { 0.84 } else { 1.0 };
            let z = |n: i32| (n as f64 * t) as u8;
            return (z(222 - y * 2), z(204 - y * 3), z(255));
        }
        (38, 35, 68)
    };
    let ad = ["Yeni ay", "Hilal, büyüyor", "İlk dördün", "Şişkin, büyüyor", "Dolunay", "Şişkin, küçülüyor", "Son dördün", "Hilal, küçülüyor"]
        [(f * 8.0 + 0.5) as usize % 8];
    let evre = format!("{ad} %{:.0}", (1.0 - c) * 50.0);
    let mut yazilar = vec![Parca { kalin: true, ..Parca::yeni("H İ L A L", LAVANTA) }, Parca::yeni(evre, MAVI)];
    yazilar.extend(yan.lines().map(|l| Parca::yeni(l, SOLUK)));
    if w < 34 {
        return yazilar.into_iter().map(|p| vec![p]).collect();
    }
    (0..8)
        .map(|r| {
            let mut l: Satir = (0..16).map(|x| Parca { arka: Some(nokta(x, r * 2 + 1)), ..Parca::yeni("▀", nokta(x, r * 2)) }).collect();
            if let Some(p) = (r as usize).checked_sub(2).and_then(|i| yazilar.get(i)) {
                l.push(Parca::yeni("  ", YAZI));
                l.push(Parca { t: kisalt(&p.t, w - 18), ..p.clone() });
            }
            l
        })
        .collect()
}

pub fn yazi(l: &Satir) -> String {
    l.iter().map(|p| p.t.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;
    fn d(s: &str, w: usize) -> Vec<String> {
        let b = crate::doc::ic(s, "", &Url::parse("https://a.b/").unwrap());
        let o = diz(&b, w, 0);
        for l in &o.satirlar {
            assert!(en(&yazi(l)) <= w, "taştı: {:?}", yazi(l));
        }
        o.satirlar.iter().map(yazi).collect()
    }
    #[test]
    fn sarar() {
        assert_eq!(d("<p>bir iki   <b>üç</b> dört</p>", 8), ["bir iki", "üç dört"]);
        assert_eq!(d("<p>abcdefghijkl mn</p>", 5), ["abcde", "fghij", "kl mn"]);
        assert_eq!(d("<p>a<br>b</p>", 9), ["a", "b"]);
    }
    #[test]
    fn link_numarasi_kelimeye_yapisik() {
        assert_eq!(d("<p><a href=/x>on </a>git <a href=/y><b>i</b>ki</a>.</p>", 30), ["on₁ git iki₂."]);
    }
    #[test]
    fn hicbir_genislikte_tasmaz() {
        let s = "<h1>Çok uzun başlık</h1><blockquote><ul><li>a<ul><li>b<ul><li>c<ul><li>derin madde</li></ul></li></ul></li></ul></li></ul></blockquote><pre>uzuuuuuuuuuuuun kod\n  x</pre><p>日本語のテキスト</p><hr><table><tr><th>a</th><td>b c d</td></tr></table>";
        for w in 24..90 {
            d(s, w);
        }
    }
}
