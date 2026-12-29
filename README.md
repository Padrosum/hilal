# Hilal

Luna temalı terminal okuma tarayıcısı. Termux için yazıldı, Linux'ta da çalışır. Komutu `gez`.

Sayfadaki menü ve reklam kalabalığını ayıklar, yazıyı ekrana göre dizer. JavaScript çalıştırmaz, form doldurmaz, resim göstermez; böyle siteler için `d` sayfayı telefonun tarayıcısında açar.

```sh
gez                        # ana sayfa
gez padrosum.uk            # siteyi aç
gez aristoteles metafizik  # ara (DuckDuckGo)
gez --metin padrosum.uk    # arayüzsüz, düz metin
```

Linke dokunarak ya da numarasını yazarak açılır. Bütün tuşlar için içeride `?`.

![Ana sayfa, arama ve okuma görünümü](ekran.png)

## Derleme

```sh
pkg install rust clang     # Termux
cargo build --release      # target/release/gez
```

Termux'ta henüz denenmedi. Ay simgesi için Nerd Font gerekir.

## Veriler

Yer imleri ve geçmiş `~/.local/share/hilal`, notlar `~/notlar` içinde, yalnız cihazda durur. Çerez saklanmaz. Aramalar DuckDuckGo'ya gider.

## Lisans

GPL-3.0-or-later. Ayrıntı: [LICENSE](LICENSE).
