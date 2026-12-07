# Norrsticka

Norrsticka gor ett USB-minne bootbart med plats for sa manga ISO-bilder stickan rymmer. Kopiera ISO-filerna till Norrsticka-partitionen pa minnet och valj vilken du vill starta i menyn.

Aktuell version ar v1.0.0. Fran den har versionen anvands semantisk versionsnumrering.

## Varfor Norrsticka finns

Det fanns ett behov av att skapa en tillforlitlig och saker bootbar USB-losning. En losning som innebar 100% oppen kallkod.

- **100% oppen kallkod.** Allt pa stickan och i installationsverktygen kan byggas om fran kallkodsarkivet. **Inga dolda binarer**.
- **Secure Boot respekteras.** Startfilerna ar signerade med mitt eget certifikat, som du sjalv valjer att lita pa. Osignerade ISO-filer stoppas med en varning och startar bara om du sjalv stanger av Secure Boot.
- **Inga andringar i ISO-filerna eller pa datorns disk.** Det som startar ar exakt den fil du forvantar dig.
- **Utvecklat i Sverige.**

## Valda begransningar

- **Inget stod for Legacy BIOS**
- **Inget stod for persistence**
- **Inget stod for plugins**
- **Inget stod for andra arkitekturer an x86_64**
- **Inga natverksfunktioner**

Dessa begransningar ar beslutade for att upprathalla sakerhet och minimera averkan pa sticka och dator.

## Status

Forfattaren har testat programmet. `Norrdisk.exe` ar inte kodsignerad, sa Windows SmartScreen kan varna.

Den har texten pastar inte att en installation har slutforts, och inte att ett USB-minne har skrivits. Stegen langre ner ar instruktioner. De ar inte en rapport om en utford skrivning.

## Filer i v1.0.0

Hamta filerna fran [v1.0.0](https://github.com/northerstas/norrsticka/releases/tag/v1.0.0) eller fran [senaste utgavan](https://github.com/northerstas/norrsticka/releases/latest).

- `Norrdisk.exe`
- `Norrdisk.tar.xz`
- `norrsticka-v1.0.0-src.tar.xz`
- `SHA256SUMS`

Lagg filerna i samma katalog och kontrollera nedladdningen med:

```
sha256sum -c SHA256SUMS
```

## Foregaende utgava

Den foregaende utgavan hette r21. Stickor fran den utgavan, eller aldre, visas som `r21 eller aldre`.

## Kom igang

1. Hamta `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.0-src.tar.xz` och `SHA256SUMS` fran [v1.0.0](https://github.com/northerstas/norrsticka/releases/tag/v1.0.0) eller [senaste utgavan](https://github.com/northerstas/norrsticka/releases/latest).
2. Lagg filerna i samma katalog och kor `sha256sum -c SHA256SUMS`.
3. I Windows startar du `Norrdisk.exe`. Filen ar inte kodsignerad, sa SmartScreen kan varna.
4. I Linux packar du upp `Norrdisk.tar.xz` och kor `sudo ./Norrdisk` (fristaende startfil; fungerar fran valfri katalog).
5. Kopiera dina ISO-filer till Norrsticka-partitionen.
6. Starta datorn fran stickan. Med Secure Boot pa visas MokManager forsta gangen. Valj Enroll key from disk, sedan `norrsticka_sb.cer`, och kontrollera att det star CN=Norrsticka Secure Boot.

## Bygg om fran kallkod

Kallkodsarkivet ar `norrsticka-v1.0.0-src.tar.xz`. `SOURCE_ARCHIVE.tsv` listar filerna med SHA-256. Byggnoter finns i `NOTES.md`.

## Licens

Norrsticka ar fri programvara under GNU General Public License v3 (GPLv3), se `COPYING`. Upphovsrattsrader finns i `NOTICE`. Tux-ikonen ar gjord av Larry Ewing med The GIMP.

---

# Norrsticka (English)

Norrsticka makes a USB stick bootable, with room for as many ISO images as the stick can hold. Copy the ISO files to the Norrsticka partition on the stick and choose which one to start from the menu.

The current version is v1.0.0. From this version on, Norrsticka uses semantic versioning.

## Why Norrsticka exists

There was a need for a reliable and secure bootable USB solution. A solution built on 100% open source.

- **100% open source.** Everything on the stick and in the install tools can be rebuilt from the source archive. **No hidden binaries**.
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

This text does not claim that an installation was completed, or that a USB stick was written. The steps further down are instructions. They are not a report of a completed write.

## Files in v1.0.0

Download the files from [v1.0.0](https://github.com/northerstas/norrsticka/releases/tag/v1.0.0) or from the [latest release](https://github.com/northerstas/norrsticka/releases/latest).

- `Norrdisk.exe`
- `Norrdisk.tar.xz`
- `norrsticka-v1.0.0-src.tar.xz`
- `SHA256SUMS`

Put the files in the same directory and verify the download with:

```
sha256sum -c SHA256SUMS
```

## Previous release

The previous release was called r21. Sticks from that release, or older, are shown as `r21 or older`.

## Getting started

1. Download `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.0-src.tar.xz` and `SHA256SUMS` from [v1.0.0](https://github.com/northerstas/norrsticka/releases/tag/v1.0.0) or the [latest release](https://github.com/northerstas/norrsticka/releases/latest).
2. Put the files in the same directory and run `sha256sum -c SHA256SUMS`.
3. On Windows, start `Norrdisk.exe`. The file is not code-signed, so SmartScreen may warn.
4. On Linux, unpack `Norrdisk.tar.xz` and run `sudo ./Norrdisk` (standalone launcher; works from any directory).
5. Copy your ISO files to the Norrsticka partition.
6. Boot the computer from the stick. With Secure Boot on, MokManager appears the first time. Choose Enroll key from disk, then `norrsticka_sb.cer`, and check that it says CN=Norrsticka Secure Boot.

## Rebuild from source

The source archive is `norrsticka-v1.0.0-src.tar.xz`. `SOURCE_ARCHIVE.tsv` lists the files with SHA-256. Build notes are in `NOTES.md`.

## License

Norrsticka is free software under the GNU General Public License v3 (GPLv3), see `COPYING`. Copyright lines are in `NOTICE`. The Tux icon was made by Larry Ewing with The GIMP.
