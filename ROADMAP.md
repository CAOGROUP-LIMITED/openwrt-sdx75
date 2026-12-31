# Roadmap

These are proposed milestones, not supported features or release dates.

- [x] 0.1.0-dev: publish the source overlay for review.
- [x] 0.2: resolve dependencies, build the kernel and DTB, and compile-check IPA separately.
- [ ] 0.3: verify RAM-only startup and console output.
- [ ] 0.4: validate PCIe, USB and Ethernet independently.
- [ ] 0.5: test modem control and the data path.
- [ ] 0.6: develop a Rust management service and LuCI integration.
- [ ] 1.0: document repeatable hardware tests and recovery before a stable release.

## 2027-01-01 — Step 11.20: first QEMU system boot (0.2.3-dev)

- Restored the board RAM handoff flag and excluded Qualcomm NAND, automatic MTD root selection, UBI and UBIFS from the RAM kernel. Verified the 16,306,184-byte Image, separate 33,753-byte DTB and 99-package manifest. All 41 kmod packages target the rebuilt kernel ABI.
- The unmodified Image ran on QEMU 10.0.13 `virt` (Cortex-A53, GICv3, 512 MiB, no disk or NIC). With representative factory storage arguments, kernel logs showed `/init`, preinit, procd's ubus and init stages, WireGuard loading and module loading completion.
- QEMU supplied its own DTB. Console setup failed; no interactive login, SDX75 hardware, network or recovery test is claimed. A missing init path caused a VFS panic with UBI arguments or a wait for a missing block device with `rootwait`.

**Resume after step 11.20:** Verify physical console access, supported boot and recovery paths, and firmware memory placement before any device test. No flashable release.

## 2026-12-28 — Step 10.16 complete; paused before step 11

**Decision:** Keep OpenWrt 25.12.7 / Linux 6.12.122 for FM190W-GL MBB bring-up. [Source checkpoint](https://github.com/CAOGROUP-LIMITED/openwrt-sdx75/commit/fed9a458172906c79c9beea29f44d69040a683db) (`0.2.1-dev`).

- Built a 16,635,912-byte ARM64 Image with embedded gzip initramfs and a separate 33,717-byte DTB. Verified the embedded archive and 99-package manifest, including r8125 and WireGuard. No flashable image or hardware boot test.
- IPA was compile-checked separately (47 AArch64 objects). The RAM kernel excludes IPA. Keep the probe guard and disabled peripherals in place.

### Snapshot comparison

[OpenWrt main at 00b7606](https://github.com/openwrt/openwrt/blob/00b7606518cb73f4d8a68eec047efce71434f0d8/target/linux/generic/kernel-6.18) pinned Linux 6.18.68. We verified the source archive hash and applied the patches in order to the relevant upstream files in a disposable tree. This was not a Snapshot build or hardware test.

| Patches | Finding |
| --- | --- |
| 100 | Retain board-specific NAND geometry checks and read-only protection. |
| 110 | Retain SDX75 PCIe RC0 and QMP PCIe PHY support. |
| 120–160 | Retain IPA 6.0 work. The [upstream IPA version list](https://github.com/gregkh/linux/blob/v6.18.68/drivers/net/ipa/ipa_version.h) ends at 5.5. |
| 170 | Rebase if migrating. Drop redundant SDX75 NAND and BAM DMA coherency binding changes, but retain board, PMG1110 and PMX75 requirements. Reconcile the [upstream QPIC nodes](https://github.com/gregkh/linux/blob/v6.18.68/arch/arm64/boot/dts/qcom/sdx75.dtsi) with the board overlay. |

Patches 100–160 applied in sequence; 170 conflicted. None of the eight can be dropped in full. Revisit migration when upstream gains SDX75 PCIe or IPA 6.0 support.

**Resume at step 11:** Review bootloader handoff, `/memory` fixup, reserved ranges and recovery options before any RAM-only console test. No device boot or flash operation has been performed.
