# Norrdisk (Linux)

Den här filen följer med Norrsticka v1.0.1. Hämta utgåvan från [v1.0.1](https://github.com/northerstas/norrsticka/releases/tag/v1.0.1) eller [senaste utgåvan](https://github.com/northerstas/norrsticka/releases/latest).

Filerna är `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.1-src.tar.xz` och `SHA256SUMS`. Lägg dem i samma katalog och kör `sha256sum -c SHA256SUMS`.

Författaren har testat programmet. `Norrdisk.exe` är inte kodsignerad, så Windows SmartScreen kan varna.

Gör ett **tomt** USB-minne (eller en loop-avbild) till en **Norrsticka**.

## Användning

Efter uppackning av `Norrdisk.tar.xz`:

```bash
sudo ./Norrdisk -l
sudo ./Norrdisk --verify-payload
sudo ./Norrdisk -i /dev/sdX --dry-run
sudo ./Norrdisk -i /dev/sdX
```

`Norrdisk` är en **fristående startfil**. Den fungerar från vilken arbetskatalog som helst (ingen `cd` behövs) och bär med sig payload och `mkfs.exfat`. Verktyget skriver ingen inställningsfil och ingen logg. Tillfälliga filer ligger i en katalog från `mktemp` och tas bort när körningen är slut, även med `sudo`.

Den uppackade källformen `norrdisk_linux/Norrdisk.sh` går fortfarande att köra om `payload/` och `tool/` ligger bredvid skriptet (sökvägar relativt skriptet, inte arbetskatalogen).

## Språk

Svenska är standard. Engelska: `--lang en` eller `NORRDISK_LANG=en`.

```bash
sudo ./Norrdisk --lang en -l
```

## Layout

MBR/dos.

| Part | FS | Size | Type | Label | Notes |
|------|----|------|------|-------|-------|
| P1 | exFAT | rest | 0x07 bootable | `Norrsticka` | ISO / data |
| P2 | FAT16 | ~32 MiB | 0xEF | `NORREFI` | volume id `4E4F5252` |

## Krav

- root (`sudo`)
- `sfdisk`, `partx`/`partprobe`, `xz`, `dd`, `blockdev`, `tar`; `mtools` (valfritt)
- Licens: GPL-3.0-or-later

## Säkerhet

- Ingen `sbsign` och ingen EFI-ombyggnad. P2-avbilden följer med oförändrad.
- Skriv bara till ett minne du själv har valt och kontrollerat (`-l`, `--dry-run`).

## Källkod och licenser

Se `licenses/SOURCE.txt` (ingår i den fristående startfilen och packas upp vid körning). Norrsticka är fri programvara under GPL-3.0-or-later, se `COPYING` i källkodsarkivet. Delar som kommer från andra projekt behåller sina egna licenser och upphovsrättsrader, se `NOTICE`.

---

# Norrdisk (Linux, English)

This file is part of Norrsticka v1.0.1. Download the release from [v1.0.1](https://github.com/northerstas/norrsticka/releases/tag/v1.0.1) or the [latest release](https://github.com/northerstas/norrsticka/releases/latest).

The files are `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.1-src.tar.xz` and `SHA256SUMS`. Put them in the same directory and run `sha256sum -c SHA256SUMS`.

The author has tested the program. `Norrdisk.exe` is not code-signed, so Windows SmartScreen may warn.

Makes an **empty** USB stick (or a loop image) into a **Norrsticka**.

## Use

After unpacking `Norrdisk.tar.xz`:

```bash
sudo ./Norrdisk -l
sudo ./Norrdisk --verify-payload
sudo ./Norrdisk -i /dev/sdX --dry-run
sudo ./Norrdisk -i /dev/sdX
```

`Norrdisk` is a **standalone launcher**. It works from any working directory (no `cd` needed) and carries the payload and `mkfs.exfat` inside. The tool writes no settings file and no log. Temporary files live in a `mktemp` directory and are removed when the run ends, including under `sudo`.

The unpacked source form `norrdisk_linux/Norrdisk.sh` can still be run when `payload/` and `tool/` sit next to the script (paths relative to the script, not the working directory).

## Language

Swedish is the default. English: `--lang en` or `NORRDISK_LANG=en`.

```bash
sudo ./Norrdisk --lang en -l
```

## Layout

MBR/dos.

| Part | FS | Size | Type | Label | Notes |
|------|----|------|------|-------|-------|
| P1 | exFAT | rest | 0x07 bootable | `Norrsticka` | ISO / data |
| P2 | FAT16 | ~32 MiB | 0xEF | `NORREFI` | volume id `4E4F5252` |

## Requirements

- root (`sudo`)
- `sfdisk`, `partx`/`partprobe`, `xz`, `dd`, `blockdev`, `tar`; `mtools` (optional)
- License: GPL-3.0-or-later

## Safety

- No `sbsign` and no EFI rebuild. The P2 image is included unchanged.
- Write only to a drive you have chosen and checked yourself (`-l`, `--dry-run`).

## Source and licenses

See `licenses/SOURCE.txt` (included in the standalone launcher and unpacked when it runs). Norrsticka is free software under GPL-3.0-or-later, see `COPYING` in the source archive. Parts that come from other projects keep their own licenses and copyright lines, see `NOTICE`.
