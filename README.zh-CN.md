# Qualcomm SDX75 的 OpenWrt 移植

[English](README.md) · [源码准备](docs/building.md) · [开发路线](ROADMAP.md)

**[0.10.0-dev 组件源码](fm190/)**：新增 Rust 服务、LuCI、应用存储及实验卸载代码。未提供完整固件构建环境。下述旧版板级目标独立保留。

**v0.2.4-dev 已编译 ARM64 RAM 镜像和独立 DTB，仅发布源码。镜像已在 QEMU virt 中启动至 procd，尚未在 FM190W-GL 实机验证。请勿刷写。**

CAO GROUP LIMITED 的独立移植项目，首个目标是广和通 FM190W-GL MBB 的应用处理器。基线为 OpenWrt 25.12.7 和 Linux 6.12.122。仓库只提供增量 Target、OpenWrt 模块依赖补丁、内核补丁和配置，不替换基带系统。

- [板级支持](docs/hardware.md)：ARM64、串口、独立 DTB、内置 gzip initramfs。内存布局和启动交接尚待验证。
- [外设设计](docs/architecture.md)：QPIC 几何参数检查与 MTD 只读限制、PCIe/QMP 和 USB 描述。外设默认关闭，不代表网卡已可用。
- [IPA/GSI 6.0](docs/ipa6.md)：实验性 Linux 驱动补丁。RAM 配置关闭 IPA，设备树禁用 IPA 和 MPSS，驱动保留拒绝探测的保护。

不提供刷机包、升级镜像、基带固件或校准数据。补丁可以应用，不等于能启动或能连接 5G。反馈问题时请注明源码版本、补丁编号及第一条错误；不要上传设备标识、凭据或备份。

原创部分采用 [GPL-2.0-only](LICENSE)，上游材料见[来源说明](NOTICE.md)。本项目并非 OpenWrt、Qualcomm 或广和通官方发行版。
