//! 蓝牙设备模块 —— 基于 WinRT Windows.Devices.Bluetooth / Windows.Devices.Enumeration
//!
//! 本模块（M3）实现已配对蓝牙设备的枚举（FR-2.2）、电量（FR-2.3）
//! 与连接/断开接口（FR-2.4）。蓝牙无线电开关（FR-2.1）由 radio.rs
//! 的 get_bluetooth_state / set_bluetooth_state 承担，本模块不涉及。
//! WinRT 异步 API 统一用 IAsyncOperation::join() 阻塞等待，风格对齐 radio.rs。
//!
//! 注意：本模块所有枚举与查询均为只读操作，不会改变设备的
//! 配对 / 连接状态；connect_device / disconnect_device 受 WinRT API
//! 能力限制，仅返回明确的引导信息（见其实现处的结论说明）。

use std::error::Error;
use std::fmt;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::DeviceInformation;

/// 已配对蓝牙设备信息摘要：ID、名称、连接状态、电量
pub struct BtDevice {
    /// DeviceInformation::Id，用于精确匹配设备（Display 不展示）
    pub id: String,
    /// 设备名称（如 "小米无线鼠标"）
    pub name: String,
    /// 当前是否已连接到本机
    pub connected: bool,
    /// 电量百分比，None = 设备不支持电量上报
    pub battery: Option<u8>,
}

impl fmt::Display for BtDevice {
    /// 格式化输出：名称、类型中文名、连接状态中文名、电量，风格对齐 radio.rs
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:<28} [蓝牙] {}  {}",
            self.name,
            connection_name(self.connected),
            battery_text(self.battery)
        )
    }
}

/// 连接状态 → 中文展示名
fn connection_name(connected: bool) -> &'static str {
    if connected {
        "已连接"
    } else {
        "未连接"
    }
}

/// 电量 → 展示文本：Some(p) = "电量 p%"，None = "电量 --"
fn battery_text(battery: Option<u8>) -> String {
    match battery {
        Some(percent) => format!("电量 {percent}%"),
        None => "电量 --".to_string(),
    }
}

/// 判断设备是否匹配给定的 ID 或名称（均为大小写不敏感）。
/// 输入为空串时恒返回 false，避免误匹配任意设备。
fn matches_device(device: &BtDevice, id_or_name: &str) -> bool {
    if id_or_name.is_empty() {
        return false;
    }
    let key = id_or_name.to_lowercase();
    device.name.to_lowercase() == key || device.id.to_lowercase() == key
}

/// 枚举本机所有【已配对】的经典蓝牙设备，并读取连接状态与电量（FR-2.2 + FR-2.3）
pub fn list_paired_devices() -> Result<Vec<BtDevice>, Box<dyn Error>> {
    // 构造"已配对设备"的 AQS 选择器，再用 DeviceInformation.FindAllAsync 枚举
    let selector = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    let collection = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.join()?;
    let count = collection.Size()? as usize;
    let mut devices = Vec::with_capacity(count);
    for i in 0..count {
        let info = collection.GetAt(i as u32)?;
        let id = info.Id()?.to_string_lossy();
        let name = info.Name()?.to_string_lossy();

        // 连接状态需要拿到 BluetoothDevice 对象后读取 ConnectionStatus；
        // 个别设备可能 FromIdAsync 失败，此时降级为"未连接"而不是让整个枚举失败
        let connected = match BluetoothDevice::FromIdAsync(&info.Id()?)?.join() {
            Ok(device) => device.ConnectionStatus()? == BluetoothConnectionStatus::Connected,
            Err(_) => false,
        };

        devices.push(BtDevice {
            id,
            name,
            connected,
            battery: read_battery(),
        });
    }
    Ok(devices)
}

/// 读取蓝牙设备电量百分比（FR-2.3）。
///
/// 设计文档 v0.5 §2.1 规划使用 BluetoothDevice::GetBatteryAsync()，
/// 但经在本地 registry 源码（windows-0.101.0 全量源码）检索确认，
/// 该 API 在本版本绑定中【不存在】（"GetBattery" 全量仅命中
/// Gaming / Spatial / Xbox 等无关命名空间），属于绑定元数据版本差异，
/// 无法在 windows crate 0.101.0 下调用。
///
/// 备选方案（本次均未采用，理由如下）：
/// 1. 经 GATT 电池服务（0x180F）读取 —— 需要与设备建立 GATT 连接，
///    对未连接设备会触发连接，存在改变设备状态的风险，且经典蓝牙
///    音频设备多不支持，不符合本模块"只读"约定；
/// 2. Win32 PnP 的 DEVPKEY_Bluetooth_Battery —— 需要额外引入
///    Win32 设备安装特性并手写 setupapi 遍历，超出 M3 范围，
///    留作后续里程碑升级。
///
/// 因此本版本电量恒为 None（Display 显示"电量 --"），
/// 返回 None 属预期行为，不算错误；接口保留 Option<u8>，
/// 待升级 windows 绑定或接入上述方案后启用。
fn read_battery() -> Option<u8> {
    None
}

/// 按 ID 或名称查找已配对设备；找不到返回 Err
fn find_device(id_or_name: &str) -> Result<BtDevice, Box<dyn Error>> {
    let devices = list_paired_devices()?;
    devices
        .into_iter()
        .find(|d| matches_device(d, id_or_name))
        .map_or_else(
            || Err(format!("未找到已配对设备：{id_or_name}").into()),
            Ok,
        )
}

/// 连接已配对蓝牙设备（FR-2.4）。
///
/// API 探索结论（基于 windows-0.101.0 registry 源码核对）：
/// WinRT 中【不存在】"连接已配对经典蓝牙设备"的公开 API ——
/// - DeviceInformation::PairAsync 用于发起【配对】，不是连接；
/// - DeviceInformation::UnpairAsync 会【删除配对】，若用作"断开"
///   将破坏配对关系，不可取；
/// - 仅 BLE 设备可经 BluetoothLEDevice 建立连接，对经典蓝牙设备无效。
///
/// 因此按设计文档 §2.1 的降级预案，本函数先确认目标设备存在，
/// 然后返回明确错误，引导用户在系统设置中操作（该降级方案
/// 记入回归测试文档已知限制）。
#[allow(dead_code)] // M3 仅实现不调用，由主流程统一接入
pub fn connect_device(id_or_name: &str) -> Result<(), Box<dyn Error>> {
    let device = find_device(id_or_name)?;
    if device.connected {
        return Ok(()); // 已连接，无需重复操作
    }
    Err(format!(
        "暂不支持程序内连接蓝牙设备，请在 Windows 系统设置（蓝牙和其他设备）中连接“{}”",
        device.name
    )
    .into())
}

/// 断开已配对蓝牙设备（FR-2.4）。降级决策与 connect_device 相同：
/// UnpairAsync 会删除配对关系，不能当作"断开"使用，
/// 故返回明确错误引导用户在系统设置中操作。
#[allow(dead_code)] // M3 仅实现不调用，由主流程统一接入
pub fn disconnect_device(id_or_name: &str) -> Result<(), Box<dyn Error>> {
    let _ = find_device(id_or_name)?;
    Err(
        "暂不支持程序内断开蓝牙设备，请在 Windows 系统设置（蓝牙和其他设备）中断开"
            .to_string()
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------- 纯逻辑单元测试 ----------

    fn sample_device(connected: bool, battery: Option<u8>) -> BtDevice {
        BtDevice {
            id: "BTHENUM\\DEV_123456".to_string(),
            name: "测试耳机".to_string(),
            connected,
            battery,
        }
    }

    #[test]
    fn test_battery_text() {
        assert_eq!(battery_text(Some(85)), "电量 85%");
        assert_eq!(battery_text(Some(0)), "电量 0%");
        assert_eq!(battery_text(Some(100)), "电量 100%");
        assert_eq!(battery_text(None), "电量 --");
    }

    #[test]
    fn test_connection_name() {
        assert_eq!(connection_name(true), "已连接");
        assert_eq!(connection_name(false), "未连接");
    }

    #[test]
    fn test_bt_device_display_connected_with_battery() {
        let text = sample_device(true, Some(85)).to_string();
        assert!(text.contains("测试耳机"), "应包含设备名：{text}");
        assert!(text.contains("[蓝牙]"), "应包含类型名：{text}");
        assert!(text.contains("已连接"), "应包含连接状态：{text}");
        assert!(text.contains("电量 85%"), "应包含电量：{text}");
    }

    #[test]
    fn test_bt_device_display_disconnected_no_battery() {
        let text = sample_device(false, None).to_string();
        assert!(text.contains("未连接"));
        assert!(text.contains("电量 --"));
    }

    #[test]
    fn test_matches_device_by_name_case_insensitive() {
        let device = sample_device(false, None);
        assert!(matches_device(&device, "测试耳机"));
        assert!(matches_device(&device, "测试耳机"));
    }

    #[test]
    fn test_matches_device_by_id_case_insensitive() {
        let device = sample_device(false, None);
        assert!(matches_device(&device, "BTHENUM\\DEV_123456"));
        assert!(matches_device(&device, "bthenum\\dev_123456"));
    }

    #[test]
    fn test_matches_device_rejects_empty_and_mismatch() {
        let device = sample_device(false, None);
        // 空串恒不匹配，避免误匹配任意设备
        assert!(!matches_device(&device, ""));
        assert!(!matches_device(&device, "不存在的设备"));
    }

    #[test]
    fn test_matches_device_requires_exact_name() {
        // 名称匹配要求精确相等（忽略大小写），不做子串模糊匹配
        let device = sample_device(false, None);
        assert!(!matches_device(&device, "测试"));
        assert!(!matches_device(&device, "测试耳机 "));
    }

    // ---------- 真实枚举测试（只读，不改变任何状态） ----------

    // 依赖硬件：CI 虚拟机没有蓝牙适配器/已配对设备，默认跳过。
    // 本地验证：cargo test -- --ignored
    // 注意：仅枚举已配对设备并读取名称/状态/电量，【严禁】在此处
    // 调用 radio.rs 的 set_bluetooth_state 或任何配对/断开操作。
    #[test]
    #[ignore = "依赖本机蓝牙硬件，CI 环境无蓝牙设备"]
    fn test_real_enumeration() {
        let devices = list_paired_devices().expect("枚举本机已配对蓝牙设备失败");
        println!("本机已配对蓝牙设备（共 {} 个）：", devices.len());
        for device in &devices {
            println!("  - {device}");
        }
    }
}
