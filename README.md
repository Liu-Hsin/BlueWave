# BlueWave（蓝波）

> 📶 Windows 无线速控托盘 —— WiFi / 蓝牙一键开关与速连。Rust 打造。

## 它是什么

Win11 的 WiFi / 蓝牙设置藏得深、响应慢。BlueWave 常驻托盘，点击即弹出轻量面板：

- **WiFi**：一键开关、热点列表（信号/加密状态）、一键连接
- **蓝牙**：一键开关、已配对设备列表、耳机/鼠标电量显示、一键连接

目标：把高频无线操作从"点三层菜单"变成"一次点击"。

## 当前状态

🚧 **M1 已完成**：命令行版 WiFi 扫描（wlanapi），里程碑规划见 [docs/需求文档.md](docs/需求文档.md)。

```text
cargo run   # 运行命令行 WiFi 扫描（M1）
```

> 注：Windows 10/11 对 WiFi 扫描信息有定位隐私限制——若列表为空，请在系统设置中开启定位服务，或以管理员身份运行。

## 构建

- 工具链：Rust stable-x86_64-pc-windows-gnu
- 依赖编译器：GNU gcc（WinLibs），无需 Visual Studio

## 技术栈

Rust · eframe/egui（M4 起）· tray-icon · windows crate（wlanapi + WinRT Bluetooth/Radios）

## 许可证

MIT（规划中）
