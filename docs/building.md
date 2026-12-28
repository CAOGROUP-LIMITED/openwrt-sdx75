# Source setup and validation

This is an overlay, not a standalone build tree. Use a fresh OpenWrt **25.12.7** source tree. From this repository root, set `OW` to that directory. The following applies the OpenWrt package dependency patch, copies the target and seed and refuses an existing target or configuration. It does not compile anything.

```sh
set -eu
: "${OW:?Set OW to a fresh OpenWrt source directory}"
test -f "$OW/include/target.mk"
test ! -e "$OW/target/linux/sdx75"
test ! -e "$OW/.config"
git -C "$OW" apply --check "$PWD/patches/openwrt/001-sdx75-module-dependencies.patch"
git -C "$OW" apply "$PWD/patches/openwrt/001-sdx75-module-dependencies.patch"
cp -R target/linux/sdx75 "$OW/target/linux/"
cp configs/fm190w-mbb.seed "$OW/.config"
```

For an independent source check, set `LINUX` to a disposable, pristine Linux **6.12.122** tree. This modifies that copy only. Do not pre-apply these patches inside an OpenWrt build directory.

```sh
set -eu
: "${LINUX:?Set LINUX to a disposable Linux source tree}"
test -f "$LINUX/drivers/net/ipa/ipa_main.c"
for patch in "$PWD"/target/linux/sdx75/patches-6.12/*.patch; do
    git -C "$LINUX" apply --whitespace=error "$patch"
done
```

The eight Linux patches applied in numeric order to the corresponding upstream source files. The OpenWrt build also completed kernel preparation, cross-compilation, DTB compilation and initramfs linking. After changes to package selection, resolve any new kernel options with ARM64 olddefconfig using the OpenWrt cross-toolchain before resuming target/linux/compile. Verify that QCOM_IPA stays off and both QMP PHYs remain enabled. The first RAM build contained 99 packages including WireGuard and r8125. Only signed userspace feeds are configured; kernel modules must match this custom build. The seed is not a lockfile. The standard r8125 recipe requires its own source archive; the seed no longer requests r8169-firmware. The regular r8125 9.016.01 driver defaults to ENABLE_USE_FIRMWARE_FILE=n and uses built-in MCU code. No boot or flashing procedure is supplied.

## Board binding checks

Patch 170 carries downstream binding updates for the FM190W-GL project ID, PMG1110, BAM, NAND and a disabled-only PMX75 repeater. The latter has no validated driver; never substitute the IDP PMIC. A downstream schema match does not establish hardware support. Compare against SDX75 IDP using the same tree and dt-schema version.

The factory ABL uses `/memory` with a zero-size placeholder, which violates the standard root node naming rule. Preserve this exact path until bootloader fixup is verified. Do not boot with zero-length RAM, copy a live memory map into the source, or rename the node solely to suppress diagnostics. Check the actual handoff for valid banks and reserved regions first.
