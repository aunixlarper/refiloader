#!/usr/bin/env sh
set -eu
mkdir -p esp/EFI/BOOT esp/refi/menu
cp "$1" esp/EFI/BOOT/BOOTX64.EFI
exec qemu-system-x86_64 \
  -machine q35 \
  -m 256M \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.4m.fd \
  -drive format=raw,file=fat:rw:esp
