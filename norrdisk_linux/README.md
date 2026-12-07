# Norrdisk (Linux)

Gör ett **tomt** USB-minne (eller en loop-avbild) till en **Norrsticka**.
Makes an **empty** USB stick (or a loop image) into a **Norrsticka**.

## Enkel användning / Simple use

Efter upplpackning av `Norrdisk.tar.xz`:

```bash
sudo ./Norrdisk -l
sudo ./Norrdisk --verify-payload
sudo ./Norrdisk -i /dev/sdX --dry-run
sudo ./Norrdisk -i /dev/sdX
```

`Norrdisk` är en **fristående startfil**. Den fungerar från vilken arbetskatalog som helst
(ingen `cd` behövs) och bär med sig payload + `mkfs.exfat` internt.

`Norrdisk` is a **standalone launcher**. It works from any working directory
(no `cd` needed) and carries payload + `mkfs.exfat` inside.

Avancerat / advanced: den uppackade källformen `norrdisk_linux/Norrdisk.sh` går fortfarande
att köra om `payload/` och `tool/` ligger bredvid skriptet (sökvägar relativt skriptet, inte cwd).

## Språk / Language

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

- Ingen `sbsign` / ingen EFI-ombyggnad: paketet skriver P2-imagen oförändrad.
- Skriv bara till ett minne du själv har valt och kontrollerat (`-l`, `--dry-run`).

## Källkod och licenser

Se `licenses/SOURCE.txt` (ingår i den fristående startfilen och packas upp vid körning).
