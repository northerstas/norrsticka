# Building norr_x64 (unsigned) from this archive

Upstream: `upstream/edk2-edk2-stable201911.zip` (sha256 c6f691aa91afbaab811a369fe729f61d8e5b58bb5ad79a45446c9ee849c1a60b), the GitHub tag zip for edk2-stable201911.

    unzip -q upstream/edk2-edk2-stable201911.zip
    cd edk2-edk2-stable201911
    patch -p1 --no-backup-if-mismatch --binary < ../patches/edk2-stable201911/0001-basetools-python3-and-gcc-compat.patch
    patch -p1 --no-backup-if-mismatch --binary < ../patches/edk2-stable201911/0002-norr-application-and-dsc.patch

The DSC already contains `GCC:*_*_*_CC_FLAGS = -ffile-prefix-map=$(WORKSPACE)/=` so `__FILE__` is relative. Build only the Norr application, for example:

    make -C BaseTools
    . ./edksetup.sh
    build -p MdeModulePkg/MdeModulePkg.dsc -a X64 -b RELEASE -t GCC48 -m MdeModulePkg/Application/Norr/Norr.inf

The raw EFI may still contain a CodeView path from GenFw; replace that with the file name `Norr.dll` before adding SBAT, as in the shipped `norr_x64`. No signing is described here.
