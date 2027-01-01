mod wifi;

use wifi::ScanOutcome;

fn main() {
    println!("BlueWave（蓝波） - Windows 无线速控托盘");
    println!("=== 里程碑 1：扫描附近 WiFi 热点 ===\n");

    match wifi::list_networks() {
        Err(e) => {
            eprintln!("扫描失败：{e}");
            std::process::exit(1);
        }
        Ok(ScanOutcome {
            interface_count: 0, ..
        }) => {
            println!("未检测到无线网卡（本机可能没有 WLAN 适配器）。");
        }
        Ok(ScanOutcome {
            interface_count: _,
            networks,
        }) if networks.is_empty() => {
            println!("检测到无线网卡，但未获取到可见热点。可能原因：");
            println!("  1. Windows 对 WiFi 扫描有定位隐私管控 —— 请到");
            println!("     设置 → 隐私和安全性 → 位置，开启定位服务后再试；");
            println!("  2. WLAN 无线电已关闭 —— 请检查飞行模式 / WiFi 开关。");
        }
        Ok(ScanOutcome { networks, .. }) => {
            for (i, line) in networks.iter().enumerate() {
                println!("{:>2}. {}", i + 1, line);
            }
        }
    }
}
