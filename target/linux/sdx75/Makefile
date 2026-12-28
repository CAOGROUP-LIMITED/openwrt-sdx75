# SPDX-License-Identifier: GPL-2.0-only
include $(TOPDIR)/rules.mk

ARCH:=aarch64
BOARD:=sdx75
BOARDNAME:=Qualcomm SDX75 (Pinnacles)
# Keep the vendor-compatible package ISA; A55 can run A53 code.
CPU_TYPE:=cortex-a53
# Expose the PCIe NIC and DWC3 packages without enabling board nodes.
FEATURES:=ramdisk fpu pci usb usbgadget
SUBTARGETS:=generic
KERNEL_PATCHVER:=6.12
KERNELNAME:=Image

include $(INCLUDE_DIR)/target.mk

$(eval $(call BuildTarget))
