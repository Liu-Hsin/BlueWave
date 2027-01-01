//! WiFi 扫描模块 —— 基于 Windows Native WiFi API（wlanapi）
//!
//! TODO（后续里程碑）：
//!   - 连接指定热点（WlanConnect）
//!   - 读取/管理已保存的配置文件
//!   - 开关 WiFi 无线电（Windows.Devices.Radios）

use std::error::Error;
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    DOT11_SSID, WLAN_AVAILABLE_NETWORK_LIST, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST,
    WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList,
    WlanOpenHandle,
};

/// 扫描结果：区分"没有网卡"和"有网卡但看不到热点"（BUG-01 修复）
pub struct ScanOutcome {
    /// 本机检测到的无线网卡数量
    pub interface_count: usize,
    /// 可见热点摘要，一行一条
    pub networks: Vec<String>,
}

/// 扫描所有无线网卡可见的热点
pub fn list_networks() -> Result<ScanOutcome, Box<dyn Error>> {
    unsafe {
        // 1. 打开 WLAN 客户端句柄（版本 2 = Vista 及以上的 API）
        let mut negotiated_version = 0u32;
        let mut handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_version, &mut handle) != ERROR_SUCCESS.0 {
            return Err("打开 WLAN 句柄失败".into());
        }

        let result = scan_all_interfaces(handle);

        // 6. 关闭句柄，释放资源
        let _ = WlanCloseHandle(handle, None);
        result
    }
}

unsafe fn scan_all_interfaces(handle: HANDLE) -> Result<ScanOutcome, Box<dyn Error>> {
    unsafe {
        // 2. 枚举本机所有无线网卡
        let mut if_list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(handle, None, &mut if_list) != ERROR_SUCCESS.0 {
            return Err("枚举无线网卡失败".into());
        }

        let interface_count = (*if_list).dwNumberOfItems as usize;
        let interfaces = (*if_list).InterfaceInfo.as_ptr();
        let mut found: Vec<String> = Vec::new();

        for i in 0..interface_count {
            let info: &WLAN_INTERFACE_INFO = &*interfaces.add(i);

            // 3. 获取该网卡上的可用网络列表
            let mut net_list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            if WlanGetAvailableNetworkList(handle, &info.InterfaceGuid, 0, None, &mut net_list)
                != ERROR_SUCCESS.0
            {
                continue;
            }

            // 4. 逐条读取热点信息
            let net_count = (*net_list).dwNumberOfItems as usize;
            let networks = (*net_list).Network.as_ptr();
            for j in 0..net_count {
                let net = &*networks.add(j);
                let ssid = ssid_to_string(&net.dot11Ssid);
                if ssid.is_empty() {
                    continue; // 跳过空 SSID（隐藏网络）
                }
                let security = if net.bSecurityEnabled.as_bool() {
                    "加密"
                } else {
                    "开放"
                };
                found.push(format!(
                    "{ssid:<32} 信号 {:>3}%  [{security}]",
                    net.wlanSignalQuality
                ));
            }

            // 5. 释放网络列表内存
            WlanFreeMemory(net_list.cast());
        }

        WlanFreeMemory(if_list.cast());
        Ok(ScanOutcome {
            interface_count,
            networks: found,
        })
    }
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
}
