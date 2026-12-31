# Board scope

Only the FM190W-GL **MBB** board description is targeted. Do not assume that an M.2 variant shares the same routing or power rails. The `cortex-a53` package selection is a compatibility baseline, not a CPU identification result.

The DTS selects UART1 as `serial0` at 115200 8N1. The intended boot path relies on the existing bootloader to supply RAM banks. Validate those banks and reserved ranges before attempting a RAM handoff.

The QPIC node is disabled. The RAM kernel also excludes the Qualcomm NAND driver, MTD root-device auto-selection, UBI and UBIFS. This prevents both explicit `ubi.mtd=` attachment and automatic UBI scanning by this kernel; it does not control bootloader behavior. For future storage-enabled builds, patch 100 checks for 1 GiB NAND, 4096-byte pages, 256 KiB erase blocks and 512-byte ECC steps with strength 4 or 8. It clears MTD write permission before registration. This software check is not physical write protection.

PCIe RC0 is described as single-lane Gen2. Confirm clocks, reset timing, supplies and IOMMU assignments before enabling it. The seed selects the standard `kmod-r8125` module, not its RSS variant or the in-tree `r8169`. The OpenWrt 25.12.7 recipe uses driver 9.016.01. Enumeration, binding and throughput remain untested on this port.
