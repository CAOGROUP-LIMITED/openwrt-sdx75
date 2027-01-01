# FM190W-GL · 0.10.0-dev

Component source snapshot, not a complete OpenWrt build tree. The repository root version refers to the older board target. Stage names preserve relative source and test dependencies.

| Source | Scope |
| --- | --- |
| `stage49s`, `stage49t`, `stage49u`, `stage50c` | QRTR/QMI parsing, dual-stack policy, thermal and heartbeat checks, observation service and synthetic replay |
| `stage49w`, `stage50g` | Write budgets, sandboxed single-file application installation, rollback and interrupted-update tests |
| `stage49c`, `stage50i`, `stage50j/rpc` | LuCI profile editor, traffic and signal plots, rpcd status backend |
| `stage49h` through `stage49l`, `stage49r` | Rust channel, mapping, event and fallback models |
| `stage49f`, `stage49g`, `stage49q`, `stage50a` | Experimental dispatch, lease, DMA, IRQ and provider sources; no hardware enablement |

The C integration references external IPA API headers (including `linux/ipa_eth.h`) not distributed here. Host mocks are not kernel headers. The observer does not establish a data connection. The application manager uses an explicit digest allowlist, not package signature verification. Its fault feature is for tests only.

No vendor SDK, device data, complete board integration, image assembly, signing inputs or firmware are included. Component tests do not establish hardware boot, radio service, offload or recovery. Do not flash.

本目录只公开自研组件及测试。仓库根目录的版本号对应原有板级目标。本次不含厂商 SDK、新版完整 BSP 集成、镜像生成流程、签名材料或固件，不能直接复现完整固件。观察服务不拨号，硬件卸载未启用，仿真结果不代表实机可用。
