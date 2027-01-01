# Changelog

## 0.2.4-dev (unreleased)

Export board DT symbols, label reserved memory and use the firmware SCM path without a fixed IRQ. Both synthetic SCM overlay tests passed; the 30 fixed no-map ranges, RAM Image and package manifest are unchanged. No hardware or firmware overlay test.

## 0.2.3-dev (unreleased)

Exclude Qualcomm NAND, MTD root-device auto-selection, UBI and UBIFS from the RAM-only kernel. Rebuild matching kernel modules; do not reuse earlier kmod packages. Keep the QPIC patch for later storage experiments.

## 0.2.2-dev (unreleased)

Restore the FM190W-GL factory `removes_carveout_region` flag in `/reserved-memory` for the ABL RAM handoff. No change to fixed ranges or peripheral enablement. Not boot-tested.

## 0.2.1-dev (unreleased)

Built the first ARM64 gzip initramfs (99 packages) and separate DTB. No hardware boot or binary release.

Use signed release userspace APK feeds without the nonexistent SDX75 feed.

## 0.2.0-dev (unreleased)

Include kmod-wireguard and wireguard-tools. No keys, peers or tunnel interfaces are provisioned.

## 0.1.4-dev (unreleased)

Describe PMG1110 and SDX75 peripherals; remove the unverified PM8550B fallback. Retain the factory /memory fixup path.

## 0.1.3-dev (unreleased)

Enable the QMP parent for the SDX75 PCIe and USB PHY drivers. Keep unrelated QMP variants disabled.

## 0.1.2-dev (unreleased)

Include the OpenWrt dependency patch for SDX75 DWC3 Qualcomm and QRTR SMD modules. Apply it before copying the target.

## 0.1.1-dev (unreleased)

Select standard kmod-r8125 for the board NIC. Drop explicit r8169 firmware and Realtek PHY package requests. No hardware validation yet.

## 0.1.0-dev

Initial source preview: SDX75 target, FM190W-GL MBB board files, RAM seed and seven kernel patches. Static checks only. No firmware artifacts.
