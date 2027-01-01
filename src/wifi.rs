//! WiFi 扫描模块 —— 基于 Windows Native WiFi API（wlanapi）
//!
//! TODO（后续里程碑）：
//!   - 连接指定热点（WlanConnect）
//!   - 读取/管理已保存的配置文件
//!   - 开关 WiFi 无线电（Windows.Devices.Radios）

use std::error::Error;
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_AVAILABLE_NETWORK_LIST, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle,
};

/// 扫描所有无线网卡可见的热点，返回一行一条的摘要信息
pub fn list_networks() -> Result<Vec<String>, Box<dyn Error>> {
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

unsafe fn scan_all_interfaces(handle: HANDLE) -> Result<Vec<String>, Box<dyn Error>> {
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
                let ssid_len = net.dot11Ssid.uSSIDLength as usize;
                if ssid_len == 0 {
                    continue; // 跳过空 SSID（隐藏网络）
                }
                let ssid = String::from_utf8_lossy(&net.dot11Ssid.ucSSID[..ssid_len]).into_owned();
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
        Ok(found)
    }
}
