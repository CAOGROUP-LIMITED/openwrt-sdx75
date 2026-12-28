# Overlay map

`target/linux/sdx75/Makefile` selects ARM64 and Linux 6.12. `generic/target.mk` names the subtarget; `image/Makefile` declares a raw kernel with an embedded initramfs and separate DTB. No flash image recipe is defined.

The board DTS includes upstream SDX75 and PMIC descriptions plus local QPIC, I/O and modem fragments. Board enablement and driver compilation are independent: selecting a kernel package cannot turn on a disabled device-tree node.

| Patch | Purpose |
| --- | --- |
| 100 | Board-specific NAND checks before MTD registration |
| 110 | PCIe controller match and QMP PHY configuration |
| 120 | IPA/GSI v6 tables, endpoints and guarded probe |
| 130 | Register banks, interrupt handling and DMA fields |
| 140 | Loader-state checks, interconnect paths and QMI setup |
| 150 | DMA bounds, microcontroller handshake and MAP framing |
| 160 | Interrupt teardown, QMI service lifecycle and binding changes |

Keep numeric order. Some changes touch shared Linux paths: earlier IPA platforms need regression testing too.
