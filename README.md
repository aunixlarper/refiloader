# refiloader

```text
refiloader
Version 0.1.0

BIOS Version: EDK II (rev 0x10000)

Press M to show a menu if it is configured.
If it is not configured, please type the name of your
entry that you configured on /boot/refi/menu/nameofentry.conf
on the command line. You can list entries with list command.

refi:                                     ██ refiloader ████████████████████
                                          █ Select entry (Up/Down/Enter)   █
                                          █ Fedora Linux [fedora]          █
                                          █ NixOS [nix]                    █
                                          ██████████████████████████████████

\EFI\BOOT\BOOTX64.EFI
```

Minimal `#![no_std]` UEFI bootloader written in Rust (`edition = "2024"`), built directly for `x86_64-unknown-uefi` with no default boot entry and no hidden timeout.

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
| `menu is <bool>` | `true` \| `false` | Enables or disables the `M` menu shortcut. |
| `keepcli is <bool>` | `true` \| `false` | Keeps the `refi:` prompt active even when `menu is true`. |
| `menucolor is <color>` | `red` (default), `black`, `blue`, `green`, `cyan`, `magenta`, `brown`, `lightgray` | Sets the menu interior background color. |
| `load <path> is <bool>` | `true` \| `false` | Enables or ignores an entry directory or `.conf` file. Relative paths resolve under `\refi\`. |

### Boot entries (`/boot/refi/menu/<name>.conf`)

```ini
title is Altus Linux
kernel is /vmlinuz-linux
initrd is /initramfs-linux.img
cmdline is root=UUID=0000-0000 rw
```

## Build & Run (QEMU + OVMF)

```sh
rustup target add x86_64-unknown-uefi
cargo fmt
cargo build --release
```

The compiled UEFI binary is placed at `target/x86_64-unknown-uefi/release/refiloader.efi`. With `.cargo/config.toml` pointing `runner` to `./run-qemu.sh`, `cargo run --release` launches it directly in QEMU.

## Status (`0.1.0`)

- [x] UEFI text console UI, firmware header, and active `.efi` footer path
- [x] `rload.conf` and `menu/*.conf` parser (`<key> is <value>`)
- [x] Interactive `refi:` prompt (`list` and entry lookup by name)
- [x] Configurable vertical menu (`M`, `Up`/`Down`, `Enter`, `Esc`)
- [ ] Linux EFI stub handoff (`kernel`, `initrd`, `cmdline`)
