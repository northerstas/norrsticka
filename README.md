# Norrsticka

Norrsticka gör ett USB-minne bootbart med plats för så många ISO-bilder stickan rymmer. Kopiera ISO-filerna till Norrsticka-partitionen på minnet och välj vilken du vill starta i menyn.

Aktuell version är v1.0.1. Semantisk versionsnumrering används sedan v1.0.0.

## Varför Norrsticka finns

Det fanns ett behov av att skapa en tillförlitlig och säker bootbar USB-lösning. En lösning som innebar 100% öppen källkod.

- **Inga dolda binärer.** Allt byggs från källkodsarkivet utom shim och MokManager, som kommer oförändrade från Rocky Linux 9, signerade av Microsoft; deras källkod finns med.
- **Secure Boot respekteras.** Startfilerna är signerade med mitt eget certifikat, som du själv väljer att lita på. Osignerade ISO-filer stoppas med en varning och startar bara om du själv stänger av Secure Boot.
- **Inga ändringar i ISO-filerna eller på datorns disk.** Det som startar är exakt den fil du förväntar dig.
- **Utvecklat i Sverige.**

## Valda begränsningar

- **Inget stöd för Legacy BIOS**
- **Inget stöd för persistence**
- **Inget stöd för plugins**
- **Inget stöd för andra arkitekturer än x86_64**
- **Inga nätverksfunktioner**

Dessa begränsningar är beslutade för att upprätthålla säkerhet och minimera åverkan på sticka och dator.

## Status

Författaren har testat programmet. `Norrdisk.exe` är inte kodsignerad, så Windows SmartScreen kan varna.

## Filer i v1.0.1

Hämta filerna från [v1.0.1](https://github.com/northerstas/norrsticka/releases/tag/v1.0.1) eller från [senaste utgåvan](https://github.com/northerstas/norrsticka/releases/latest).

- `Norrdisk.exe`
- `Norrdisk.tar.xz`
- `norrsticka-v1.0.1-src.tar.xz`
- `SHA256SUMS`

Lägg filerna i samma katalog och kontrollera nedladdningen med:

```
sha256sum -c SHA256SUMS
```

## Föregående utgåva

Den föregående utgåvan hette r21. Stickor från den utgåvan, eller äldre, visas som `r21 eller äldre`.

## Kom igång

1. Hämta `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.1-src.tar.xz` och `SHA256SUMS` från [v1.0.1](https://github.com/northerstas/norrsticka/releases/tag/v1.0.1) eller [senaste utgåvan](https://github.com/northerstas/norrsticka/releases/latest).
2. Lägg filerna i samma katalog och kör `sha256sum -c SHA256SUMS`.
3. I Windows startar du `Norrdisk.exe`. Filen är inte kodsignerad, så SmartScreen kan varna. Inställningar och logg sparas i `%LOCALAPPDATA%\Norrsticka\` (`Norrdisk.ini` och `log.txt`). Om den mappen inte kan skapas används `%TEMP%\Norrsticka\`.
4. I Linux packar du upp `Norrdisk.tar.xz` och kör `sudo ./Norrdisk` (fristående startfil; fungerar från valfri katalog). Linux-verktyget skriver ingen inställningsfil och ingen logg.
5. Kopiera dina ISO-filer till Norrsticka-partitionen.
6. Starta datorn från stickan. Med Secure Boot på visas MokManager första gången. Välj Enroll key from disk, sedan `norrsticka_sb.cer`, och kontrollera att det står CN=Norrsticka Secure Boot.

## Installationskärna för avbildsfiler

Katalogen `norrsticka-core` innehåller en gemensam kärna som skriver Norrsticka till avbildsfiler. Standardvägen skriver bara till avbildsfiler. Enhetsstödet i `norrsticka-app` öppnar en redan kontrollerad disk.

Om avbilden redan har en giltig Norrsticka-layout behålls filerna på Norrsticka-partitionen. Annars skapas layouten på nytt. En uttrycklig ominstallation finns också.

## Bygg om från källkod

Källkodsarkivet är `norrsticka-v1.0.1-src.tar.xz`. Se `NOTES.md` och `SOURCE_ARCHIVE.tsv` i källkodsarkivet. Där finns uppströmskällor, patchar och byggrecept, alla låsta med SHA-256. Ett eget bygge av shim blir osignerat och startar inte med Secure Boot på.

## Installationsfönster

Ett nytt fönster för installation finns i `norrsticka-app`. Det är byggt med Slint och visar de godkända tillstånden. Fönstret listar bara USB-minnen. Systemdisken och interna diskar visas inte och skrivs inte. Finns Norrsticka redan på stickan behålls filerna. Annars raderas stickan efter en varning.

I Windows körs programmet som administratör. I Linux körs fönstret som vanlig användare, och skrivningen görs av en smal hjälpare via `pkexec`. Kommandona `list`, `install` och `update` kan köras med `sudo`.

De släppta verktygen `Norrdisk.exe` och `Norrdisk.tar.xz` är oförändrade. De nya filerna `Norrsticka.exe` och `Norrsticka.tar.xz` byggs bara som CI-artefakter i den här ändringen.

Bygg fönstret med Rust 1.96:

```
cd norrsticka-app
cargo build --release
```

Svenska är standardspråk. Flaggan byter till engelska. Valet sparas.

## Licens

Norrsticka är fri programvara under GNU General Public License v3 (GPLv3), se `COPYING`. Delar som kommer från andra projekt behåller sina egna licenser och upphovsrättsrader, se `NOTICE`. Tux-ikonen är gjord av Larry Ewing med The GIMP. Installationsfönstret använder Slint under GPL-3.0-only.

---

# Norrsticka (English)

Norrsticka makes a USB stick bootable, with room for as many ISO images as the stick can hold. Copy the ISO files to the Norrsticka partition on the stick and choose which one to start from the menu.

The current version is v1.0.1. Semantic versioning has been used since v1.0.0.

## Why Norrsticka exists

There was a need for a reliable and secure bootable USB solution. A solution built on 100% open source.

- **No hidden binaries.** Everything is built from the source archive except shim and MokManager, which come unchanged from Rocky Linux 9, signed by Microsoft; their source is included.
- **Secure Boot is respected.** The boot files are signed with my own certificate, which you choose to trust yourself. Unsigned ISO files are stopped with a warning and only start if you turn off Secure Boot yourself.
- **No changes to the ISO files or to the computer's disk.** What starts is exactly the file you expect.
- **Developed in Sweden.**

## Deliberate limitations

- **No Legacy BIOS support**
- **No persistence support**
- **No plugin support**
- **No architectures other than x86_64**
- **No network features**

These limitations were chosen to maintain security and minimise the impact on the stick and the computer.

## Status

The author has tested the program. `Norrdisk.exe` is not code-signed, so Windows SmartScreen may warn.

## Files in v1.0.1

Download the files from [v1.0.1](https://github.com/northerstas/norrsticka/releases/tag/v1.0.1) or from the [latest release](https://github.com/northerstas/norrsticka/releases/latest).

- `Norrdisk.exe`
- `Norrdisk.tar.xz`
- `norrsticka-v1.0.1-src.tar.xz`
- `SHA256SUMS`

Put the files in the same directory and verify the download with:

```
sha256sum -c SHA256SUMS
```

## Previous release

The previous release was called r21. Sticks from that release, or older, are shown as `r21 or older`.

## Getting started

1. Download `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.1-src.tar.xz` and `SHA256SUMS` from [v1.0.1](https://github.com/northerstas/norrsticka/releases/tag/v1.0.1) or the [latest release](https://github.com/northerstas/norrsticka/releases/latest).
2. Put the files in the same directory and run `sha256sum -c SHA256SUMS`.
3. On Windows, start `Norrdisk.exe`. The file is not code-signed, so SmartScreen may warn. Settings and the log are stored in `%LOCALAPPDATA%\Norrsticka\` (`Norrdisk.ini` and `log.txt`). If that folder cannot be created, `%TEMP%\Norrsticka\` is used.
4. On Linux, unpack `Norrdisk.tar.xz` and run `sudo ./Norrdisk` (standalone launcher; works from any directory). The Linux tool writes no settings file and no log.
5. Copy your ISO files to the Norrsticka partition.
6. Boot the computer from the stick. With Secure Boot on, MokManager appears the first time. Choose Enroll key from disk, then `norrsticka_sb.cer`, and check that it says CN=Norrsticka Secure Boot.

## Installer core for image files

The `norrsticka-core` directory contains a shared core that writes Norrsticka to image files. The default path writes image files only. Device support in `norrsticka-app` opens a disk that has already been checked.

If the image already has a valid Norrsticka layout, files on the Norrsticka partition are kept. Otherwise the layout is created from scratch. An explicit reinstall is also available.

## Rebuild from source

The source archive is `norrsticka-v1.0.1-src.tar.xz`. See `NOTES.md` and `SOURCE_ARCHIVE.tsv` in the source archive. They list upstream sources, patches and build recipes, all pinned with SHA-256. A shim you build yourself is unsigned and will not start with Secure Boot on.

## Installer window

A new installer window is in `norrsticka-app`. It is built with Slint and shows the approved states. The window lists USB sticks only. The system disk and internal disks are not shown and are not written. If Norrsticka is already on the stick, the files are kept. Otherwise the stick is erased after a warning.

On Windows the program runs as administrator. On Linux the window runs as a normal user, and a narrow helper writes through `pkexec`. The commands `list`, `install` and `update` can be run with `sudo`.

The released tools `Norrdisk.exe` and `Norrdisk.tar.xz` are unchanged. The new files `Norrsticka.exe` and `Norrsticka.tar.xz` are built only as CI artifacts in this change.

Build the window with Rust 1.96:

```
cd norrsticka-app
cargo build --release
```

Swedish is the default language. The flag switches to English. The choice is saved.

## License

Norrsticka is free software under the GNU General Public License v3 (GPLv3), see `COPYING`. Parts that come from other projects keep their own licenses and copyright lines, see `NOTICE`. The Tux icon was made by Larry Ewing with The GIMP. The installer window uses Slint under GPL-3.0-only.
