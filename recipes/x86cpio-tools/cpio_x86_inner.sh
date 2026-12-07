#!/bin/bash
# Bygger x86_64-verktygen i norr_x86.cpio (musl-statiska) från källa.
# Körs i en Debian-byggcontainer. /dl = nedladdade uppströmskällor (verify/MANIFEST.x86cpio.sha256), /img = cpio-mall, /src = upstream-base-1.1.18-6116894a-subset (omdöpta sökvägar, se norrsticka/REPACK_MAP), /out = byggkatalog.
set -ex
export SOURCE_DATE_EPOCH=1760400000
O=/out/build-x86cpio; rm -rf $O; mkdir -p $O/bin $O/unstripped $O/log $O/cfg
cp /verify/busybox/busybox-1.32.0-norr-cpio.config $O/cfg/busybox-full-base.config
(cd /dl && sha256sum -c --strict /verify/MANIFEST.x86cpio.sha256)
apt-get install -y -qq cpio >/dev/null 2>&1 || { apt-get update -qq; apt-get install -y -qq cpio >/dev/null; }
J=$(nproc); P=/opt/x86s; mkdir -p $P
B=/tmp/bx; rm -rf $B; mkdir -p $B; cd $B
# --- musl 1.2.6 (prefix-namnet musl125 är historiskt) ---
tar xf /dl/musl-1.2.6.tar.gz && (cd musl-1.2.6 && ./configure --prefix=/opt/musl125 --disable-shared && make -j$J && make install) > $O/log/musl.log 2>&1
export CC="/opt/musl125/bin/musl-gcc"; KH="-idirafter /out/kernel-uapi"
export CFLAGS="-Os -static -D_FILE_OFFSET_BITS=64 $KH" LDFLAGS="-static"
st(){ cp "$1" $O/unstripped/$2; cp "$1" $O/bin/$2; strip --strip-all $O/bin/$2; }
# --- libs: zlib, xz(liblzma), lz4, zstd, lzo ---
tar xf /dl/zlib-1.3.1.tar.gz && (cd zlib-1.3.1 && ./configure --static --prefix=$P && make -j$J && make install) > $O/log/zlib.log 2>&1
tar xf /dl/xz-5.8.4.tar.gz && (cd xz-5.8.4 && ./configure --prefix=$P --disable-shared --enable-static --disable-xz --disable-xzdec --disable-lzmadec --disable-lzmainfo --disable-scripts --disable-doc --disable-nls && make -j$J && make install) > $O/log/xz.log 2>&1
tar xf /dl/lz4-1.10.0.tar.gz && (cd lz4-1.10.0 && make -j$J CC="$CC" CFLAGS="$CFLAGS" LDFLAGS="$LDFLAGS" lib lz4 && make -C lib install PREFIX=$P BUILD_SHARED=no && st programs/lz4 lz4cat64) > $O/log/lz4.log 2>&1
tar xf /dl/zstd-1.5.7.tar.gz && (cd zstd-1.5.7 && make -j$J -C lib libzstd.a CC="$CC" CFLAGS="$CFLAGS" && make -C lib install-static install-includes PREFIX=$P && make -j$J -C programs zstd CC="$CC" CFLAGS="$CFLAGS" LDFLAGS="$LDFLAGS" HAVE_THREAD=0 HAVE_ZLIB=0 HAVE_LZMA=0 HAVE_LZ4=0 ZSTD_LEGACY_SUPPORT=1 && st programs/zstd zstdcat64) > $O/log/zstd.log 2>&1
tar xf /dl/lzo-2.10.tar.gz && (cd lzo-2.10 && ./configure --prefix=$P --disable-shared && make -j$J && make install) > $O/log/lzo.log 2>&1
# --- lunzip 1.15 ---
tar xf /dl/lunzip-1.15.tar.gz && (cd lunzip-1.15 && ./configure CC="$CC" CFLAGS="$CFLAGS" LDFLAGS="$LDFLAGS" && make -j$J && st lunzip lunzip64) > $O/log/lunzip.log 2>&1
# --- unsquashfs: uppströmsbasens fork (src/SQUASHFS/squashfs-tools-4.4: -t probe + disk-map reader;
#     stock 4.7.2 lacks both, `unsquashfs_64 -t` printed help through a pager and hung the initramfs) ---
rm -rf sq44 && mkdir -p sq44/SQUASHFS && cp -a /src/SQUASHFS/squashfs-tools-4.4 sq44/SQUASHFS/ && (cd sq44 && patch -p1 < /patches/0015-unsquashfs-norr-musl-stdint.patch) && (cd sq44/SQUASHFS/squashfs-tools-4.4/squashfs-tools && make -j$J unsquashfs CC="$CC" EXTRA_CFLAGS="-I$P/include $KH -fcommon" EXTRA_LDFLAGS="-static -L$P/lib" GZIP_SUPPORT=1 XZ_SUPPORT=1 LZO_SUPPORT=1 LZ4_SUPPORT=1 ZSTD_SUPPORT=1 LZMA_XZ_SUPPORT=1 LZMA_LIBDIR=$P LZO_LIBDIR=$P LZ4_LIBDIR=$P ZSTD_LIBDIR=$P NORRZLIB=$P/lib/libz.a && st unsquashfs unsquashfs_64) > $O/log/squashfs.log 2>&1 || echo SQ_FAIL | tee $O/log/SQ_FAIL
# --- xzminidec64 (xz-embedded) ---
tar xf /dl/xz-embedded-v2024-12-30.tar.gz && (cd xz-embedded-2024-12-30/userspace && make xzminidec CC="$CC" CFLAGS="-Os" LDFLAGS="-static" && st xzminidec xzminidec64) > $O/log/xzminidec.log 2>&1
# --- norrchmod64 (uppströmsbasen) ---
$CC $CFLAGS /src/BUSYBOX/chmod/norrchmod.c -o norrchmod && st norrchmod norrchmod64
# --- norrtool_64: uppströmsbasen NorrTool/ + patches/norrtool/norrtool-0001-norrsticka-changes.patch ---
#     /out/kernel-uapi = Linux-uapi-headers (linux-libc-dev 6.12.94-1); utan dem: "norrdm.c: fatal error: linux/fs.h".
#     Referensbygge som ger exakt den skeppade binären (c7e8c5c2): recipes/norrtool/build_norrtool.sh.
rm -rf ntp && mkdir ntp && cp -a /src/NorrTool ntp/ && (cd ntp && patch -p1 --no-backup-if-mismatch < /patches/norrtool/norrtool-0001-norrsticka-changes.patch) && (cd ntp/NorrTool && $CC -Os -static -DNORR_X86_64 -D_FILE_OFFSET_BITS=64 $KH *.c BabyISO/*.c -IBabyISO -Wall -DBUILD_NORR_TOOL -o $B/norrtool_64) > $O/log/norrtool.log 2>&1 && st norrtool_64 norrtool_64
# --- busybox 1.38.0: full (busybox64), ash (64h), xzcat (xzcat64_musl) ---
NET='ARP ARPING BRCTL DNSD ETHER_WAKE FTPD FTPGET FTPPUT HOSTNAME DNSDOMAINNAME HTTPD IFCONFIG IFENSLAVE IFPLUGD IFUP IFDOWN INETD IP IPADDR IPLINK IPROUTE IPTUNNEL IPRULE IPNEIGH IPCALC NAMEIF NBDCLIENT NC NC_SERVER NC_EXTRA NETSTAT NSLOOKUP NTPD PING PING6 PSCAN ROUTE SLATTACH SSL_CLIENT TC TCPSVD UDPSVD TELNET TELNETD TFTP TFTPD TRACEROUTE TRACEROUTE6 TUNCTL UDHCPC UDHCPC6 UDHCPD DHCPRELAY DUMPLEASES VCONFIG WGET WHOIS ZCIP SENDMAIL POPMAILDIR REFORMIME MAKEMIME HOSTID SSL_CLIENT FEATURE_WGET_HTTPS FEATURE_WGET_OPENSSL UBIATTACH UBIDETACH UBIMKVOL UBIRMVOL UBIRSVOL UBIUPDATEVOL UBIRENAME NANDWRITE NANDDUMP FLASH_ERASEALL FLASH_LOCK FLASH_UNLOCK FLASHCP MTDINFO RDATE FAKEIDENTD LPD LPR LPQ FEATURE_MOUNT_CIFS FEATURE_MOUNT_NFS SYSLOGD LOGGER KLOGD FEATURE_SYSLOG DPKG DPKG_DEB FUSER'
bb(){ # $1=cfg $2=outname
  rm -rf bb && mkdir bb && tar xf /dl/busybox-1.38.0.tar.bz2 -C bb --strip-components=1 && cd bb && patch -p1 --no-backup-if-mismatch < /patches/0014-busybox-mount-no-nfs-resolve.patch > $O/log/bb_patch_$2.log
  cp $1 .config
  for n in $NET; do sed -i "s/^CONFIG_$n=.*/# CONFIG_$n is not set/" .config; done
  sed -i 's/^# CONFIG_STATIC is not set/CONFIG_STATIC=y/; s/^CONFIG_EXTRA_CFLAGS=.*/CONFIG_EXTRA_CFLAGS="-idirafter \/out\/kernel-uapi"/' .config
  [ "$3" = full ] && { sed -i 's/^# CONFIG_AR is not set/CONFIG_AR=y/; s/^# CONFIG_INOTIFYD is not set/CONFIG_INOTIFYD=y/' .config; }
  yes "" | make CC="$CC" HOSTCC=gcc oldconfig > /dev/null
  for n in $NET; do sed -i "s/^CONFIG_$n=.*/# CONFIG_$n is not set/" .config; done
  yes "" | make CC="$CC" HOSTCC=gcc oldconfig > /dev/null
  make -j$J CC="$CC" HOSTCC=gcc busybox > $O/log/bb_$2.log 2>&1 || { tail -40 $O/log/bb_$2.log; exit 3; }
  cp .config $O/cfg/busybox-1.38.0-$2.config; ./busybox --list > $O/cfg/applets-$2.txt 2>/dev/null || true
  cp busybox_unstripped $O/unstripped/$2; cp busybox $O/bin/$2; strip --strip-all $O/bin/$2; cd $B; }
bb /out/build-x86cpio/cfg/busybox-full-base.config busybox64 full
bb /src/BUSYBOX/x86_64_ash.config 64h
bb /src/BUSYBOX/x86_64_xzcat.config xzcat64_musl
# --- fuse 2.9.9 + norr_fuse_iso_64 ---
tar xf /dl/fuse-2.9.9.tar.gz && (cd fuse-2.9.9 && ./configure --prefix=$P --disable-shared --enable-static --disable-util --disable-example --disable-mtab CFLAGS="$CFLAGS -D_GNU_SOURCE" && make -j$J -C lib && make -C lib install && make -C include install) > $O/log/fuse.log 2>&1 \
 && $CC $CFLAGS -I$P/include -I$P/include/fuse /src/FUSEISO/norr_fuse_iso.c $P/lib/libfuse.a -lpthread -o norr_fuse_iso && st norr_fuse_iso norr_fuse_iso_64 || echo FUSE_FAIL | tee $O/log/FUSE_FAIL
# --- dmsetup 2.03.35 ---
tar xf /dl/LVM2.2.03.35.tgz && (export CC="$CC $KH"; cd LVM2.2.03.35 && ac_cv_header_libaio_h=no ./configure --enable-static_link --disable-selinux --disable-nls --disable-readline --disable-udev-systemd-background-jobs --disable-blkid_wiping --without-systemd-run --disable-systemd-journal --disable-app-machineid --disable-sd-notify CC="$CC" CFLAGS="-Os" LDFLAGS="-static" && make -j$J -C libdm && make -C libdm/dm-tools dmsetup.static && st libdm/dm-tools/dmsetup.static dmsetup64) > $O/log/lvm.log 2>&1 || echo DM_FAIL | tee $O/log/DM_FAIL
ls -la $O/bin; echo X86_TOOLS_DONE
