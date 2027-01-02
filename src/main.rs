//! BlueWave（蓝波）—— Windows 无线速控托盘
//!
//! 子命令 CLI：
//!   bluewave scan               扫描附近 WiFi 热点（默认）
//!   bluewave connect <ssid>     连接指定热点（需系统已保存配置）
//!   bluewave disconnect         断开当前 WiFi 连接
//!   bluewave status             查看当前连接状态
//!   bluewave wifi on|off        开/关 WiFi 无线电
//!   bluewave wifi state         查看 WiFi 无线电状态（只读）
//!   bluewave radios             列出本机所有无线电（只读）
//!   bluewave bluetooth ...      蓝牙开关 / 状态 / 已配对设备（FR-2.x）

mod bluetooth;
mod radio;
mod wifi;

use wifi::{ConnectionState, ScanOutcome};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let exit_code = match args.first().map(String::as_str) {
        // 无参数时等价于 scan
        None | Some("scan") => cmd_scan(),
        Some("connect") => cmd_connect(args.get(1).map(String::as_str)),
        Some("disconnect") => cmd_disconnect(),
        Some("status") => cmd_status(),
        Some("wifi") => cmd_wifi(args.get(1).map(String::as_str)),
        Some("radios") => cmd_radios(),
        Some("bluetooth") => cmd_bluetooth(
            args.get(1).map(String::as_str),
            args.get(2).map(String::as_str),
        ),
        Some(other) => {
            eprintln!("未知子命令：{other}\n");
            print_usage();
            2
        }
    };

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}

fn print_usage() {
    println!("用法：bluewave <子命令>");
    println!("  scan                 扫描附近 WiFi 热点（默认）");
    println!("  connect <ssid>       连接指定热点（需系统已保存配置）");
    println!("  disconnect           断开当前 WiFi 连接");
    println!("  status               查看当前连接状态");
    println!("  wifi on|off          开/关 WiFi 无线电");
    println!("  wifi state           查看 WiFi 无线电状态");
    println!("  radios               列出本机所有无线电");
    println!("  bluetooth on|off     开/关蓝牙无线电");
    println!("  bluetooth state      查看蓝牙无线电状态");
    println!("  bluetooth devices    列出已配对蓝牙设备与电量");
    println!("  bluetooth connect <名称|ID>    连接已配对设备（受系统 API 限制）");
    println!("  bluetooth disconnect <名称|ID> 断开已配对设备（受系统 API 限制）");
}

/// scan 子命令：与里程碑 1 的行为一致
fn cmd_scan() -> i32 {
    println!("BlueWave（蓝波） - Windows 无线速控托盘");
    println!("=== 扫描附近 WiFi 热点 ===\n");

    match wifi::list_networks() {
        Err(e) => {
            eprintln!("扫描失败：{e}");
            1
        }
        Ok(ScanOutcome {
            interface_count: 0, ..
        }) => {
            println!("未检测到无线网卡（本机可能没有 WLAN 适配器）。");
            0
        }
        Ok(ScanOutcome { networks, .. }) if networks.is_empty() => {
            println!("检测到无线网卡，但未获取到可见热点。可能原因：");
            println!("  1. Windows 对 WiFi 扫描有定位隐私管控 —— 请到");
            println!("     设置 → 隐私和安全性 → 位置，开启定位服务后再试；");
            println!("  2. WLAN 无线电已关闭 —— 请检查飞行模式 / WiFi 开关。");
            0
        }
        Ok(ScanOutcome { networks, .. }) => {
            for (i, net) in networks.iter().enumerate() {
                println!("{:>2}. {net}", i + 1);
            }
            0
        }
    }
}

/// connect 子命令
fn cmd_connect(ssid: Option<&str>) -> i32 {
    let Some(ssid) = ssid else {
        eprintln!("用法：bluewave connect <ssid>");
        return 2;
    };

    match wifi::connect(ssid) {
        Ok(()) => {
            println!("已向系统发起连接“{ssid}”的请求（使用已保存的配置）。");
            println!("提示：连接是异步完成的，可用 `bluewave status` 确认结果。");
            0
        }
        Err(e) => {
            eprintln!("连接失败：{e}");
            1
        }
    }
}

/// disconnect 子命令
fn cmd_disconnect() -> i32 {
    match wifi::disconnect() {
        Ok(()) => {
            println!("已断开 WiFi 连接。");
            0
        }
        Err(e) => {
            eprintln!("断开失败：{e}");
            1
        }
    }
}

/// status 子命令
fn cmd_status() -> i32 {
    match wifi::current_connection() {
        Err(e) => {
            eprintln!("状态查询失败：{e}");
            1
        }
        Ok(status) => {
            match status.state {
                ConnectionState::Connected => {
                    println!("已连接：{}", status.ssid);
                    println!("  网卡：{}", status.interface_description);
                    println!("  配置：{}", status.profile);
                }
                ConnectionState::Disconnected => {
                    println!(
                        "未连接任何 WiFi 网络（网卡：{}）。",
                        status.interface_description
                    );
                }
                ConnectionState::Unknown => {
                    println!(
                        "无法确认连接状态（网卡：{}）。",
                        status.interface_description
                    );
                    println!(
                        "可能原因：定位权限或管理员权限受限，参考 `netsh wlan show interfaces`。"
                    );
                }
            }
            0
        }
    }
}

/// wifi 子命令：on / off 切换无线电，state 查看状态（只读）
fn cmd_wifi(action: Option<&str>) -> i32 {
    match action {
        Some("on") => toggle_wifi(true),
        Some("off") => toggle_wifi(false),
        Some("state") => show_wifi_state(),
        _ => {
            eprintln!("用法：bluewave wifi on|off|state");
            2
        }
    }
}

/// 开/关 WiFi 无线电，并回读实际状态确认
fn toggle_wifi(enable: bool) -> i32 {
    let action = if enable { "开启" } else { "关闭" };
    match radio::set_wifi_state(enable) {
        Err(e) => {
            eprintln!("WiFi {action}失败：{e}");
            1
        }
        Ok(actual) => {
            if actual == enable {
                println!("WiFi 已{action}。");
            } else {
                println!(
                    "WiFi {action}请求已发出，但系统回读状态不符，请用 `bluewave wifi state` 复核。"
                );
            }
            0
        }
    }
}

/// 查看 WiFi 无线电当前状态（只读）
fn show_wifi_state() -> i32 {
    match radio::get_wifi_state() {
        Err(e) => {
            eprintln!("状态查询失败：{e}");
            1
        }
        Ok(true) => {
            println!("WiFi 无线电：开启");
            0
        }
        Ok(false) => {
            println!("WiFi 无线电：关闭");
            0
        }
    }
}

/// radios 子命令：列出本机所有无线电（只读）
fn cmd_radios() -> i32 {
    match radio::list_radios() {
        Err(e) => {
            eprintln!("枚举失败：{e}");
            1
        }
        Ok(radios) if radios.is_empty() => {
            println!("未检测到任何无线电设备。");
            0
        }
        Ok(radios) => {
            println!("本机共 {} 个无线电设备：", radios.len());
            for (i, r) in radios.iter().enumerate() {
                println!("{:>2}. {r}", i + 1);
            }
            0
        }
    }
}

/// bluetooth 子命令：on / off / state / devices / connect / disconnect
fn cmd_bluetooth(action: Option<&str>, target: Option<&str>) -> i32 {
    match action {
        Some("on") => toggle_bluetooth(true),
        Some("off") => toggle_bluetooth(false),
        Some("state") => show_bluetooth_state(),
        Some("devices") => cmd_bt_devices(),
        Some("connect") => cmd_bt_connect(target),
        Some("disconnect") => cmd_bt_disconnect(target),
        _ => {
            eprintln!(
                "用法：bluewave bluetooth on|off|state|devices|connect <名称|ID>|disconnect <名称|ID>"
            );
            2
        }
    }
}

/// 开/关蓝牙无线电，并回读实际状态确认（FR-2.1）
fn toggle_bluetooth(enable: bool) -> i32 {
    let action = if enable { "开启" } else { "关闭" };
    match radio::set_bluetooth_state(enable) {
        Err(e) => {
            eprintln!("蓝牙{action}失败：{e}");
            1
        }
        Ok(actual) => {
            if actual == enable {
                println!("蓝牙已{action}。");
            } else {
                println!(
                    "蓝牙{action}请求已发出，但系统回读状态不符，请用 `bluewave bluetooth state` 复核。"
                );
            }
            0
        }
    }
}

/// 查看蓝牙无线电当前状态（只读，FR-2.1）
fn show_bluetooth_state() -> i32 {
    match radio::get_bluetooth_state() {
        Err(e) => {
            eprintln!("状态查询失败：{e}");
            1
        }
        Ok(true) => {
            println!("蓝牙无线电：开启");
            0
        }
        Ok(false) => {
            println!("蓝牙无线电：关闭");
            0
        }
    }
}

/// devices 子命令：列出已配对设备与电量（只读，FR-2.2 / FR-2.3）
fn cmd_bt_devices() -> i32 {
    match bluetooth::list_paired_devices() {
        Err(e) => {
            eprintln!("枚举失败：{e}");
            1
        }
        Ok(devices) => {
            println!("本机已配对蓝牙设备（共 {} 个）：", devices.len());
            for (i, d) in devices.iter().enumerate() {
                println!("{:>2}. {d}", i + 1);
            }
            0
        }
    }
}

/// connect 子命令（FR-2.4，受系统 API 限制时的降级提示由模块返回）
fn cmd_bt_connect(target: Option<&str>) -> i32 {
    let Some(target) = target else {
        eprintln!("用法：bluewave bluetooth connect <名称|ID>");
        return 2;
    };
    match bluetooth::connect_device(target) {
        Ok(()) => {
            println!("设备“{target}”已连接。");
            0
        }
        Err(e) => {
            eprintln!("连接失败：{e}");
            1
        }
    }
}

/// disconnect 子命令（FR-2.4，受系统 API 限制时的降级提示由模块返回）
fn cmd_bt_disconnect(target: Option<&str>) -> i32 {
    let Some(target) = target else {
        eprintln!("用法：bluewave bluetooth disconnect <名称|ID>");
        return 2;
    };
    match bluetooth::disconnect_device(target) {
        Ok(()) => {
            println!("设备“{target}”已断开。");
            0
        }
        Err(e) => {
            eprintln!("断开失败：{e}");
            1
        }
    }
}
