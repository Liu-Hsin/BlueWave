mod wifi;

fn main() {
    println!("BlueWave（蓝波） - Windows 无线速控托盘");
    println!("=== 里程碑 1：扫描附近 WiFi 热点 ===\n");

    match wifi::list_networks() {
        Ok(networks) if networks.is_empty() => println!("未发现可见 WiFi 热点"),
        Ok(networks) => {
            for (i, line) in networks.iter().enumerate() {
                println!("{:>2}. {}", i + 1, line);
            }
        }
        Err(e) => {
            eprintln!("扫描失败：{e}");
            std::process::exit(1);
        }
    }
}
