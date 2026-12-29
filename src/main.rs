// SPDX-License-Identifier: GPL-3.0-or-later
//! Hilal: Luna temalı terminal okuma tarayıcısı.
mod dizgi;
mod doc;
mod kayit;
mod net;
mod tor;
mod ui;

use std::io::IsTerminal;

pub fn simdi() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let mut metin = !std::io::stdout().is_terminal();
    tor::ayarla(tor::secim());
    if a.first().is_some_and(|x| x == "--torsuz") {
        tor::ayarla(false);
        a.remove(0);
    }
    match a.first().map(String::as_str) {
        Some("--tor") => {
            let y = match a.get(1).map(String::as_str) {
                Some("ac") => tor::sec(true),
                Some("kapat") => tor::sec(false),
                None => Ok(()),
                _ => return eprintln!("gez --tor [ac|kapat]"),
            };
            return match y {
                Ok(()) => println!("Tor varsayılan olarak {}.", if tor::secim() { "açık" } else { "kapalı" }),
                Err(e) => eprintln!("hilal: kaydedilemedi: {e}"),
            };
        }
        Some("--surum") => return println!("hilal {}", env!("CARGO_PKG_VERSION")),
        Some("--yardim" | "--help" | "-h") => {
            return println!("gez                 ana sayfa\ngez <adres>         siteyi aç\ngez <kelimeler>     ara\ngez --metin <...>   arayüzsüz, düz metin yaz\ngez --torsuz <...>  bu sefer Tor'suz (--metin'den önce yazılır)\ngez --tor ac|kapat  Tor'u kalıcı aç ya da kapat\n\nİçeride ? tuşu bütün tuşları gösterir.");
        }
        Some("--metin") => {
            metin = true;
            a.remove(0);
        }
        _ => {}
    }
    let hedef = (!a.is_empty()).then(|| net::adres(&a.join(" ")));
    let sonuc = if metin { duz(hedef) } else { ui::calistir(hedef).map_err(|e| e.to_string()) };
    tor::kapat();
    if let Err(e) = sonuc {
        eprintln!("hilal: {e}");
        std::process::exit(1);
    }
}

fn duz(hedef: Option<url::Url>) -> Result<(), String> {
    use std::io::Write;
    let y = net::indir(&hedef.ok_or("adres ya da arama yaz")?)?;
    let d = if y.html { doc::html(&y.metin, &y.url, false) } else { doc::duz(&y.metin, &y.url) };
    let mut o = std::io::BufWriter::new(std::io::stdout().lock());
    // `gez x | head` boruyu erken kapatınca sessizce bit.
    let _ = (|| -> std::io::Result<()> {
        for l in dizgi::diz(&d, 80, simdi()).satirlar {
            writeln!(o, "{}", dizgi::yazi(&l))?;
        }
        writeln!(o)?;
        for (i, l) in d.linkler.iter().enumerate() {
            writeln!(o, "{} {l}", i + 1)?;
        }
        o.flush()
    })();
    Ok(())
}
