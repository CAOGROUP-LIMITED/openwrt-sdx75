# Source setup and validation

This is an overlay, not a standalone build tree. Use a fresh OpenWrt **25.12.7** source tree. From this repository root, set `OW` to that directory. The following copies only the target and seed and refuses an existing target or configuration. It does not compile anything.

```sh
set -eu
: "${OW:?Set OW to a fresh OpenWrt source directory}"
test -f "$OW/include/target.mk"
test ! -e "$OW/target/linux/sdx75"
test ! -e "$OW/.config"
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

The seven patches applied in numeric order to the corresponding upstream source files. This is not a test of the full OpenWrt patch queue. Feed resolution, host tools, cross-toolchain, kernel configuration, DT compilation and linking have not been validated. The seed is not a lockfile. In particular, the Realtek firmware package needs a separate linux-firmware download. No boot or flashing procedure is supplied.
