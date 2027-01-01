//! 无线电开关模块 —— 基于 WinRT Windows.Devices.Radios
//!
//! 本里程碑（M2）只做 WiFi 侧的实际调用；蓝牙的接口已预留，
//! 将在 M3 启用。WinRT 异步 API 统一用 IAsyncOperation::join()
//! 阻塞等待（不需要引入 futures crate）。
//!
//! 注意：set_wifi_state / set_bluetooth_state 只提供实现，
//! 任何测试与验证代码都【严禁】调用它们，避免改变用户机器的
//! 真实 WiFi / 蓝牙状态。

use std::error::Error;
use std::fmt;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};

/// 无线电信息摘要：类型、当前状态、设备名称
pub struct RadioInfo {
    /// 无线电类型（WiFi / 蓝牙 / 移动宽带等）
    pub kind: RadioKind,
    /// 当前开关状态
    pub state: RadioState,
    /// 设备名称（如 "Intel(R) Wi-Fi 6 AX201"）
    pub name: String,
}

impl fmt::Display for RadioInfo {
    /// 格式化输出：设备名、类型中文名、状态中文名，风格对齐 wifi.rs
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:<28} [{}] {}",
            self.name,
            kind_name(self.kind),
            state_name(self.state)
        )
    }
}

/// RadioKind → 中文展示名
fn kind_name(kind: RadioKind) -> &'static str {
    match kind {
        RadioKind::WiFi => "WiFi",
        RadioKind::Bluetooth => "蓝牙",
        RadioKind::MobileBroadband => "移动宽带",
        RadioKind::FM => "FM 收音机",
        _ => "其他",
    }
}

/// RadioState → 中文展示名
fn state_name(state: RadioState) -> &'static str {
    match state {
        RadioState::On => "开启",
        RadioState::Off => "关闭",
        RadioState::Disabled => "已禁用",
        _ => "未知",
    }
}

/// RadioState → bool：仅 On 视为开启，Off / Disabled / Unknown 均视为关闭
fn state_to_bool(state: RadioState) -> bool {
    state == RadioState::On
}

/// bool → RadioState：true = On，false = Off（Disabled 由系统自行处理）
fn bool_to_state(enabled: bool) -> RadioState {
    if enabled {
        RadioState::On
    } else {
        RadioState::Off
    }
}

/// 枚举本机所有无线电设备（WiFi / 蓝牙 / 移动宽带等）
pub fn list_radios() -> Result<Vec<RadioInfo>, Box<dyn Error>> {
    // GetRadiosAsync 返回 IAsyncOperation<IVectorView<Radio>>，join() 阻塞等待
    let view = Radio::GetRadiosAsync()?.join()?;
    let count = view.Size()? as usize;
    let mut radios = Vec::with_capacity(count);
    for i in 0..count {
        let radio = view.GetAt(i as u32)?;
        radios.push(RadioInfo {
            kind: radio.Kind()?,
            state: radio.State()?,
            name: radio.Name()?.to_string_lossy(),
        });
    }
    Ok(radios)
}

/// 读取 WiFi 无线电状态（true = 开启）
pub fn get_wifi_state() -> Result<bool, Box<dyn Error>> {
    get_radio_state(RadioKind::WiFi)
}

/// 切换 WiFi 无线电（On / Off），返回切换后实际状态。
/// 仅提供实现，测试中严禁调用。
#[allow(dead_code)] // M2 仅实现不调用，由主流程统一接入
pub fn set_wifi_state(enabled: bool) -> Result<bool, Box<dyn Error>> {
    set_radio_state(RadioKind::WiFi, enabled)
}

/// 读取蓝牙无线电状态（true = 开启）—— 预留接口，M3 启用
#[allow(dead_code)] // M3 启用
pub fn get_bluetooth_state() -> Result<bool, Box<dyn Error>> {
    get_radio_state(RadioKind::Bluetooth)
}

/// 切换蓝牙无线电（On / Off）—— 预留接口，M3 启用
#[allow(dead_code)] // M3 启用
pub fn set_bluetooth_state(enabled: bool) -> Result<bool, Box<dyn Error>> {
    set_radio_state(RadioKind::Bluetooth, enabled)
}

/// 按类型查找第一个匹配的无线电设备；找不到返回 Ok(None)
fn find_radio(kind: RadioKind) -> Result<Option<Radio>, Box<dyn Error>> {
    let view = Radio::GetRadiosAsync()?.join()?;
    let count = view.Size()?;
    for i in 0..count {
        let radio = view.GetAt(i)?;
        if radio.Kind()? == kind {
            return Ok(Some(radio));
        }
    }
    Ok(None)
}

/// 读取指定类型无线电的开关状态
fn get_radio_state(kind: RadioKind) -> Result<bool, Box<dyn Error>> {
    match find_radio(kind)? {
        Some(radio) => Ok(state_to_bool(radio.State()?)),
        None => Err(format!("本机未检测到 {} 无线电设备", kind_name(kind)).into()),
    }
}

/// 切换指定类型无线电的开关，返回切换后实际状态
fn set_radio_state(kind: RadioKind, enabled: bool) -> Result<bool, Box<dyn Error>> {
    let radio =
        find_radio(kind)?.ok_or_else(|| format!("本机未检测到 {} 无线电设备", kind_name(kind)))?;

    // 发起切换并阻塞等待结果，检查系统是否放行（可能被组策略 / 用户权限拒绝）
    let status = radio.SetStateAsync(bool_to_state(enabled))?.join()?;
    if status != RadioAccessStatus::Allowed {
        return Err(format!(
            "切换 {} 失败，系统返回：{}",
            kind_name(kind),
            access_status_name(status)
        )
        .into());
    }

    // 回读实际状态（可能仍有飞行模式等系统级限制）
    Ok(state_to_bool(radio.State()?))
}

/// RadioAccessStatus → 中文展示名
fn access_status_name(status: RadioAccessStatus) -> &'static str {
    match status {
        RadioAccessStatus::Allowed => "允许（Allowed）",
        RadioAccessStatus::DeniedByUser => "被用户拒绝（DeniedByUser）",
        RadioAccessStatus::DeniedBySystem => "被系统拒绝（DeniedBySystem）",
        _ => "未指定（Unspecified）",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------- 纯逻辑单元测试 ----------

    #[test]
    fn test_state_to_bool() {
        assert!(state_to_bool(RadioState::On));
        assert!(!state_to_bool(RadioState::Off));
        assert!(!state_to_bool(RadioState::Disabled));
        assert!(!state_to_bool(RadioState::Unknown));
    }

    #[test]
    fn test_bool_to_state() {
        assert_eq!(bool_to_state(true), RadioState::On);
        assert_eq!(bool_to_state(false), RadioState::Off);
    }

    #[test]
    fn test_bool_state_round_trip() {
        // 仅 On/Off 可无损往返；Disabled/Unknown 折叠为 Off
        for (state, enabled) in [
            (RadioState::On, true),
            (RadioState::Off, false),
            (RadioState::Disabled, false),
            (RadioState::Unknown, false),
        ] {
            assert_eq!(state_to_bool(state), enabled);
            assert_eq!(bool_to_state(state_to_bool(state)), bool_to_state(enabled));
        }
    }

    #[test]
    fn test_kind_name() {
        assert_eq!(kind_name(RadioKind::WiFi), "WiFi");
        assert_eq!(kind_name(RadioKind::Bluetooth), "蓝牙");
        assert_eq!(kind_name(RadioKind::MobileBroadband), "移动宽带");
        assert_eq!(kind_name(RadioKind::FM), "FM 收音机");
        assert_eq!(kind_name(RadioKind::Other), "其他");
    }

    #[test]
    fn test_state_name() {
        assert_eq!(state_name(RadioState::On), "开启");
        assert_eq!(state_name(RadioState::Off), "关闭");
        assert_eq!(state_name(RadioState::Disabled), "已禁用");
        assert_eq!(state_name(RadioState::Unknown), "未知");
    }

    #[test]
    fn test_radio_info_display() {
        let info = RadioInfo {
            kind: RadioKind::WiFi,
            state: RadioState::On,
            name: "Intel Wi-Fi 6 AX201".to_string(),
        };
        let text = info.to_string();
        assert!(text.contains("Intel Wi-Fi 6 AX201"));
        assert!(text.contains("[WiFi]"));
        assert!(text.contains("开启"));
    }

    // ---------- 真实枚举测试（只读，不切换任何状态） ----------

    // 依赖硬件：CI 虚拟机没有无线电设备，默认跳过。
    // 本地验证：cargo test -- --ignored
    #[test]
    #[ignore = "依赖本机无线电硬件，CI 环境无 WLAN/蓝牙设备"]
    fn test_real_enumeration() {
        let radios = list_radios().expect("枚举本机无线电失败");
        // 本机至少应有一块无线电设备（WiFi）
        assert!(!radios.is_empty(), "本机未检测到任何无线电设备");
        println!("本机无线电列表（共 {} 个）：", radios.len());
        for radio in &radios {
            println!("  - {radio}");
        }
    }
}
