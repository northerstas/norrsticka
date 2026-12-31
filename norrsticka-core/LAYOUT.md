# Layoutreferens for Norrsticka-avbilder

Detta ar facit fran dagens verktyg, kort nog att spara i git. Stora avbilder ar inte incheckade.

## Linux Norrdisk.sh (main, P2 56a26fc0 / ff4efb45)

Kort pa loop-avbilder 4 GiB, 4 GiB+512 B, 16 GiB, 32 GiB, 33 GiB, 64 GiB och 128 GiB.

- MBR: startkod noll utom UUID pa byte 384 och signatur pa byte 440. Signaturen ar UUID-byte 12-15. P1 start 2048, typ 0x07, startbar. P2 65536 sektorer, typ 0xEF. P2-start delbar med 8. Om avbildens sektorantal inte ar delbart med 8 lamnas de overskjutande sektorerna sist.
- Sektor 1-2047: nollor.
- P1: exFAT fran mkfs.exfat 1.2.9, etikett Norrsticka. Kluster 32 KiB till och med 32 GiB, 128 KiB fran 33 GiB. Volymserienummer slumpas. FAT-offset 2048 sektorer in i P1.
- P2: skriven bit-exakt fran den uppackade imagen. FAT16 hidden sectors (byte 0x1C) ar 0. Etikett NORREFI, serienummer 4E4F5252.
- fsck.exfat pa P1: clean.

Slumpfalt: UUID, disksignatur, P1-serienummer.

## Windows Norrdisk (kalla + FatFs i samma trad)

Windows-verktyget kunde inte koras pa den har Linux-byggdatorn (ingen Windows, ingen KVM). Kallkoden sager:

- Samma MBR-regel som Linux, med slumpat GUID pa byte 384.
- P1 formateras med FatFs, kluster efter hela avbildens GiB, samma 32/128-grans.
- FatFs satter etiketten Norrsticka i rotkatalogen. Volymserienummer ar fast 0x4E210000 (2019-01-01).
- P2 packas upp, sha256 kontrolleras, darefter skrivs P2-start i hidden sectors.

Jamforelse mot en verklig Windows-korning gors i CI pa en virtuell VHD. Tills den korningen har last referensen far Windows-facit inte hittas pa.

## Karnan

Farsk installation foljer Windows-sattets MBR, FatFs-exFAT och P2 hidden sectors, med etikett Norrsticka. Uppdatering behaller MBR, UUID och P1.

P2 MBR-typ ar 0xEF, samma som gamla Norrdisk. Typ 0x16 far GRUB att underkanna partitionsposterna, sa den anvands inte. GPT ger NORREFI attributbit 62 och 63. P1 forblir basic data utan dolda bitar.
