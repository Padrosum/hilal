//! Tam ekran arayüz.
use crate::{dizgi::*, doc, doc::Belge, kayit, net, simdi, tor};
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind},
    execute, terminal,
};
use std::{
    io::{self, Write},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};
use url::Url;

struct Sayfa {
    url: Url,
    /// Kendi sayfalarımızda boş.
    ham: Option<String>,
    html: bool,
    tam: bool,
    belge: Belge,
    diz: Dizilmis,
    en: usize,
    ust: usize,
}

enum Gidis {
    Yeni,
    Yerine,
}

type Sonuc = Result<(net::Yanit, Belge), String>;

struct Is {
    kanal: Receiver<Sonuc>,
    url: Url,
    bas: Instant,
    gidis: Gidis,
}

#[derive(Clone, Copy, PartialEq)]
enum Giris {
    Adres,
    Link,
    Bul,
}

struct App {
    en: usize,
    boy: usize,
    s: Sayfa,
    geri: Vec<Sayfa>,
    ileri: Vec<Sayfa>,
    is: Option<Is>,
    giris: Option<(Giris, String)>,
    bul: String,
    bulunan: Option<usize>,
    secili: Option<usize>,
    mesaj: String,
    bitti: bool,
}

const DUGMELER: [(&str, char); 7] =
    [(" ‹ ", 'b'), (" › ", 'f'), (" git ", 'g'), (" not ", 't'), (" imle ", 'i'), (" dış ", 'd'), (" ? ", '?')];

struct Ekran;
impl Ekran {
    fn ac() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let e = Ekran;
        execute!(io::stdout(), terminal::EnterAlternateScreen, event::EnableMouseCapture, event::EnableBracketedPaste, cursor::Hide)?;
        Ok(e)
    }
    fn kapat() {
        let _ = execute!(io::stdout(), event::DisableBracketedPaste, event::DisableMouseCapture, cursor::Show, terminal::LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
impl Drop for Ekran {
    fn drop(&mut self) {
        Self::kapat()
    }
}

pub fn calistir(hedef: Option<Url>) -> io::Result<()> {
    let eski = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if std::thread::current().name() == Some("main") {
            Ekran::kapat();
            eski(p);
        }
    }));
    let _ekran = Ekran::ac()?;
    let (en, boy) = terminal::size()?;
    let (en, boy) = (en as usize, boy as usize);
    let mut a = App {
        en,
        boy,
        s: sayfa(ana_url(), None, true, ana()),
        geri: vec![],
        ileri: vec![],
        is: None,
        giris: None,
        bul: String::new(),
        bulunan: None,
        secili: None,
        mesaj: String::new(),
        bitti: false,
    };
    if tor::acik() {
        // Sen adresi yazarken bağlansın; hata olursa sayfa açılırken söylenir.
        std::thread::spawn(tor::kapi);
    }
    if let Some(u) = hedef {
        a.git(u, Gidis::Yeni);
    }
    a.yerlestir();
    while !a.bitti {
        a.ciz()?;
        let bekle = if a.is.is_some() { 120 } else { 60_000 };
        if event::poll(Duration::from_millis(bekle))? {
            // Kaydırmada biriken olayları tek çizimde bitir.
            loop {
                a.olay(event::read()?)?;
                if a.bitti || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        a.isi_yokla();
    }
    Ok(())
}

fn ana_url() -> Url {
    Url::parse("hilal:ana").unwrap()
}

fn sayfa(url: Url, ham: Option<String>, html: bool, belge: Belge) -> Sayfa {
    Sayfa { url, ham, html, tam: false, belge, diz: Dizilmis { satirlar: vec![], baslar: vec![] }, en: 0, ust: 0 }
}

fn liste(k: &[kayit::Kayit], n: usize) -> String {
    k.iter()
        .take(n)
        .map(|(u, t)| {
            let ev = Url::parse(u).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
            format!("<li><a href=\"{}\">{}</a> <small>{}</small></li>", doc::kacis(u), doc::kacis(t), doc::kacis(ev.trim_start_matches("www.")))
        })
        .collect()
}

fn ana() -> Belge {
    let (im, ge) = (kayit::oku("yerimleri.tsv"), kayit::oku("gecmis.tsv"));
    let mut s = String::new();
    if !im.is_empty() {
        s += &format!("<h2>Yer imleri</h2><ul>{}</ul>", liste(&im, 12));
    }
    if !ge.is_empty() {
        s += &format!("<h2>Son okunanlar</h2><ul>{}</ul>", liste(&ge, 8));
    }
    if s.is_empty() {
        s = "<p>Başlamak için <b>g</b> tuşuna bas; adres ya da aranacak bir şey yaz.</p><ul><li><a href=\"https://tr.wikipedia.org/wiki/Aristoteles\">Aristoteles</a></li><li><a href=\"https://padrosum.uk\">padrosum.uk</a></li></ul>".into();
    }
    let mut d = doc::ic(&s, "Hilal", &ana_url());
    let yan = "\ng  git ya da ara\n?  bütün tuşlar".into();
    d.bloklar.insert(0, doc::Blok { tur: doc::Tur::Ay, parca: vec![], girinti: 0, alinti: 0, isaret: yan });
    d
}

fn yardim() -> Belge {
    let bolum = |ad: &str, t: &[(&str, &str)]| {
        let s: String = t.iter().map(|(k, a)| format!("<div><code>{}</code>\u{a0}{a}</div>", format!(" {k:<9}").replace(' ', "\u{a0}"))).collect();
        format!("<h2>{ad}</h2>{s}")
    };
    let s = "<h1>Tuşlar</h1>".to_string()
        + &bolum("Gitmek", &[("g", "adres yaz ya da ara"), ("1 2 3…", "numaralı linki aç"), ("Tab", "sıradaki linki seç, Enter açar"), ("b f", "geri, ileri (← → da olur)"), ("a", "ana sayfa"), ("z", "geçmiş"), ("r", "yenile"), ("Esc", "yüklemeyi bırak")])
        + &bolum("Tor", &[("T", "bu oturumda Tor'u aç ya da kapat"), ("Y", "yeni kimlik: başka çıkıştan yenile")])
        + &bolum("Okumak", &[("j k ↑ ↓", "satır satır"), ("Boşluk", "sonraki ekran (PgUp/PgDn da olur)"), ("Home End", "baş, son"), ("/", "sayfada bul, n sonraki, N önceki"), ("o", "okuma düzeni / sayfanın tamamı")])
        + &bolum("Saklamak", &[("t", "linki bugünün notuna yaz"), ("i", "yer imi ekle ya da çıkar"), ("d", "telefonun tarayıcısında aç (Tor'suz)"), ("X", "geçmişi sil"), ("q", "çık")])
        + "<h2>Tor ne yapar?</h2><p>Site senin IP adresini, internet sağlayıcın da hangi siteye girdiğini görmez. Tor kullandığını sağlayıcın görebilir. Bir siteye giriş yaparsan o site seni yine tanır. Üstte <b>tor</b> yazıyorsa açıktır; bağlanamazsa sayfa açılmaz, gizlice Tor'suz gidilmez. Sarı site adı şifresiz bağlantıdır: orada Tor çıkışı yazılanları okuyabilir.</p>"
        + "<h2>Parmakla</h2><p>Linke dokununca açılır, kaydırınca kayar. Alttaki düğmeler de dokunmatik. Adres yazarken klavye açılmazsa ekrana bir kez dokun.</p><p>Hilal JavaScript çalıştırmaz. Açılmayan sitede <b>d</b> kullan.</p>";
    doc::ic(&s, "Tuşlar", &Url::parse("hilal:yardim").unwrap())
}

/// Aramada büyük/küçük harf ve i/ı farkını yok sayar.
fn katla(s: &str) -> String {
    s.chars().flat_map(|c| if matches!(c, 'I' | 'İ' | 'ı') { 'i' } else { c }.to_lowercase()).collect()
}

fn capasiz(u: &Url) -> Url {
    let mut u = u.clone();
    u.set_fragment(None);
    u
}

impl App {
    fn icerik_boy(&self) -> usize {
        self.boy.saturating_sub(3).max(1)
    }
    fn kenar(&self) -> usize {
        (self.en.saturating_sub(self.s.en) / 2).max(1)
    }
    fn dipte(&self) -> usize {
        self.s.diz.satirlar.len().saturating_sub(self.icerik_boy())
    }
    fn kaydir(&mut self, n: isize) {
        self.s.ust = self.s.ust.saturating_add_signed(n).min(self.dipte());
    }

    /// Genişlik değiştiyse yeniden dizer; okunan yeri korur.
    fn yerlestir(&mut self) {
        let w = self.en.saturating_sub(2).clamp(8, 78);
        if self.s.en != w {
            let blok = self.s.diz.baslar.partition_point(|b| *b <= self.s.ust).saturating_sub(1);
            let basta = self.s.ust == 0;
            self.s.diz = diz(&self.s.belge, w, simdi());
            self.s.en = w;
            self.s.ust = if basta { 0 } else { self.s.diz.baslar.get(blok).copied().unwrap_or(0) };
            self.bulunan = None;
        }
        self.kaydir(0);
    }

    fn capaya(&mut self) {
        let Some(f) = self.s.url.fragment().filter(|f| !f.is_empty()) else { return };
        let coz = url::form_urlencoded::parse(f.replace('+', "%2B").as_bytes()).next().map(|x| x.0.into_owned()).unwrap_or_default();
        if let Some(b) = self.s.belge.capalar.get(f).or_else(|| self.s.belge.capalar.get(&coz)) {
            self.s.ust = self.s.diz.baslar.get(*b).copied().unwrap_or(0);
            self.kaydir(0);
        }
    }

    fn degis(&mut self, yeni: Sayfa, g: Gidis) {
        let eski = std::mem::replace(&mut self.s, yeni);
        if let Gidis::Yeni = g {
            self.geri.push(eski);
            if self.geri.len() > 20 {
                self.geri.remove(0);
            }
            self.ileri.clear();
        }
        self.secili = None;
        self.bulunan = None;
        self.yerlestir();
    }

    fn git(&mut self, u: Url, g: Gidis) {
        if matches!(g, Gidis::Yeni) && u.fragment().is_some() && capasiz(&u) == capasiz(&self.s.url) {
            self.s.url = u;
            return self.capaya();
        }
        let (tx, kanal) = mpsc::channel();
        let hedef = u.clone();
        std::thread::spawn(move || {
            let r = net::indir(&hedef).map(|y| {
                let d = if y.html { doc::html(&y.metin, &y.url, false) } else { doc::duz(&y.metin, &y.url) };
                (y, d)
            });
            let _ = tx.send(r); // kullanıcı vazgeçtiyse alan kalmaz
        });
        self.is = Some(Is { kanal, url: u, bas: Instant::now(), gidis: g });
    }

    fn isi_yokla(&mut self) {
        let Some(is) = &self.is else { return };
        let r = match is.kanal.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Bu sayfayı çözemedim. d ile dışarıda aç.".into()),
            Ok(r) => r,
        };
        let is = self.is.take().unwrap();
        match r {
            Ok((y, d)) => {
                kayit::gecmise(y.url.as_str(), &d.baslik);
                self.degis(sayfa(y.url, Some(y.metin), y.html, d), is.gidis);
                self.capaya();
            }
            Err(e) => {
                let s = format!("<h1>Açılmadı</h1><p>{}</p><p><small>{}</small></p>", doc::kacis(&e), doc::kacis(is.url.as_str()));
                let d = doc::ic(&s, "Açılmadı", &is.url);
                self.degis(sayfa(is.url, None, true, d), is.gidis);
            }
        }
    }

    fn web(&self) -> bool {
        matches!(self.s.url.scheme(), "http" | "https")
    }

    fn giris_ac(&mut self, g: Giris, s: String) -> io::Result<()> {
        self.giris = Some((g, s));
        // Termux, fare izleme açıkken dokununca klavyeyi göstermiyor.
        execute!(io::stdout(), event::DisableMouseCapture)
    }

    fn giris_kapat(&mut self) -> io::Result<()> {
        self.giris = None;
        execute!(io::stdout(), event::EnableMouseCapture)
    }

    fn link_ac(&mut self, i: usize) {
        match self.s.belge.linkler.get(i).cloned() {
            Some(u) => self.git(u, Gidis::Yeni),
            None => self.mesaj = format!("{} numaralı link yok", i + 1),
        }
    }

    fn bul(&mut self, ileri: bool) {
        let ara = katla(&self.bul);
        let n = self.s.diz.satirlar.len();
        if ara.is_empty() || n == 0 {
            return;
        }
        let bas = self.bulunan.unwrap_or(if ileri { (self.s.ust + n - 1) % n } else { self.s.ust });
        let sira = (1..=n).map(|k| if ileri { (bas + k) % n } else { (bas + n - k) % n });
        let y = sira.into_iter().find(|i| katla(&yazi(&self.s.diz.satirlar[*i])).contains(&ara));
        self.bulunan = y;
        match y {
            Some(i) => self.s.ust = i.saturating_sub(self.icerik_boy() / 3).min(self.dipte()),
            None => self.mesaj = format!("\"{}\" bulunamadı", self.bul),
        }
    }

    fn sec(&mut self, ileri: bool) {
        let son = (self.s.ust + self.icerik_boy()).min(self.s.diz.satirlar.len());
        let mut l: Vec<usize> = vec![];
        for p in self.s.diz.satirlar[self.s.ust.min(son)..son].iter().flatten() {
            if let Some(i) = p.link.filter(|i| !l.contains(i)) {
                l.push(i)
            }
        }
        if l.is_empty() {
            self.mesaj = "Ekranda link yok".into();
            return;
        }
        let y = self.secili.and_then(|s| l.iter().position(|x| *x == s));
        self.secili = Some(match (y, ileri) {
            (Some(i), true) => l[(i + 1) % l.len()],
            (Some(i), false) => l[(i + l.len() - 1) % l.len()],
            (None, true) => l[0],
            (None, false) => l[l.len() - 1],
        });
    }

    fn olay(&mut self, e: Event) -> io::Result<()> {
        match e {
            Event::Resize(w, h) => {
                (self.en, self.boy) = (w as usize, h as usize);
                self.yerlestir();
            }
            Event::Paste(t) => {
                if let Some((_, s)) = &mut self.giris {
                    s.push_str(&doc::temizle(&t).replace(['\n', '\t'], " "));
                }
            }
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                    self.bitti = true;
                } else if self.giris.is_some() {
                    self.giris_tusu(k)?;
                } else {
                    self.tus(k.code)?;
                }
            }
            Event::Mouse(m) if self.giris.is_none() => match m.kind {
                MouseEventKind::ScrollDown => self.kaydir(3),
                MouseEventKind::ScrollUp => self.kaydir(-3),
                MouseEventKind::Down(MouseButton::Left) => self.dokun(m.column as usize, m.row as usize)?,
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    fn dokun(&mut self, x: usize, y: usize) -> io::Result<()> {
        if y + 1 == self.boy {
            let mut w = 0;
            for (ad, c) in DUGMELER {
                w += en(ad);
                if x < w {
                    return self.tus(KeyCode::Char(c));
                }
            }
        } else if y >= 2 {
            let mut w = self.kenar();
            for p in self.s.diz.satirlar.get(self.s.ust + y - 2).into_iter().flatten() {
                let son = w + en(&p.t);
                if (w..son).contains(&x) {
                    if let Some(l) = p.link {
                        self.link_ac(l);
                    }
                    break;
                }
                w = son;
            }
        }
        Ok(())
    }

    fn giris_tusu(&mut self, k: KeyEvent) -> io::Result<()> {
        let Some((tur, s)) = &mut self.giris else { return Ok(()) };
        let tur = *tur;
        match k.code {
            KeyCode::Esc => self.giris_kapat()?,
            KeyCode::Backspace => {
                if s.pop().is_none() {
                    self.giris_kapat()?
                }
            }
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => s.clear(),
            KeyCode::Char(c) => s.push(c),
            KeyCode::Enter => {
                let s = std::mem::take(s).trim().to_string();
                self.giris_kapat()?;
                match tur {
                    _ if s.is_empty() => {}
                    Giris::Adres => self.git(net::adres(&s), Gidis::Yeni),
                    Giris::Link => match s.parse::<usize>() {
                        Ok(n) if n > 0 => self.link_ac(n - 1),
                        _ => self.mesaj = "Link numarası yaz".into(),
                    },
                    Giris::Bul => {
                        self.bul = s;
                        self.bulunan = None;
                        self.bul(true);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn tus(&mut self, k: KeyCode) -> io::Result<()> {
        self.mesaj.clear();
        let ekran = self.icerik_boy().saturating_sub(2).max(1) as isize;
        match k {
            KeyCode::Char('q') => self.bitti = true,
            KeyCode::Esc => {
                if self.is.take().is_some() {
                    self.mesaj = "Vazgeçildi".into()
                }
                self.secili = None;
                self.bulunan = None;
            }
            KeyCode::Char('j') | KeyCode::Down => self.kaydir(1),
            KeyCode::Char('k') | KeyCode::Up => self.kaydir(-1),
            KeyCode::Char(' ') | KeyCode::PageDown => self.kaydir(ekran),
            KeyCode::PageUp => self.kaydir(-ekran),
            KeyCode::Home => self.s.ust = 0,
            KeyCode::End => self.s.ust = self.dipte(),
            KeyCode::Char('g') => self.giris_ac(Giris::Adres, String::new())?,
            KeyCode::Char('/') => self.giris_ac(Giris::Bul, String::new())?,
            KeyCode::Char(c @ '1'..='9') => self.giris_ac(Giris::Link, c.into())?,
            KeyCode::Char('n') => self.bul(true),
            KeyCode::Char('N') => self.bul(false),
            KeyCode::Tab => self.sec(true),
            KeyCode::BackTab => self.sec(false),
            KeyCode::Enter => {
                if let Some(i) = self.secili {
                    self.link_ac(i)
                }
            }
            KeyCode::Char('b') | KeyCode::Left | KeyCode::Backspace => self.tarih(true),
            KeyCode::Char('f') | KeyCode::Right => self.tarih(false),
            KeyCode::Char('a') => self.degis(sayfa(ana_url(), None, true, ana()), Gidis::Yeni),
            KeyCode::Char('?') => self.degis(sayfa(Url::parse("hilal:yardim").unwrap(), None, true, yardim()), Gidis::Yeni),
            KeyCode::Char('z') => {
                let u = Url::parse("hilal:gecmis").unwrap();
                let s = format!("<h1>Geçmiş</h1><ol>{}</ol><p><small>X hepsini siler.</small></p>", liste(&kayit::oku("gecmis.tsv"), 500));
                let d = doc::ic(&s, "Geçmiş", &u);
                self.degis(sayfa(u, None, true, d), Gidis::Yeni);
            }
            KeyCode::Char('X') => {
                self.mesaj = match kayit::gecmisi_sil() {
                    Ok(()) => "Geçmiş silindi".into(),
                    Err(e) => format!("Silinemedi: {e}"),
                }
            }
            KeyCode::Char('T') => {
                tor::ayarla(!tor::acik());
                // Eski kipte başlamış indirme sürmesin.
                let yarim = self.is.take().map(|i| (i.url, i.gidis));
                if let Some((u, g)) = yarim {
                    self.git(u, g);
                } else if self.web() {
                    self.git(self.s.url.clone(), Gidis::Yerine);
                }
                self.mesaj = if tor::acik() { "Tor açık" } else { "Tor kapalı: siteler IP adresini görür" }.into();
            }
            KeyCode::Char('Y') if tor::acik() => {
                tor::yeni_kimlik();
                self.mesaj = "Yeni kimlik".into();
                if self.web() {
                    self.git(self.s.url.clone(), Gidis::Yerine);
                }
            }
            KeyCode::Char('Y') => self.mesaj = "Tor kapalı; T ile aç".into(),
            KeyCode::Char('r') if self.web() => self.git(self.s.url.clone(), Gidis::Yerine),
            KeyCode::Char('o') => {
                if let Some(h) = self.s.ham.as_ref().filter(|_| self.s.html) {
                    self.s.tam = !self.s.tam;
                    self.s.belge = doc::html(h, &self.s.url, self.s.tam);
                    self.mesaj = if self.s.tam { "Sayfanın tamamı" } else { "Okuma düzeni" }.into();
                    (self.s.en, self.s.ust, self.secili) = (0, 0, None);
                    self.yerlestir();
                }
            }
            KeyCode::Char('i') if self.web() => {
                self.mesaj = match kayit::imle(self.s.url.as_str(), &self.s.belge.baslik) {
                    Ok(true) => "Yer imlerine eklendi".into(),
                    Ok(false) => "Yer iminden çıkarıldı".into(),
                    Err(e) => format!("Kaydedilemedi: {e}"),
                }
            }
            KeyCode::Char('t') if self.web() => {
                self.mesaj = match kayit::not(self.s.url.as_str(), &self.s.belge.baslik) {
                    Ok(()) => "Bugünün notuna yazıldı".into(),
                    Err(e) => format!("Yazılamadı: {e}"),
                }
            }
            KeyCode::Char('d') if self.web() => {
                let ac = ["termux-open-url", "xdg-open"].iter().find_map(|p| {
                    Command::new(p).arg(self.s.url.as_str()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
                });
                self.mesaj = match ac {
                    Some(mut c) => {
                        std::thread::spawn(move || c.wait());
                        if tor::acik() { "Telefonun tarayıcısına yollandı (Tor'suz)" } else { "Telefonun tarayıcısına yollandı" }.into()
                    }
                    None => "Dış tarayıcı bulunamadı".into(),
                }
            }
            KeyCode::Char('r' | 'i' | 't' | 'd') => self.mesaj = "Önce bir site aç".into(),
            _ => {}
        }
        Ok(())
    }

    fn tarih(&mut self, geri: bool) {
        let (al, ver) = if geri { (&mut self.geri, &mut self.ileri) } else { (&mut self.ileri, &mut self.geri) };
        match al.pop() {
            Some(s) => {
                ver.push(std::mem::replace(&mut self.s, s));
                self.is = None;
                self.secili = None;
                self.bulunan = None;
                self.yerlestir();
            }
            None => self.mesaj = if geri { "Geride sayfa yok" } else { "İleride sayfa yok" }.into(),
        }
    }

    fn ciz(&self) -> io::Result<()> {
        let mut o = String::with_capacity(32 * 1024);
        o += "\x1b[?2026h\x1b[?25l";
        // Başlık
        let site = self.s.url.host_str().filter(|_| self.web()).unwrap_or("").trim_start_matches("www.").trim_start_matches("html.");
        let site = kisalt(site, self.en / 2);
        let tor = if tor::acik() { " tor" } else { " torsuz" };
        let ad = kisalt(&self.s.belge.baslik, self.en.saturating_sub(en(&site) + en(tor) + 6));
        let bosluk = self.en.saturating_sub(en(&ad) + en(&site) + en(tor) + 5);
        let mut bas = vec![Parca::yeni(" \u{f186} ", LAVANTA), Parca { kalin: true, ..Parca::yeni(ad, YAZI) }, Parca::yeni(" ".repeat(bosluk), YAZI), Parca::yeni(site, SOLUK), Parca::yeni(tor, if tor::acik() { NANE } else { AMBER })];
        if self.web() && self.s.url.scheme() == "http" {
            bas[3].on = AMBER; // şifresiz bağlantı
        }
        self.satir(&mut o, 0, &bas, ZEMIN);
        // Okuma ilerlemesi ya da yükleme
        let cizgi = if let Some(is) = &self.is {
            let t = (is.bas.elapsed().as_millis() / 60) as usize % (self.en + 12);
            let bas = t.saturating_sub(12).min(self.en);
            let son = t.min(self.en);
            vec![Parca::yeni("─".repeat(bas), CIZGI), Parca::yeni("━".repeat(son - bas), AMBER), Parca::yeni("─".repeat(self.en - son), CIZGI)]
        } else {
            let n = self.en * self.s.ust / self.dipte().max(1);
            vec![Parca::yeni("━".repeat(n), LAVANTA), Parca::yeni("─".repeat(self.en - n), CIZGI)]
        };
        self.satir(&mut o, 1, &cizgi, ZEMIN);
        // İçerik
        for r in 0..self.icerik_boy() {
            let i = self.s.ust + r;
            let mut l = vec![Parca::yeni(" ".repeat(self.kenar()), YAZI)];
            for p in self.s.diz.satirlar.get(i).into_iter().flatten() {
                let mut p = p.clone();
                if p.link.is_some() && p.link == self.secili {
                    (p.on, p.arka) = (ZEMIN, Some(LAVANTA));
                }
                l.push(p);
            }
            let z = if self.bulunan == Some(i) { (58, 50, 104) } else { ZEMIN };
            self.satir(&mut o, r + 2, &l, z);
        }
        // Alt satır
        let mut imlec = None;
        let alt: Satir = if let Some((g, s)) = &self.giris {
            let on = match g {
                Giris::Adres => " git › ",
                Giris::Link => " link › ",
                Giris::Bul => " bul › ",
            };
            // Uzun adreste son yazılan kısım görünsün.
            let mut gor = s.as_str();
            while en(gor) + en(on) + 1 >= self.en && !gor.is_empty() {
                gor = &gor[gor.chars().next().unwrap().len_utf8()..];
            }
            imlec = Some(en(on) + en(gor));
            vec![Parca { kalin: true, ..Parca::yeni(on, AMBER) }, Parca::yeni(gor, YAZI)]
        } else if let Some(is) = &self.is {
            let ay = ["·", "•", "●", "•"][(is.bas.elapsed().as_millis() / 240) as usize % 4];
            let tor = if tor::acik() && tor::yuzde() < 100 { format!("Tor %{} · ", tor::yuzde()) } else { String::new() };
            let y = format!(" {ay} {tor}Esc bırakır · {}", is.url.host_str().unwrap_or(""));
            vec![Parca::yeni(kisalt(&y, self.en), AMBER)]
        } else if !self.mesaj.is_empty() {
            vec![Parca::yeni(kisalt(&format!(" {}", self.mesaj), self.en), NANE)]
        } else {
            let mut l: Satir = DUGMELER.iter().map(|(ad, _)| Parca::yeni(*ad, SOLUK)).collect();
            if self.geri.is_empty() {
                l[0].on = CIZGI
            }
            if self.ileri.is_empty() {
                l[1].on = CIZGI
            }
            let w: usize = l.iter().map(|p| en(&p.t)).sum();
            let y = format!("%{} ", 100 * self.s.ust / self.dipte().max(1));
            if w + y.len() <= self.en {
                l.push(Parca::yeni(" ".repeat(self.en - w - y.len()), SOLUK));
                l.push(Parca::yeni(y, LAVANTA));
            }
            l
        };
        self.satir(&mut o, self.boy.saturating_sub(1), &alt, KUTU);
        if let Some(x) = imlec {
            o += &format!("\x1b[{};{}H\x1b[?25h", self.boy, x + 1);
        }
        o += "\x1b[?2026l";
        let mut c = io::stdout().lock();
        c.write_all(o.as_bytes())?;
        c.flush()
    }

    fn satir(&self, o: &mut String, y: usize, l: &[Parca], zemin: Renk) {
        use std::fmt::Write;
        let _ = write!(o, "\x1b[{};1H", y + 1);
        let mut kalan = self.en;
        for p in l {
            let (a, b) = (p.on, p.arka.unwrap_or(zemin));
            let _ = write!(o, "\x1b[0;38;2;{};{};{};48;2;{};{};{}", a.0, a.1, a.2, b.0, b.1, b.2);
            o.push_str(if p.kalin { ";1" } else { "" });
            o.push_str(if p.egik { ";3" } else { "" });
            o.push_str(if p.alti { ";4" } else { "" });
            o.push('m');
            let t = if en(&p.t) > kalan { kisalt(&p.t, kalan) } else { p.t.clone() };
            kalan -= en(&t).min(kalan);
            o.push_str(&t);
        }
        // Satır tam doluyken silmek son sütunu götürür.
        if kalan > 0 {
            let _ = write!(o, "\x1b[0;48;2;{};{};{}m\x1b[K", zemin.0, zemin.1, zemin.2);
        }
    }
}
