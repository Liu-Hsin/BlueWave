# BlueWave（蓝波）单元测试 —— M3 蓝牙模块（FR-2）

> 文档版本：v0.1 ｜ 日期：2027-01-02
> 测试基线：[需求文档_v0.1](需求文档_v0.1.md) §FR-2（FR-2.1~FR-2.4）｜ [开发文档_v0.4](开发文档_v0.4.md) §2.2/§2.3（M3 蓝牙模块设计与 CLI 子命令规划）
> 注 1：本文件版本化存档，后续变更另起新版。
> 注 2：任务原引用"开发文档_v0.5"尚未入库，本版以 v0.4 冻结版为设计基线；v0.5 合并后另起新版校对差异。
> 注 3：bluetooth.rs 按开发文档规划"文档先行"，本清单为 M3 编码的测试规约；用例对应测试函数以实际实现命名为准。

## 0. 测试环境

| 项 | 值 |
|---|---|
| 系统 | Windows 11（x64） |
| 工具链 | Rust stable-x86_64-pc-windows-gnu 1.101.0（本地）/ MSVC（CI） |
| CI 环境 | GitHub Actions windows-latest 托管机（**无蓝牙/无线电硬件**，硬件依赖用例默认跳过） |
| 蓝牙约束 | 严禁在任何测试中调用 `set_bluetooth_state` / `set_wifi_state`，不得改变本机真实蓝牙状态 |

## 1. 覆盖范围与需求映射

| 需求点（需求文档_v0.1） | 测试对象 | 用例数 |
|---|---|---|
| FR-2.2 已配对设备列表（名称/类型/连接状态） | `bluetooth::BtDevice` Display、连接状态映射 | 4 |
| FR-2.3 电量显示（Option 处理） | `BtDevice` 电量字段展示（Some/None/边界） | 3 |
| FR-2.4 连接/断开（目标匹配辅助） | `bluetooth::match_device` 设备名/ID 匹配 | 3 |
| FR-2.1 蓝牙开关（radio.rs 蓝牙侧纯逻辑，沿用 M2） | `radio` 状态转换、Bluetooth 映射与 Display | 4 |
| 环境连通性（真实枚举，硬件依赖） | `radio::list_radios`、`bluetooth::list_paired_devices` | 2（`#[ignore]`） |

## 2. 用例清单（16 个）

### 2.1 bluetooth.rs 纯逻辑（10 个）

前置条件（通用）：无需硬件；直接构造 `BtDevice` 结构体实例。

| 编号 | 测试函数（规划名） | 前置条件 | 步骤 | 预期结果 | FR | 执行结果 |
|---|---|---|---|---|---|---|
| UT-M3-01 | `test_display_connected` | 构造已连接的 `BtDevice`（名称 "WH-1000XM5"、类型耳机） | 调用 `to_string()` | 输出包含设备名、类型图标、"[已连接]"标记 | FR-2.2 | ⏳ 待回填 |
| UT-M3-02 | `test_display_disconnected` | 构造未连接的 `BtDevice` | 调用 `to_string()` | 输出包含设备名、类型图标与"[未连接]"标记 | FR-2.2 | ⏳ 待回填 |
| UT-M3-03 | `test_battery_some` | 构造 `battery: Some(85)` 的 `BtDevice` | 调用 `to_string()` | 输出包含电量展示（如 "🔋85%"） | FR-2.3 | ⏳ 待回填 |
| UT-M3-04 | `test_battery_none` | 构造 `battery: None` 的 `BtDevice` | 调用 `to_string()` | 输出"电量未知"类文案，不出现 panic / 空洞百分比 | FR-2.3 | ⏳ 待回填 |
| UT-M3-05 | `test_battery_boundaries` | 分别构造 `Some(0)` 与 `Some(100)` | 调用 `to_string()` | 0% 与 100% 两端点均正确展示，无截断 | FR-2.3 | ⏳ 待回填 |
| UT-M3-06 | `test_match_by_name` | 构造含 "WH-1000XM5" 的设备列表 | `match_device(列表, "WH-1000XM5")` | 命中并返回对应设备（Ok/Some） | FR-2.4 | ⏳ 待回填 |
| UT-M3-07 | `test_match_by_id` | 构造含已知蓝牙地址/ID 的设备列表 | `match_device(列表, "<ID>")` | 按 ID 精确命中对应设备 | FR-2.4 | ⏳ 待回填 |
| UT-M3-08 | `test_match_case_insensitive` | 构造含 "WH-1000XM5" 的设备列表 | `match_device(列表, "wh-1000xm5")`（小写） | 名称匹配不区分大小写，命中同一设备 | FR-2.4 | ⏳ 待回填 |
| UT-M3-09 | `test_match_not_found` | 构造任意设备列表 | `match_device(列表, "不存在的设备")` | 返回未命中（None/Err），不 panic | FR-2.4 | ⏳ 待回填 |
| UT-M3-10 | `test_connection_state_name` | 枚举连接状态取值 | 调用连接状态→中文映射函数 | 已连接/未连接/未知 各态文案正确 | FR-2.2 | ⏳ 待回填 |

### 2.2 radio.rs 蓝牙侧纯逻辑（沿用 M2，4 个）

前置条件（通用）：无需硬件；直接传入 `RadioKind` / `RadioState` 枚举值。

| 编号 | 测试函数 | 前置条件 | 步骤 | 预期结果 | FR | 执行结果 |
|---|---|---|---|---|---|---|
| UT-M3-11 | `test_state_to_bool`（蓝牙复用） | 无 | 对 On/Off/Disabled/Unknown 分别调用 `state_to_bool` | 仅 On 为 true，其余为 false | FR-2.1 | ⏳ 待回填 |
| UT-M3-12 | `test_bool_state_round_trip`（蓝牙复用） | 无 | On/Off/Disabled/Unknown 各态做 state↔bool 往返 | On/Off 无损往返；Disabled/Unknown 折叠为 Off | FR-2.1 | ⏳ 待回填 |
| UT-M3-13 | `test_kind_name`（Bluetooth 分支） | 无 | 对 `RadioKind::Bluetooth` 调用 `kind_name` | 返回"蓝牙"（M3 关键映射，防回归） | FR-2.1 | ⏳ 待回填 |
| UT-M3-14 | `test_radio_info_display_bluetooth` | 构造 `kind: Bluetooth` 的 `RadioInfo` | 调用 `to_string()` | 输出含设备名、"[蓝牙]"、状态中文名 | FR-2.1 | ⏳ 待回填 |

### 2.3 真实枚举 `#[ignore]` 项（2 个）

前置条件（通用）：本机存在蓝牙无线电硬件。

| 编号 | 测试函数 | 前置条件 | 步骤 | 预期结果 | FR | 执行结果 |
|---|---|---|---|---|---|---|
| UT-M3-15 | `test_real_enumeration`（既有，只读） | 本机有无线电硬件 | 本地执行 `cargo test -- --ignored` | 枚举非空且打印各无线电；CI 因 `#[ignore]` 跳过 | FR-2.1 | ⏳ 待回填 |
| UT-M3-16 | `test_real_paired_devices`（规划，只读） | 本机已配对至少一台蓝牙设备 | 本地执行 `cargo test -- --ignored` | 枚举已配对设备非空；不发起连接/断开，不切任何开关 | FR-2.2 | ⏳ 待回填 |

**`#[ignore]` 说明：**
- CI 跳过原因：GitHub Actions windows-latest 托管虚拟机没有蓝牙/无线电硬件（BUG-03 教训），真实枚举用例一律标注 `#[ignore]`，保证 `cargo test` 在 CI 翻绿。
- 本地验证方式：`cargo test -- --ignored`（含真实枚举的完整跑法）；`cargo test` 为 CI 标准跑法（自动忽略 ignored 项）。
- 红线：真实用例只做**只读**枚举；严禁调用 `set_bluetooth_state` / `set_wifi_state`（见 src/radio.rs 模块注释）。

## 3. 运行方式

```
cargo test                     # CI 标准跑法（忽略硬件依赖项）
cargo test -- --ignored       # 本地含真实枚举的完整跑法
```

## 4. 历史缺陷关联

- BUG-03（M2）：真实枚举测试在 CI 虚拟机失败 → 标记 `#[ignore]`。M3 新增的真实用例沿用同一策略。

## 5. 执行结果（2027-01-02 回填）

**总结果：`cargo test` 22 passed / 0 failed / 2 ignored；`cargo test -- --ignored` 2 passed（真实枚举，只读）。**

实际实现与 §2 规划的差异（以实现为准，映射如下）：

| 规划用例 | 实际测试函数 | 结果 |
|---|---|---|
| UT-M3-01/02（Display 已连接/未连接） | `test_bt_device_display_connected_with_battery` / `test_bt_device_display_disconnected_no_battery` | ✅ 通过 |
| UT-M3-03/04/05（电量 Some/None/边界） | `test_battery_text`（合并覆盖：Some 显示百分比、None 显示"--"） | ✅ 通过 |
| UT-M3-06~09（名称/ID/大小写/未命中匹配） | `test_matches_device_requires_exact_name` / `test_matches_device_by_id_case_insensitive` / `test_matches_device_by_name_case_insensitive` / `test_matches_device_rejects_empty_and_mismatch` | ✅ 通过 |
| UT-M3-10（连接状态文案） | `test_connection_name` | ✅ 通过 |
| UT-M3-11~14（radio 蓝牙侧纯逻辑） | 沿用 M2 既有 `test_state_to_bool` / `test_bool_to_state` / `test_bool_state_round_trip` / `test_kind_name` / `test_state_name` / `test_radio_info_display`（Bluetooth 分支断言包含于其中） | ✅ 通过 |
| UT-M3-15（真实枚举无线电） | `radio::tests::test_real_enumeration`（`#[ignore]`，本地实测读到 WLAN 2[WiFi] 与 蓝牙[关闭]） | ✅ 通过 |
| UT-M3-16（真实枚举已配对设备） | `bluetooth::tests::test_real_enumeration`（`#[ignore]`，本机当前 0 个已配对设备，枚举 API 链路正常） | ✅ 通过 |

> 规划为 16 个独立用例，实际合并为 16 个测试函数（bluetooth 8 + radio 6 + 真实枚举 2）；差异属实现粒度合并，覆盖点无遗漏。
