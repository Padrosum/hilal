# Hilal

Luna temalı terminal okuma tarayıcısı. Termux için yazıldı, Linux'ta da çalışır. Komutu `gez`.

Sayfadaki menü ve reklam kalabalığını ayıklar, yazıyı ekrana göre dizer. JavaScript çalıştırmaz, form doldurmaz, resim göstermez; böyle siteler için `d` sayfayı telefonun tarayıcısında açar.

```sh
gez                        # ana sayfa
gez padrosum.uk            # siteyi aç
gez aristoteles metafizik  # ara (DuckDuckGo)
gez --metin padrosum.uk    # arayüzsüz, düz metin
```

## Tor

Sayfalar varsayılan olarak [Tor](https://www.torproject.org) üstünden açılır. Site IP adresini, internet sağlayıcın da girdiğin siteyi görmez; site adları da Tor içinde çözülür. Tor bağlanamazsa sayfa açılmaz, gizlice doğrudan bağlantıya geçilmez. Üst satırda `tor` ya da `torsuz` yazar.

```sh
pkg install tor libandroid-execinfo   # gerekli
gez --torsuz padrosum.uk              # bu sefer Tor'suz
gez --tor kapat                       # kalıcı kapat (ac: yeniden aç)
```

İçeride `T` Tor'u açıp kapatır, `Y` başka bir çıkıştan yeniler. Onion adresleri açılır, aramalar DuckDuckGo'nun onion adresine gider.

- Bazı siteler ve DuckDuckGo, Tor'dan gelene robot doğrulaması sorar; Hilal bunu gösteremez ve söyler.
- Hilal Tor Browser değildir. Yüksek riskli işlerde Tor Browser kullan.
- `d` ile açılan sayfa telefonun tarayıcısına, Tor'suz gider. Geçmiş cihazda saklanır, `X` siler.
- Operatörün Tor'u engelliyorsa köprü ayarını `~/.config/hilal/torrc` dosyasına yaz.

## Kullanım

Linke dokunarak ya da numarasını yazarak açılır. Bütün tuşlar için içeride `?`.

![Ana sayfa, arama ve okuma görünümü](ekran.png)

## Termux'a kurulum

[termux-padros](https://github.com/Padrosum/termux-padros) kurulumu `gez` komutunu da getirir. Tek başına:

```sh
curl -fL -o $PREFIX/bin/gez https://github.com/Padrosum/hilal/releases/latest/download/gez-aarch64
chmod +x $PREFIX/bin/gez
```

## Derleme

```sh
pkg install rust clang     # Termux
cargo build --release      # target/release/gez
```

Her sürüm Termux'un ARM Docker ortamında sınanır. Ay simgesi için Nerd Font gerekir.

## Veriler

Yer imleri ve geçmiş `~/.local/share/hilal`, notlar `~/notlar` içinde, yalnız cihazda durur. Çerez saklanmaz. Aramalar DuckDuckGo'ya gider (Tor açıkken onion adresine).

## Lisans

GPL-3.0-or-later. Ayrıntı: [LICENSE](LICENSE).
