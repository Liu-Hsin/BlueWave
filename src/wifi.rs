//! WiFi 模块 —— 基于 Windows Native WiFi API（wlanapi）
//!
//! 功能：扫描热点、连接已保存配置的热点、断开连接、查询当前连接状态。
//!
//! TODO（后续里程碑）：
//!   - 输入密码连接未保存的热点（wlan_connection_mode_discovery_secure）
//!   - 开关 WiFi 无线电（Windows.Devices.Radios）

use std::error::Error;
use std::fmt;
use std::ptr::{null, null_mut};

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    DOT11_BSS_TYPE, DOT11_SSID, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_CONNECTION_MODE, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST, WLAN_OPCODE_VALUE_TYPE,
    WLAN_PROFILE_INFO_LIST, WlanCloseHandle, WlanDisconnect, WlanEnumInterfaces, WlanFreeMemory,
    WlanGetAvailableNetworkList, WlanGetProfileList, WlanOpenHandle, WlanQueryInterface,
    dot11_BSS_type_infrastructure, wlan_connection_mode_profile, wlan_interface_state_connected,
    wlan_intf_opcode_current_connection,
};
use windows::core::{GUID, PCWSTR};

// ===== windows 0.101 兼容层 =====
// WlanConnect 与 WLAN_CONNECTION_PARAMETERS 被 Win32_NetworkManagement_Ndis feature
// 门控，而本项目 Cargo.toml（并行分支共享，不可改动）只启用了
// Win32_NetworkManagement_WiFi / Win32_Foundation，因此按官方 C ABI 在此手动声明。

/// 与 Windows SDK 中 WLAN_CONNECTION_PARAMETERS 的二进制布局一致
// 字段名沿用 Windows SDK 的原始命名，保证与官方声明一一对应
#[allow(non_snake_case)]
#[repr(C)]
struct WLAN_CONNECTION_PARAMETERS {
    wlanConnectionMode: WLAN_CONNECTION_MODE,
    strProfile: PCWSTR,
    pDot11Ssid: *mut DOT11_SSID,
    pDesiredBssidList: *mut core::ffi::c_void, // 本项目只传 NULL，无需引入 Ndis 的 DOT11_BSSID_LIST
    dot11BssType: DOT11_BSS_TYPE,
    dwFlags: u32,
}

#[link(name = "wlanapi")]
unsafe extern "system" {
    fn WlanConnect(
        hclienthandle: HANDLE,
        pinterfaceguid: *const GUID,
        pconnectionparameters: *const WLAN_CONNECTION_PARAMETERS,
        preserved: *const core::ffi::c_void,
    ) -> u32;
}

/// 扫描结果：区分"没有网卡"和"有网卡但看不到热点"（BUG-01 修复）
pub struct ScanOutcome {
    /// 本机检测到的无线网卡数量
    pub interface_count: usize,
    /// 结构化的热点列表
    pub networks: Vec<WifiNetwork>,
}

/// 单个可见热点的结构化信息
pub struct WifiNetwork {
    /// 网络名称（UTF-8 解码后的 SSID）
    pub ssid: String,
    /// 信号质量百分比（0 ~ 100）
    pub signal_quality: u8,
    /// 是否启用加密
    pub security_enabled: bool,
    /// 系统中是否已保存该网络的连接配置（SSID 与配置名匹配）
    pub has_profile: bool,
    /// 当前是否可连接
    pub connectable: bool,
}

impl fmt::Display for WifiNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let security = if self.security_enabled {
            "加密"
        } else {
            "开放"
        };
        write!(
            f,
            "{:<32} 信号 {:>3}%  [{security}]",
            self.ssid, self.signal_quality
        )?;
        if self.has_profile {
            write!(f, "  ★已保存")?;
        }
        if !self.connectable {
            write!(f, "  ✗不可连接")?;
        }
        Ok(())
    }
}

/// 连接状态（三态：查询受权限限制时无法给出确定结论）
pub enum ConnectionState {
    /// 已连接
    Connected,
    /// 未连接
    Disconnected,
    /// 无法确认（定位/管理员权限受限，或适配器查询失败）
    Unknown,
}

/// 当前连接状态查询结果
pub struct CurrentConnection {
    /// 无线网卡描述
    pub interface_description: String,
    /// 连接状态
    pub state: ConnectionState,
    /// 已连接网络的 SSID（未连接时为空）
    pub ssid: String,
    /// 使用的配置文件名（未连接时为空）
    pub profile: String,
}

/// 扫描所有无线网卡可见的热点
pub fn list_networks() -> Result<ScanOutcome, Box<dyn Error>> {
    let handle = open_handle()?;

    let result = unsafe { scan_all_interfaces(handle) };

    unsafe {
        let _ = WlanCloseHandle(handle, None);
    }
    result
}

unsafe fn scan_all_interfaces(handle: HANDLE) -> Result<ScanOutcome, Box<dyn Error>> {
    unsafe {
        let interfaces = enum_interfaces(handle)?;
        let mut found: Vec<WifiNetwork> = Vec::new();

        for info in &interfaces {
            // 获取该网卡上的可用网络列表
            let mut net_list: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
            if WlanGetAvailableNetworkList(handle, &info.InterfaceGuid, 0, None, &mut net_list)
                != ERROR_SUCCESS.0
            {
                continue;
            }

            // 该网卡上已保存的配置名列表，用于判断 has_profile
            let profile_names = get_profile_names(handle, &info.InterfaceGuid);

            // 逐条读取热点信息
            let net_count = (*net_list).dwNumberOfItems as usize;
            let networks = (*net_list).Network.as_ptr();
            for j in 0..net_count {
                let net = &*networks.add(j);
                let ssid = ssid_to_string(&net.dot11Ssid);
                if ssid.is_empty() {
                    continue; // 跳过空 SSID（隐藏网络）
                }
                found.push(WifiNetwork {
                    has_profile: profile_names.iter().any(|p| p == &ssid),
                    ssid,
                    signal_quality: net.wlanSignalQuality.min(100) as u8,
                    security_enabled: net.bSecurityEnabled.as_bool(),
                    connectable: net.bNetworkConnectable.as_bool(),
                });
            }

            // 释放网络列表内存
            WlanFreeMemory(net_list.cast());
        }

        Ok(ScanOutcome {
            interface_count: interfaces.len(),
            networks: found,
        })
    }
}

/// 连接指定热点（MVP：只支持系统已保存配置的热点，连接走 wlan_connection_mode_profile 模式）
pub fn connect(ssid: &str) -> Result<(), Box<dyn Error>> {
    if ssid.is_empty() {
        return Err("SSID 不能为空".into());
    }
    if ssid.len() > 32 {
        return Err("SSID 超过 32 字节上限".into());
    }

    let handle = open_handle()?;

    let result = unsafe { connect_on_interfaces(handle, ssid) };

    unsafe {
        let _ = WlanCloseHandle(handle, None);
    }
    result
}

unsafe fn connect_on_interfaces(handle: HANDLE, ssid: &str) -> Result<(), Box<dyn Error>> {
    unsafe {
        let interfaces = enum_interfaces(handle)?;
        if interfaces.is_empty() {
            return Err("未检测到无线网卡，无法发起连接".into());
        }

        // wlan_connection_mode_profile 模式下 strProfile 传配置名；
        // WiFi 配置名默认与 SSID 相同，这里把 SSID 转成 UTF-16（带 NUL 结尾）
        let mut profile_utf16: Vec<u16> = ssid.encode_utf16().collect();
        profile_utf16.push(0);
        let profile = PCWSTR(profile_utf16.as_ptr());
        let mut dot11_ssid = string_to_ssid(ssid);

        for info in &interfaces {
            let profiles = get_profile_names(handle, &info.InterfaceGuid);
            if !profiles.iter().any(|p| p == ssid) {
                continue; // 该网卡上没有此配置，尝试下一块网卡
            }

            let params = WLAN_CONNECTION_PARAMETERS {
                wlanConnectionMode: wlan_connection_mode_profile,
                strProfile: profile,
                pDot11Ssid: &mut dot11_ssid,
                pDesiredBssidList: null_mut(),
                dot11BssType: dot11_BSS_type_infrastructure,
                dwFlags: 0,
            };
            let code = WlanConnect(handle, &info.InterfaceGuid, &params, null());
            if code == ERROR_SUCCESS.0 {
                // 连接是异步过程，这里只代表指令已被系统接受
                return Ok(());
            }
            return Err(format!("连接“{ssid}”失败（WlanConnect 错误码 {code}）").into());
        }

        Err(format!(
            "“{ssid}”没有已保存的连接配置。当前版本不支持输入密码连接新热点，\
             请先在 Windows 系统设置中连接一次以保存配置。"
        )
        .into())
    }
}

/// 断开当前已连接的无线网络
pub fn disconnect() -> Result<(), Box<dyn Error>> {
    let handle = open_handle()?;

    let result = unsafe { disconnect_on_interfaces(handle) };

    unsafe {
        let _ = WlanCloseHandle(handle, None);
    }
    result
}

unsafe fn disconnect_on_interfaces(handle: HANDLE) -> Result<(), Box<dyn Error>> {
    unsafe {
        let interfaces = enum_interfaces(handle)?;
        for info in &interfaces {
            let status = query_connection(handle, &info.InterfaceGuid)?;
            if let Some((ConnectionState::Connected, _, _)) = status {
                let code = WlanDisconnect(handle, &info.InterfaceGuid, None);
                if code != ERROR_SUCCESS.0 {
                    return Err(format!("断开连接失败（WlanDisconnect 错误码 {code}）").into());
                }
                return Ok(());
            }
        }
        Err("当前没有正在连接的无线网络".into())
    }
}

/// 查询当前连接状态：优先返回已连接的网卡，否则返回第一块网卡（未连接）的状态
pub fn current_connection() -> Result<CurrentConnection, Box<dyn Error>> {
    let handle = open_handle()?;

    let result = unsafe { query_all_interfaces(handle) };

    unsafe {
        let _ = WlanCloseHandle(handle, None);
    }
    result
}

unsafe fn query_all_interfaces(handle: HANDLE) -> Result<CurrentConnection, Box<dyn Error>> {
    unsafe {
        let interfaces = enum_interfaces(handle)?;
        if interfaces.is_empty() {
            return Err("未检测到无线网卡".into());
        }

        // 优先返回已连接的网卡，其次返回可确认"未连接"的网卡，最后返回无法确认的网卡
        let mut unknown: Option<CurrentConnection> = None;
        let mut disconnected: Option<CurrentConnection> = None;
        for info in &interfaces {
            // 查询失败（如定位/管理员权限受限、适配器被禁用）时标记为 Unknown
            let (state, ssid, profile) = match query_connection(handle, &info.InterfaceGuid)? {
                Some(t) => t,
                None => (ConnectionState::Unknown, String::new(), String::new()),
            };
            let status = CurrentConnection {
                interface_description: wide_to_string(&info.strInterfaceDescription),
                state,
                ssid,
                profile,
            };
            match status.state {
                ConnectionState::Connected => return Ok(status),
                ConnectionState::Disconnected => {
                    if disconnected.is_none() {
                        disconnected = Some(status);
                    }
                }
                ConnectionState::Unknown => {
                    if unknown.is_none() {
                        unknown = Some(status);
                    }
                }
            }
        }
        disconnected
            .or(unknown)
            .ok_or_else(|| "无法获取无线网卡连接状态".into())
    }
}

/// 查询指定接口的当前连接状态，返回（连接状态，SSID，配置名）。
/// WlanQueryInterface 失败（如权限受限、适配器被禁用）时返回 None。
unsafe fn query_connection(
    handle: HANDLE,
    guid: &GUID,
) -> Result<Option<(ConnectionState, String, String)>, Box<dyn Error>> {
    unsafe {
        let mut data_size = 0u32;
        let mut data: *mut core::ffi::c_void = null_mut();
        let mut value_type = WLAN_OPCODE_VALUE_TYPE::default();
        let code = WlanQueryInterface(
            handle,
            guid,
            wlan_intf_opcode_current_connection,
            None,
            &mut data_size,
            &mut data,
            Some(&mut value_type),
        );
        if code != ERROR_SUCCESS.0 {
            return Ok(None);
        }

        let attrs: WLAN_CONNECTION_ATTRIBUTES = std::ptr::read(data.cast());
        WlanFreeMemory(data);

        let connected = attrs.isState == wlan_interface_state_connected;
        let state = if connected {
            ConnectionState::Connected
        } else {
            ConnectionState::Disconnected
        };
        let ssid = ssid_to_string(&attrs.wlanAssociationAttributes.dot11Ssid);
        let profile = wide_to_string(&attrs.strProfileName);
        Ok(Some((state, ssid, profile)))
    }
}

/// 打开 WLAN 客户端句柄（版本 2 = Vista 及以上的 API）
fn open_handle() -> Result<HANDLE, Box<dyn Error>> {
    unsafe {
        let mut negotiated_version = 0u32;
        let mut handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_version, &mut handle) != ERROR_SUCCESS.0 {
            return Err("打开 WLAN 句柄失败".into());
        }
        Ok(handle)
    }
}

/// 枚举本机所有无线网卡
unsafe fn enum_interfaces(handle: HANDLE) -> Result<Vec<WLAN_INTERFACE_INFO>, Box<dyn Error>> {
    unsafe {
        let mut if_list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        if WlanEnumInterfaces(handle, None, &mut if_list) != ERROR_SUCCESS.0 {
            return Err("枚举无线网卡失败".into());
        }

        let count = (*if_list).dwNumberOfItems as usize;
        let ptr = (*if_list).InterfaceInfo.as_ptr();
        let interfaces: Vec<WLAN_INTERFACE_INFO> =
            (0..count).map(|i| std::ptr::read(ptr.add(i))).collect();

        WlanFreeMemory(if_list.cast());
        Ok(interfaces)
    }
}

/// 读取指定网卡上已保存的 WiFi 配置名列表（WlanGetProfileList）
unsafe fn get_profile_names(handle: HANDLE, guid: &GUID) -> Vec<String> {
    unsafe {
        let mut list: *mut WLAN_PROFILE_INFO_LIST = null_mut();
        if WlanGetProfileList(handle, guid, None, &mut list) != ERROR_SUCCESS.0 {
            return Vec::new();
        }

        let count = (*list).dwNumberOfItems as usize;
        let ptr = (*list).ProfileInfo.as_ptr();
        let names: Vec<String> = (0..count)
            .map(|i| wide_to_string(&(*ptr.add(i)).strProfileName))
            .collect();

        WlanFreeMemory(list.cast());
        names
    }
}

/// UTF-16 字符串（NUL 结尾）→ Rust String
fn wide_to_string(wide: &[u16]) -> String {
    let len = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..len])
}

/// SSID 字符串 → DOT11_SSID（调用方需保证不超过 32 字节）
fn string_to_ssid(ssid: &str) -> DOT11_SSID {
    let bytes = ssid.as_bytes();
    let mut s = DOT11_SSID::default();
    s.uSSIDLength = bytes.len() as u32;
    s.ucSSID[..bytes.len()].copy_from_slice(bytes);
    s
}

/// DOT11_SSID 的字节数组 → UTF-8 字符串（长度由 uSSIDLength 决定）
fn ssid_to_string(ssid: &DOT11_SSID) -> String {
    let len = ssid.uSSIDLength as usize;
    if len == 0 || len > ssid.ucSSID.len() {
        return String::new();
    }
    String::from_utf8_lossy(&ssid.ucSSID[..len]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个指定内容的 DOT11_SSID
    fn make_ssid(bytes: &[u8]) -> DOT11_SSID {
        let mut s = DOT11_SSID::default();
        s.uSSIDLength = bytes.len() as u32;
        s.ucSSID[..bytes.len()].copy_from_slice(bytes);
        s
    }

    /// 构造一个指定内容的 WifiNetwork
    fn make_network(
        ssid: &str,
        signal_quality: u8,
        security_enabled: bool,
        has_profile: bool,
        connectable: bool,
    ) -> WifiNetwork {
        WifiNetwork {
            ssid: ssid.to_string(),
            signal_quality,
            security_enabled,
            has_profile,
            connectable,
        }
    }

    #[test]
    fn test_ascii_ssid() {
        let s = make_ssid(b"HomeWiFi_5G");
        assert_eq!(ssid_to_string(&s), "HomeWiFi_5G");
    }

    #[test]
    fn test_empty_ssid() {
        let s = DOT11_SSID::default(); // 全零：长度 0
        assert_eq!(ssid_to_string(&s), "");
    }

    #[test]
    fn test_chinese_ssid() {
        let raw = "卧室WiFi".as_bytes(); // UTF-8 多字节
        let s = make_ssid(raw);
        assert_eq!(ssid_to_string(&s), "卧室WiFi");
    }

    #[test]
    fn test_full_length_ssid() {
        // SSID 最长 32 字节
        let raw = [b'A'; 32];
        let s = make_ssid(&raw);
        assert_eq!(ssid_to_string(&s), "A".repeat(32));
    }

    #[test]
    fn test_string_to_ssid_roundtrip() {
        let ssid = "BlueWave";
        let s = string_to_ssid(ssid);
        assert_eq!(ssid_to_string(&s), ssid);
        assert_eq!(s.uSSIDLength, 8);
    }

    #[test]
    fn test_display_basic_format() {
        // 加密 + 已保存：信号宽度右对齐 3 位，SSID 列固定 32 字符宽
        let net = make_network("HomeWiFi_5G", 88, true, true, true);
        let expected = "HomeWiFi_5G".to_string() + &" ".repeat(21) + " 信号  88%  [加密]  ★已保存";
        assert_eq!(net.to_string(), expected);
    }

    #[test]
    fn test_display_open_network() {
        // 开放 + 未保存 + 信号满格：SSID 列固定 32 字符宽
        let net = make_network("ABC", 100, false, false, true);
        let expected = "ABC".to_string() + &" ".repeat(29) + " 信号 100%  [开放]";
        assert_eq!(net.to_string(), expected);
    }

    #[test]
    fn test_display_not_connectable() {
        let net = make_network("X", 10, true, false, false);
        let s = net.to_string();
        assert!(s.contains("[加密]"));
        assert!(s.ends_with("✗不可连接"));
        assert!(!s.contains("★已保存"));
    }
}
