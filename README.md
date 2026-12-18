# rust-EFI Loader

Quick and simple bootloader written in Rust.

## Design

- **Two mutually exclusive modes by default:** when `menu is true`, the `refi:` prompt is disabled unless `keepcli is true`.
- **No defaults, no timers:** `refiloader` never boots an entry automatically.
- **LILO-inspired vertical menu:** rendered on the right half of the UEFI text console with yellow block borders (`█`) and a configurable interior background color (`red` by default).
- **Readable configuration syntax:** plain `<key> is <value>` directives shared between global settings and boot entries.
- **Flexible binary path:** works as `\EFI\BOOT\BOOTX64.EFI` (fallback/removable media) or under any custom path registered via `efibootmgr`, displaying the active `.efi` path at the bottom of the screen.

## Configuration

Assuming the EFI System Partition (ESP) is mounted at `/boot`, UEFI sees `/boot` as `\`:

### Global config (`/boot/refi/rload.conf`)

```ini
menu is true
keepcli is false
menucolor is red
load /refi/menu is true
load mycustomconfigofmenu.conf is false
```

| Directive | Values | Notes |
| --- | --- | --- |
| `menu is <val>` | `true` \| `false` | Enables or disables the `M` menu shortcut. |
| `keepcli is <val>` | `true` \| `false` | Keeps the `refi:` prompt active even when `menu is true`. |
| `menucolor is <color>` | `red` (default), `black`, `blue`, `green`, `cyan`, `magenta`, `brown`, `lightgray` | Sets the menu interior background color. |
| `load <path> is <val>` | `true` \| `false` | Enables or ignores an entry directory or `.conf` file. Relative paths resolve under `\refi\`. |

### Boot entries (`/boot/refi/menu/<name>.conf`)

```ini
title is Arch Linux
kernel is /vmlinuz-linux
initrd is /initramfs-linux.img
cmdline is root=UUID=0000-0000 rw
```

## Build, Run & Install. (QEMU + OVMF)

```sh
rustup target add x86_64-unknown-uefi
cargo fmt
cargo build --release
sudo chmod +x refiinstall
sudo ./refiinstall
```

The compiled UEFI binary is placed at `target/x86_64-unknown-uefi/release/refiloader.efi`. With `.cargo/config.toml` pointing `runner` to `./run-qemu.sh`, `cargo run --release` launches it directly in QEMU.

## Status (`0.1.2.1`)

- [x] UEFI text console UI, firmware header, and active `.efi` footer path
- [x] `rload.conf` and `menu/*.conf` parser (`<key> is <value>`)
- [x] Interactive `refi:` prompt (`list` and entry lookup by name)
- [x] Configurable vertical menu (`M`, `Up`/`Down`, `Enter`, `Esc`)
- [x] Linux EFI stub handoff (`kernel`, `initrd`, `cmdline`)
- [x] Own interactive editor to edit `menu/*.conf` files.
- [x] Installer that installs the .efi onto your ESP partition.

## License

    This program is free software; you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation; either version 2 of the License, or
    (at your option) any later version.

    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License along
    with this program; if not, write to the Free Software Foundation, Inc.,
    51 Franklin Street, Fifth Floor, Boston, MA 02110-1301 USA.
    
