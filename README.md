# Norrsticka

Norrsticka gör ett USB-minne bootbart med plats för så många ISO-bilder stickan rymmer. Kopiera ISO-filerna till Norrsticka-partitionen på minnet och välj vilken du vill starta i menyn.

## Varför Norrsticka finns

Det fanns ett behov av att skapa en tillförlitlig och säker bootbar USB-lösning. En lösning som innebar 100% öppen källkod.

- **100% Open Source.** Allt på stickan och i installationsverktygen kan byggas om från källkodsarkivet. **Inga dolda binärer**.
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

## Filer i den här utgåvan (r21)

Kontrollera nedladdningen med SHA-256, eller med `sha256sum -c SHA256SUMS`.

- Windows-program: `Norrdisk.exe` — SHA-256: `347dc490c554de6e340ca314a4c12935f216ce0137d6b1626365005bcb543547`
- Linux-paket: `Norrdisk.tar.xz` — SHA-256: `b39606bac91c50f3116c58e8a14f6873851787fa59821f7ee1c4f30a7e250e91`

## Kom igång

1. Ladda ner `Norrdisk.exe` (Windows) eller `Norrdisk.tar.xz` (Linux) från Releases och kontrollera SHA-256 enligt listan ovan.
2. Skriv stickan med `Norrdisk.exe` i Windows. I Linux packar du upp `Norrdisk.tar.xz` och kör `sudo ./Norrdisk` (fristående startfil; fungerar från valfri katalog).
3. Kopiera dina ISO-filer till Norrsticka-partitionen.
4. Starta datorn från stickan. Med Secure Boot på visas MokManager första gången. Välj Enroll key from disk, sedan `norrsticka_sb.cer`, och kontrollera att det står CN=Norrsticka Secure Boot.

## Bygg om från källkod

Se `NOTES.md` och `SOURCE_ARCHIVE.tsv` i källkodsarkivet. Där finns uppströmskällor, patchar och byggrecept, alla låsta med SHA-256.

## Licens

Norrsticka är fri programvara under GNU General Public License v3 (GPLv3), se `COPYING`. Delar som kommer från andra projekt behåller sina egna licenser och upphovsrättsrader, se `NOTICE`. Tux-ikonen är gjord av Larry Ewing med The GIMP.

---

# Norrsticka (English)

Norrsticka makes a USB stick bootable, with room for as many ISO images as the stick can hold. Copy the ISO files to the Norrsticka partition on the stick and choose which one to start from the menu.

## Why Norrsticka exists

There was a need for a reliable and secure bootable USB solution. A solution built on 100% open source.

- **100% Open Source.** Everything on the stick and in the install tools can be rebuilt from the source archive. **No hidden binaries**.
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

## Files in this release (r21)

Verify the download with SHA-256, or with `sha256sum -c SHA256SUMS`.

- Windows program: `Norrdisk.exe` — SHA-256: `347dc490c554de6e340ca314a4c12935f216ce0137d6b1626365005bcb543547`
- Linux package: `Norrdisk.tar.xz` — SHA-256: `b39606bac91c50f3116c58e8a14f6873851787fa59821f7ee1c4f30a7e250e91`

## Getting started

1. Download `Norrdisk.exe` (Windows) or `Norrdisk.tar.xz` (Linux) from Releases and verify SHA-256 against the list above.
2. Write the stick with `Norrdisk.exe` on Windows. On Linux, unpack `Norrdisk.tar.xz` and run `sudo ./Norrdisk` (standalone launcher; works from any directory).
3. Copy your ISO files to the Norrsticka partition.
4. Boot the computer from the stick. With Secure Boot on, MokManager appears the first time. Choose Enroll key from disk, then `norrsticka_sb.cer`, and check that it says CN=Norrsticka Secure Boot.

## Rebuild from source

See `NOTES.md` and `SOURCE_ARCHIVE.tsv` in the source archive. They list upstream sources, patches and build recipes, all pinned with SHA-256.

## License

Norrsticka is free software under the GNU General Public License v3 (GPLv3), see `COPYING`. Parts that come from other projects keep their own licenses and copyright lines, see `NOTICE`. The Tux icon was made by Larry Ewing with The GIMP.
