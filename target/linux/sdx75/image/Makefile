# SPDX-License-Identifier: GPL-2.0-only
include $(TOPDIR)/rules.mk
include $(INCLUDE_DIR)/image.mk

# Raw ARM64 Image with embedded initramfs only. Not an Android boot image.
# Do not attach the IDP reference DTB or a vendor 5.15 DTB to this image.
define Device/fibocom_fm190w-gl
  DEVICE_VENDOR := Fibocom
  DEVICE_MODEL := FM190W-GL
  DEVICE_VARIANT := MBB (development only)
  # Build a separate mainline DTB; never append it to the raw Image.
  DEVICE_DTS := qcom/sdx75-fibocom-fm190w-gl-mbb
  # Export labels for boot-time overlays on this board only.
  DEVICE_DTC_FLAGS := -@
  KERNEL := kernel-bin
  KERNEL_INITRAMFS := kernel-bin
  KERNEL_INITRAMFS_SUFFIX := -Image
  IMAGES :=
endef
TARGET_DEVICES += fibocom_fm190w-gl

$(eval $(call BuildImage))
