# IPA/GSI 6.0 review guide

The candidate implementation extends `drivers/net/ipa` rather than importing a downstream driver. It separates GSI channel management from IPA endpoint configuration. Review the v6 register tables, interrupt bank selection and endpoint-to-channel mappings together.

Three independent gates remain: the RAM kernel configuration excludes `QCOM_IPA`, the board marks IPA and MPSS disabled, and `ipa_main.c` returns `-EOPNOTSUPP` for v6. A RAM build alone would not compile-test this driver.

The independent build produced 47 AArch64 objects. This does not demonstrate runtime operation. To repeat the object-only test, use a separate source tree with `CONFIG_QCOM_IPA=y` in `env/kernel-config`. Check the resolved kernel configuration before inspecting `drivers/net/ipa/built-in.a`. Do not change the device tree or probe guard for this test.

Before any runtime work, validate the AP DMA window, fixed mappings and microcontroller context separately. QMI success does not confirm microcontroller readiness. Exercise service replacement, restart, interrupt teardown and malformed MAP frames before evaluating data traffic.
