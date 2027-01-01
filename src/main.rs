//! BlueWave（蓝波）—— Windows 无线速控托盘
//!
//! 子命令 CLI：
//!   bluewave scan               扫描附近 WiFi 热点（默认）

mod wifi;

use wifi::ScanOutcome;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let exit_code = match args.first().map(String::as_str) {
        // 无参数时等价于 scan
        None | Some("scan") => cmd_scan(),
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
