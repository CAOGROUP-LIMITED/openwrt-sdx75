# OpenWrt for Qualcomm SDX75

[简体中文](README.zh-CN.md) · [Source setup](docs/building.md) · [Roadmap](ROADMAP.md)

**[0.10.0-dev component sources](fm190/)** — Rust services, LuCI, application storage and experimental offload code. The complete firmware build is not included. The older board target below is separate.

**v0.2.4-dev — experimental source only. ARM64 initramfs and standalone DTB built. The Image reached procd in QEMU virt, not on FM190W-GL hardware. Do not flash.**

This independent CAO GROUP LIMITED project targets the application processor of the **Fibocom FM190W-GL MBB**. It adds an `sdx75/generic` target to OpenWrt 25.12.7 (Linux 6.12.122), rather than shipping a fork of the build system or replacing the modem firmware.

| Area | What the tree contains | What remains unverified |
| --- | --- | --- |
| [Board](docs/hardware.md) | ARM64 profile, serial console, separate device tree and a gzip initramfs seed | Bootloader handoff, RAM map and serial output |
| Storage and I/O | QPIC geometry checks, PCIe/QMP and USB descriptions | NAND protection, link training and Ethernet |
| [IPA/GSI 6.0](docs/ipa6.md) | Experimental Linux driver patches with a probe guard | Runtime probing, DMA isolation, interrupts and packet flow |

The RAM profile leaves the modem and IPA disabled. There is **no factory image, sysupgrade image or modem firmware**. Applying the patches is not evidence of working 5G connectivity.

Start with the [architecture](docs/architecture.md) and [validation instructions](docs/building.md). For review, include the exact source revision, patch number and first error. Remove identifiers and credentials from logs; do not attach device backups.

[GPL-2.0-only](LICENSE) for original contributions. See [source and license notes](NOTICE.md) for upstream material. This is not an official OpenWrt, Qualcomm or Fibocom release.
