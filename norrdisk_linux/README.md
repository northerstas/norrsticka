# Norrdisk (Linux)

Den har filen foljer med Norrsticka v1.0.0. Hamta utgavan fran [v1.0.0](https://github.com/northerstas/norrsticka/releases/tag/v1.0.0) eller [senaste utgavan](https://github.com/northerstas/norrsticka/releases/latest).

Filerna ar `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.0-src.tar.xz` och `SHA256SUMS`. Lagg dem i samma katalog och kor `sha256sum -c SHA256SUMS`.

Forfattaren har testat programmet. `Norrdisk.exe` ar inte kodsignerad, sa Windows SmartScreen kan varna. Den har texten pastar inte att en installation har slutforts, och inte att ett USB-minne har skrivits.

Gor ett **tomt** USB-minne (eller en loop-avbild) till en **Norrsticka**.

## Anvandning

Efter uppackning av `Norrdisk.tar.xz`:

```bash
sudo ./Norrdisk -l
sudo ./Norrdisk --verify-payload
sudo ./Norrdisk -i /dev/sdX --dry-run
sudo ./Norrdisk -i /dev/sdX
```

`Norrdisk` ar en **fristaende startfil**. Den fungerar fran vilken arbetskatalog som helst (ingen `cd` behovs) och bar med sig payload och `mkfs.exfat`.

Den uppackade kallformen `norrdisk_linux/Norrdisk.sh` gar fortfarande att kora om `payload/` och `tool/` ligger bredvid skriptet (sokvagar relativt skriptet, inte arbetskatalogen).

## Sprak

Svenska ar standard. Engelska: `--lang en` eller `NORRDISK_LANG=en`.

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

## Sakerhet

- Ingen `sbsign` och ingen EFI-ombyggnad. P2-avbilden foljer med oforandrad.
- Skriv bara till ett minne du sjalv har valt och kontrollerat (`-l`, `--dry-run`).

## Kallkod och licenser

Se `licenses/SOURCE.txt` (ingar i den fristaende startfilen och packas upp vid korning). Norrsticka ar fri programvara under GPL-3.0-or-later, se `COPYING` i kallkodsarkivet. Upphovsrattsrader finns i `NOTICE`.

---

# Norrdisk (Linux, English)

This file is part of Norrsticka v1.0.0. Download the release from [v1.0.0](https://github.com/northerstas/norrsticka/releases/tag/v1.0.0) or the [latest release](https://github.com/northerstas/norrsticka/releases/latest).

The files are `Norrdisk.exe`, `Norrdisk.tar.xz`, `norrsticka-v1.0.0-src.tar.xz` and `SHA256SUMS`. Put them in the same directory and run `sha256sum -c SHA256SUMS`.

The author has tested the program. `Norrdisk.exe` is not code-signed, so Windows SmartScreen may warn. This text does not claim that an installation was completed, or that a USB stick was written.

Makes an **empty** USB stick (or a loop image) into a **Norrsticka**.

## Use

After unpacking `Norrdisk.tar.xz`:

```bash
sudo ./Norrdisk -l
sudo ./Norrdisk --verify-payload
sudo ./Norrdisk -i /dev/sdX --dry-run
sudo ./Norrdisk -i /dev/sdX
```

`Norrdisk` is a **standalone launcher**. It works from any working directory (no `cd` needed) and carries the payload and `mkfs.exfat` inside.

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

See `licenses/SOURCE.txt` (included in the standalone launcher and unpacked when it runs). Norrsticka is free software under GPL-3.0-or-later, see `COPYING` in the source archive. Copyright lines are in `NOTICE`.
