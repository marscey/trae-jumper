use anyhow::{anyhow, Result};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "windows")]
use winreg::enums::*;
#[cfg(target_os = "windows")]
use winreg::RegKey;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

/// Windows CreateProcess flag：不创建新的控制台窗口（隐藏 cmd.exe / taskkill 等弹出的黑框）
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Windows 注册表中 MachineGuid 的路径
#[cfg(target_os = "windows")]
const MACHINE_GUID_PATH: &str = r"SOFTWARE\Microsoft\Cryptography";
#[cfg(target_os = "windows")]
const MACHINE_GUID_KEY: &str = "MachineGuid";

/// 读取当前系统的 MachineGuid
#[cfg(target_os = "windows")]
pub fn get_machine_guid() -> Result<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey(MACHINE_GUID_PATH)
        .map_err(|e| anyhow!("无法打开注册表: {}", e))?;

    let guid: String = key.get_value(MACHINE_GUID_KEY)
        .map_err(|e| anyhow!("无法读取 MachineGuid: {}", e))?;

    Ok(guid)
}

/// 设置系统的 MachineGuid（需要管理员权限）
#[cfg(target_os = "windows")]
pub fn set_machine_guid(new_guid: &str) -> Result<()> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey_with_flags(MACHINE_GUID_PATH, KEY_SET_VALUE)
        .map_err(|e| anyhow!("无法打开注册表（需要管理员权限）: {}", e))?;

    key.set_value(MACHINE_GUID_KEY, &new_guid)
        .map_err(|e| anyhow!("无法设置 MachineGuid: {}", e))?;

    Ok(())
}

/// 生成新的 MachineGuid
pub fn generate_machine_guid() -> String {
    Uuid::new_v4().to_string()
}

/// 重置 MachineGuid 为新的随机值
#[cfg(target_os = "windows")]
pub fn reset_machine_guid() -> Result<String> {
    let new_guid = generate_machine_guid();
    set_machine_guid(&new_guid)?;
    Ok(new_guid)
}

/// 获取当前目标应用（TraeCode CN / TraeWork CN / 国际版）的数据目录路径
#[cfg(any(target_os = "windows", target_os = "macos"))]
fn get_trae_data_path() -> Result<PathBuf> {
    let variant = crate::trae_app::current();
    let path = crate::trae_app::data_dir_of(variant);
    if !path.exists() {
        println!(
            "[WARN] 数据目录不存在: {}（应用: {}）",
            path.display(),
            variant.display_name
        );
    }
    Ok(path)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn get_trae_data_path() -> Result<PathBuf> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}

/// 读取 Trae IDE 的机器码
pub fn get_trae_machine_id() -> Result<String> {
    let trae_path = get_trae_data_path()?;
    let machine_id_path = trae_path.join("machineid");

    if !machine_id_path.exists() {
        return Err(anyhow!("Trae IDE 机器码文件不存在"));
    }

    let content = fs::read_to_string(&machine_id_path)
        .map_err(|e| anyhow!("读取 Trae 机器码失败: {}", e))?;

    Ok(content.trim().to_string())
}

/// 客户端设备身份（device_id + machine_id + EC 密钥对）
#[derive(Debug, Clone)]
pub struct ClientDeviceIdentity {
    /// 设备 ID（storage.json 的 `icube-dc:<device_id>` 键名后缀）
    pub device_id: String,
    /// 机器 ID（storage.json 的 `telemetry.machineId`，客户端 ExchangeToken 时发送的值）
    pub machine_id: String,
    /// 设备 EC 私钥（PKCS8 PEM，与 oauth.rs SigningKey::from_pkcs8_pem 兼容）
    pub private_key_pem: String,
    /// 设备 EC 公钥（SPKI PEM）
    pub public_key_pem: String,
}

/// 读取 Trae 客户端的设备身份（device_id + machine_id + EC 密钥对）。
///
/// 新版客户端（2.3.87413+）在 storage.json 顶层保存 `iCubeAuthInfo://icube-dc:<device_id>`
/// 设备密钥对（PKCS8 PEM，crypto.rs 可直接解密），`telemetry.machineId` 即客户端
/// ExchangeToken DeviceInfo 中发送的 MachineID（实测一致）。
///
/// OAuth 必须复用该身份签发凭据：新版客户端内核（3.4.20+）启动时会用**自己的**
/// icube-dc 设备密钥对 refreshToken 做 ExchangeToken 自刷，若凭据绑定的是 TJ 自建
/// 密钥对，服务端返回 401 "Token device not match"（Code 20403），客户端随即
/// clearUserInfo 清空登录态 —— 这是"切换后 TRAE CN 未登录"的根因。
///
/// variant 为 None 时读取当前目标客户端。
pub fn read_client_device_identity(
    variant: Option<&crate::trae_app::TraeAppVariant>,
) -> Result<ClientDeviceIdentity> {
    let trae_path = crate::trae_app::data_dir_of(
        variant.unwrap_or_else(|| crate::trae_app::current()),
    );
    let storage_path = trae_path
        .join("User")
        .join("globalStorage")
        .join("storage.json");

    if !storage_path.exists() {
        return Err(anyhow!("未找到客户端 storage.json: {}", storage_path.display()));
    }
    let content = fs::read_to_string(&storage_path)
        .map_err(|e| anyhow!("读取 storage.json 失败: {}", e))?;
    let storage: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| anyhow!("解析 storage.json 失败: {}", e))?;
    let obj = storage
        .as_object()
        .ok_or_else(|| anyhow!("storage.json 顶层不是对象"))?;

    let (dc_key, dc_val) = obj
        .iter()
        .find(|(k, _)| k.starts_with("iCubeAuthInfo://icube-dc:"))
        .ok_or_else(|| anyhow!("storage.json 无 icube-dc 设备密钥键（客户端未安装或版本过旧）"))?;
    let device_id = dc_key
        .trim_start_matches("iCubeAuthInfo://icube-dc:")
        .to_string();
    let raw = dc_val
        .as_str()
        .ok_or_else(|| anyhow!("icube-dc 值不是字符串"))?;
    let plain = crate::crypto::read_storage_value(raw);
    let parsed: serde_json::Value = serde_json::from_str(&plain)
        .map_err(|e| anyhow!("解析 icube-dc 内容失败: {}", e))?;
    let private_key_pem = parsed
        .get("privateKeyPEM")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("icube-dc 缺少 privateKeyPEM"))?
        .trim()
        .to_string();
    let public_key_pem = parsed
        .get("publicKeyPEM")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("icube-dc 缺少 publicKeyPEM"))?
        .trim()
        .to_string();

    // machine_id 取客户端自己的 telemetry.machineId（客户端 ExchangeToken 实测发送该值）
    let machine_id = obj
        .get("telemetry.machineId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            // 兜底：IOPlatformUUID / 注册表 MachineGuid（get_machine_guid 的返回）
            get_machine_guid().unwrap_or_else(|_| Uuid::new_v4().to_string())
        });

    Ok(ClientDeviceIdentity {
        device_id,
        machine_id,
        private_key_pem,
        public_key_pem,
    })
}

/// 读取 Trae 客户端的本机真实 device-id（ahanet/tt_net_config.config）
///
/// 文件内容为键值对格式，device_id 字段形如：
/// `device_id&#*2341316276080873@$*tnc_etag&#*...@$*`
/// 注意：device-id 是所有 Trae 系产品共享的（TraeCode / TraeWork 同一台机器一致），
/// 与机器码（machineid，产品专属）不同。
pub fn get_trae_device_id() -> Result<String> {
    let trae_path = get_trae_data_path()?;
    let config_path = trae_path.join("ahanet").join("tt_net_config.config");

    if !config_path.exists() {
        return Err(anyhow!("Trae 客户端设备配置文件不存在: {}", config_path.display()));
    }

    let content = fs::read_to_string(&config_path)
        .map_err(|e| anyhow!("读取设备配置失败: {}", e))?;

    // 格式: device_id&#*{value}@$*...
    const KEY: &str = "device_id&#*";
    let start = content
        .find(KEY)
        .map(|i| i + KEY.len())
        .ok_or_else(|| anyhow!("未找到 device_id 字段"))?;
    let end = content[start..]
        .find("@$*")
        .map(|i| start + i)
        .ok_or_else(|| anyhow!("device_id 字段格式错误"))?;

    let device_id = content[start..end].trim().to_string();
    if device_id.is_empty() {
        return Err(anyhow!("device_id 为空"));
    }

    Ok(device_id)
}

/// 设置 Trae IDE 的机器码
pub fn set_trae_machine_id(new_id: &str) -> Result<()> {
    let trae_path = get_trae_data_path()?;
    let machine_id_path = trae_path.join("machineid");

    fs::write(&machine_id_path, new_id)
        .map_err(|e| anyhow!("写入 Trae 机器码失败: {}", e))?;

    Ok(())
}

/// 检查 Trae IDE 是否正在运行（Windows，遍历当前变体的所有 exe 名候选）
#[cfg(target_os = "windows")]
pub fn is_trae_running() -> bool {
    let variant = crate::trae_app::current();
    for exe_name in variant.windows_exe_names {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {}", exe_name), "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        match output {
            Ok(out) => {
                let result = String::from_utf8_lossy(&out.stdout);
                if result.contains(exe_name) {
                    return true;
                }
            }
            Err(_) => continue,
        }
    }
    false
}

/// 通过 `ps` 查找命令行包含指定 pattern 的进程 PID 列表（macOS）。
///
/// 不使用 `pgrep -f`：Electron 类应用启动时会继承大量环境变量，导致进程参数列表
/// 超出 pgrep 的读取上限，`pgrep -f <path>` 会漏判主进程（返回未运行），
/// 进而导致切换账号时 kill_trae 提前返回、客户端未关闭重启、状态与实际脱节。
/// `ps -axo pid=,command=` 无此限制，能可靠拿到主进程路径。
#[cfg(target_os = "macos")]
fn find_pids_by_pattern(pattern: &str) -> Vec<i32> {
    let output = match Command::new("ps").args(["-axo", "pid=,command="]).output() {
        Ok(o) => o,
        Err(_) => return vec![],
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut pids = Vec::new();
    for line in text.lines() {
        if line.contains(pattern) {
            if let Some(pid_str) = line.trim().split_whitespace().next() {
                if let Ok(pid) = pid_str.parse::<i32>() {
                    pids.push(pid);
                }
            }
        }
    }
    pids
}

#[cfg(target_os = "macos")]
pub fn is_trae_running() -> bool {
    // 用 ps 匹配当前目标应用的进程路径（任一候选模式命中即视为运行中）
    for pattern in crate::trae_app::current().process_patterns {
        if !find_pids_by_pattern(pattern).is_empty() {
            return true;
        }
    }
    false
}

/// 关闭 Trae IDE 进程（Windows，遍历当前变体的所有 exe 名候选）
#[cfg(target_os = "windows")]
pub fn kill_trae() -> Result<()> {
    let variant = crate::trae_app::current();
    if !is_trae_running() {
        println!("[INFO] Trae IDE 未运行");
        return Ok(());
    }

    println!("[INFO] 正在关闭 Trae IDE ({})...", variant.display_name);

    let mut any_killed = false;

    // 先尝试优雅关闭所有候选 exe
    for exe_name in variant.windows_exe_names {
        let _ = Command::new("taskkill")
            .args(["/IM", exe_name])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        any_killed = true;
    }

    // 等待一小段时间
    std::thread::sleep(std::time::Duration::from_millis(800));

    // 如果还在运行，强制关闭
    if is_trae_running() {
        println!("[INFO] 优雅关闭失败，正在强制关闭...");
        for exe_name in variant.windows_exe_names {
            let _ = Command::new("taskkill")
                .args(["/F", "/IM", exe_name, "/T"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }

        // 再等待一下
        std::thread::sleep(std::time::Duration::from_millis(1200));
    }

    if is_trae_running() {
        return Err(anyhow!("无法关闭 Trae IDE，请手动关闭后重试"));
    }

    if any_killed {
        println!("[INFO] Trae IDE 已关闭");
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn kill_trae() -> Result<()> {
    if !is_trae_running() {
        println!("[INFO] Trae IDE 未运行");
        return Ok(());
    }

    let variant = crate::trae_app::current();
    println!("[INFO] 正在关闭 {}...", variant.display_name);

    // 使用 osascript 优雅关闭 Trae 应用（逐个尝试变体名称候选）
    for name in variant.osascript_names {
        let quit_script = format!("tell application \"{}\" to quit", name);
        let _ = Command::new("osascript")
            .args(["-e", &quit_script])
            .output();
    }

    // 等待一小段时间
    std::thread::sleep(std::time::Duration::from_millis(1500));

    // 如果还在运行，强制关闭（逐个尝试变体路径模式，用 ps 取 PID 后 kill -9）
    if is_trae_running() {
        println!("[INFO] 优雅关闭失败，正在强制关闭...");
        for pattern in variant.process_patterns {
            for pid in find_pids_by_pattern(pattern) {
                let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
            }
        }

        // 再等待一下
        std::thread::sleep(std::time::Duration::from_millis(1000));
    }

    if is_trae_running() {
        return Err(anyhow!("无法关闭 Trae IDE，请手动关闭后重试"));
    }

    println!("[INFO] Trae IDE 已关闭");
    Ok(())
}

/// 检查指定 Trae 客户端变体是否正在运行（macOS）
#[cfg(target_os = "macos")]
pub fn is_trae_running_for_variant(variant: &crate::trae_app::TraeAppVariant) -> bool {
    for pattern in variant.process_patterns {
        if !find_pids_by_pattern(pattern).is_empty() {
            return true;
        }
    }
    false
}

/// 关闭指定 Trae 客户端变体（macOS）
#[cfg(target_os = "macos")]
pub fn kill_trae_for_variant(variant: &crate::trae_app::TraeAppVariant) -> Result<()> {
    if !is_trae_running_for_variant(variant) {
        return Ok(());
    }
    println!("[INFO] 正在关闭 {}...", variant.display_name);
    for name in variant.osascript_names {
        let quit_script = format!("tell application \"{}\" to quit", name);
        let _ = Command::new("osascript")
            .args(["-e", &quit_script])
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    if is_trae_running_for_variant(variant) {
        for pattern in variant.process_patterns {
            for pid in find_pids_by_pattern(pattern) {
                let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1000));
    }
    if is_trae_running_for_variant(variant) {
        return Err(anyhow!("无法关闭 {}", variant.display_name));
    }
    println!("[INFO] {} 已关闭", variant.display_name);
    Ok(())
}

/// 启动指定 Trae 客户端变体（macOS，优先用 bundle path，兜底 open -a）
#[cfg(target_os = "macos")]
pub fn launch_trae_for_variant(variant: &crate::trae_app::TraeAppVariant) -> Result<()> {
    // 优先用 bundle path 直接打开（应用名可能与 .app 文件名不一致）
    for bundle in variant.bundle_paths {
        let path = if bundle.starts_with("~/") {
            let home = std::env::var("HOME").unwrap_or_default();
            bundle.replacen("~", &home, 1)
        } else {
            bundle.to_string()
        };
        if std::path::Path::new(&path).exists() {
            let status = Command::new("open")
                .arg(&path)
                .status()
                .map_err(|e| anyhow!("启动 {} 失败: {}", variant.display_name, e))?;
            if status.success() {
                println!("[INFO] 已启动 {} ({})", variant.display_name, path);
                return Ok(());
            }
        }
    }
    // 兜底：用应用名
    for name in variant.osascript_names {
        let status = Command::new("open")
            .args(["-a", name])
            .status()
            .map_err(|e| anyhow!("启动 {} 失败: {}", variant.display_name, e))?;
        if status.success() {
            println!("[INFO] 已启动 {}", variant.display_name);
            return Ok(());
        }
    }
    Err(anyhow!("无法启动 {}", variant.display_name))
}

// === Windows：变体级进程检测/关闭/启动 ===

/// 检查指定 Trae 客户端变体是否正在运行（Windows）
#[cfg(target_os = "windows")]
pub fn is_trae_running_for_variant(variant: &crate::trae_app::TraeAppVariant) -> bool {
    for exe_name in variant.windows_exe_names {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {}", exe_name), "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match output {
            Ok(out) => {
                let result = String::from_utf8_lossy(&out.stdout);
                if result.contains(exe_name) {
                    return true;
                }
            }
            Err(_) => continue,
        }
    }
    false
}

/// 关闭指定 Trae 客户端变体（Windows）
#[cfg(target_os = "windows")]
pub fn kill_trae_for_variant(variant: &crate::trae_app::TraeAppVariant) -> Result<()> {
    if !is_trae_running_for_variant(variant) {
        return Ok(());
    }
    println!("[INFO] 正在关闭 {}...", variant.display_name);
    for exe_name in variant.windows_exe_names {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", exe_name, "/T"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(1200));
    if is_trae_running_for_variant(variant) {
        return Err(anyhow!("无法关闭 {}", variant.display_name));
    }
    println!("[INFO] {} 已关闭", variant.display_name);
    Ok(())
}

/// 启动指定 Trae 客户端变体（Windows，自动扫描安装路径后 spawn）
#[cfg(target_os = "windows")]
pub fn launch_trae_for_variant(variant: &crate::trae_app::TraeAppVariant) -> Result<()> {
    let exe_path = scan_variant_exe_path(variant)
        .ok_or_else(|| anyhow!("未找到 {} 的安装路径", variant.display_name))?;
    println!("[INFO] 正在启动 {} ({})...", variant.display_name, exe_path.display());
    Command::new(&exe_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| anyhow!("启动 {} 失败: {}", variant.display_name, e))?;
    Ok(())
}

/// Windows 下扫描指定变体的 exe 路径
/// 优先级：注册表 DisplayIcon → 所有盘符 Program Files 精确匹配 → LOCALAPPDATA → USERPROFILE
#[cfg(target_os = "windows")]
fn scan_variant_exe_path(variant: &crate::trae_app::TraeAppVariant) -> Option<PathBuf> {
    // —— 阶段 1：注册表 Uninstall DisplayIcon（最可靠，直接就是 exe 路径）——
    // 注册表 DisplayName 如 "TRAE CN (User)" / "TraeWork CN (User)"，DisplayIcon 就是绝对路径
    if let Some(p) = scan_via_registry(variant) {
        if p.exists() {
            return Some(p);
        }
    }

    // —— 阶段 2：遍历所有盘符的 Program Files 目录（用户可能装在非系统盘）——
    let mut roots: Vec<PathBuf> = Vec::new();

    // 2a) 枚举所有逻辑盘的根目录，查找 Program Files 类目录
    for drive in "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars() {
        let root = PathBuf::from(format!("{}:\\", drive));
        if !root.exists() {
            continue;
        }
        // Program Files (无后缀) 和 Program Files (x86)
        for pf_name in &["Program Files", "Program Files (x86)", "Program Files (X86)"] {
            let pf = root.join(pf_name);
            if pf.exists() {
                roots.push(pf);
            }
        }
    }

    // 2b) 环境变量兜底（通常只有 C 盘）
    for env_var in &["PROGRAMFILES", "PROGRAMFILES(X86)"] {
        if let Ok(p) = std::env::var(env_var) {
            let pb = PathBuf::from(&p);
            if pb.exists() && !roots.contains(&pb) {
                roots.push(pb);
            }
        }
    }

    // 2c) %LOCALAPPDATA%\Programs（NSIS 默认安装位置）
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(&local_appdata).join("Programs"));
    }

    // 2d) %USERPROFILE%\AppData\Local（MSIX / 自定义安装位置）
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        roots.push(PathBuf::from(&userprofile).join("AppData").join("Local"));
    }

    // —— 阶段 3：精确组合匹配 ——
    for root in &roots {
        for dir_name in variant.windows_install_dirs {
            for exe_name in variant.windows_exe_names {
                let p = root.join(dir_name).join(exe_name);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    None
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn is_trae_running() -> bool {
    false
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn kill_trae() -> Result<()> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}

/// 获取 Trae IDE 配置文件路径（按当前客户端变体隔离存储）
/// 文件名示例：trae_path.trae-cn.txt / trae_path.trae-work.txt / trae_path.trae.txt
fn get_trae_config_path() -> Result<PathBuf> {
    let proj_dirs = directories::ProjectDirs::from("com", "marscey", "traejumper")
        .ok_or_else(|| anyhow!("无法获取应用数据目录"))?;
    let config_dir = proj_dirs.config_dir();
    fs::create_dir_all(config_dir)?;
    let variant_key = crate::trae_app::current().key;
    Ok(config_dir.join(format!("trae_path.{}.txt", variant_key)))
}

/// 获取保存的 Trae IDE 路径
pub fn get_saved_trae_path() -> Result<String> {
    let config_path = get_trae_config_path()?;
    if config_path.exists() {
        let path = fs::read_to_string(&config_path)?;
        let path = path.trim().to_string();
        if !path.is_empty() && PathBuf::from(&path).exists() {
            return Ok(path);
        }
    }
    Err(anyhow!("未设置 Trae IDE 路径"))
}

/// 保存 Trae IDE 路径
#[cfg(target_os = "windows")]
pub fn save_trae_path(path: &str) -> Result<()> {
    let exe_path = PathBuf::from(path);
    if !exe_path.exists() {
        return Err(anyhow!("指定的路径不存在"));
    }
    if !path.to_lowercase().ends_with(".exe") {
        return Err(anyhow!("请选择 Trae.exe 文件"));
    }
    let config_path = get_trae_config_path()?;
    fs::write(&config_path, path)?;
    println!("[INFO] 已保存 Trae IDE 路径: {}", path);
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn save_trae_path(path: &str) -> Result<()> {
    let app_path = PathBuf::from(path);
    if !app_path.exists() {
        return Err(anyhow!("指定的路径不存在"));
    }
    // macOS 应用是 .app bundle 目录
    if !path.to_lowercase().ends_with(".app") {
        return Err(anyhow!("请选择 Trae.app 应用程序"));
    }
    let config_path = get_trae_config_path()?;
    fs::write(&config_path, path)?;
    println!("[INFO] 已保存 Trae IDE 路径: {}", path);
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn save_trae_path(_path: &str) -> Result<()> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}

/// 清除保存的 Trae IDE 路径（切换目标客户端且扫描不到新路径时调用，避免串用旧客户端路径）
pub fn clear_saved_trae_path() -> Result<()> {
    let config_path = get_trae_config_path()?;
    fs::write(&config_path, "")?;
    println!("[INFO] 已清除保存的 Trae IDE 路径");
    Ok(())
}

/// 自动扫描 Trae IDE 安装路径（Windows，遍历常见安装位置 + 注册表兜底）
#[cfg(target_os = "windows")]
pub fn scan_trae_path() -> Result<String> {
    let variant = crate::trae_app::current();
    match scan_variant_exe_path(variant) {
        Some(path) => {
            Ok(path.to_string_lossy().to_string())
        }
        None => {
            Err(anyhow!(
                "未找到 {} 的安装路径，请手动设置路径（通常在 C:\\Users\\<你>\\AppData\\Local\\Programs\\TRAE CN\\）",
                variant.display_name
            ))
        }
    }
}

/// 注册表兜底查找 Trae 安装路径（HKLM + HKCU Uninstall 条目）
#[cfg(target_os = "windows")]
fn scan_via_registry(variant: &crate::trae_app::TraeAppVariant) -> Option<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;

    // HKEY_* 常量是 isize 类型
    let uninstall_paths: &[(&str, isize)] = &[
        (r"Software\Microsoft\Windows\CurrentVersion\Uninstall", HKEY_CURRENT_USER),
        (r"Software\Microsoft\Windows\CurrentVersion\Uninstall", HKEY_LOCAL_MACHINE),
        (r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", HKEY_LOCAL_MACHINE),
    ];

    for (sub_path, hive) in uninstall_paths {
        let hive_label = if *hive == HKEY_LOCAL_MACHINE { "HKLM" } else { "HKCU" };
        let root = RegKey::predef(*hive);
        let Ok(uninstall) = root.open_subkey(sub_path) else {
            continue;
        };

        // enum_keys() 直接返回迭代器（不是 Result），里面每个枚举是 io::Result
        for subkey_name in uninstall.enum_keys().flatten() {
            let Ok(subkey) = uninstall.open_subkey(&subkey_name) else {
                continue;
            };

            // 检查 DisplayName 是否匹配变体名
            let display_name: String = subkey
                .get_value("DisplayName")
                .unwrap_or_default();

            if display_name.is_empty() {
                continue;
            }

            // 注册表名称匹配（双重过滤防串）：
            // 1. DisplayName 必须包含某个候选 dir 名
            // 2. 额外要求：DisplayName 带 "(User)" 后缀（Trae 客户端安装程序的统一标记）
            //    或 DisplayName 包含完整的 display_name（国际版 "Trae (User)" 等）
            let has_user_suffix = display_name.contains("(User)");
            let dir_match = variant.windows_install_dirs.iter().any(|d| {
                display_name.contains(d)
            });
            let display_match = display_name.contains(variant.display_name);
            let name_matches = (dir_match || display_match) && (has_user_suffix || dir_match);

            println!(
                "[DEBUG registry]   entry: DisplayName='{}', dir_match={}, display_match={}, has_user_suffix={}, FINAL matches={}",
                display_name, dir_match, display_match, has_user_suffix, name_matches
            );

            if name_matches {
                // 尝试读取 InstallLocation 或 DisplayIcon
                if let Ok(icon_path) = subkey.get_value::<String, _>("DisplayIcon") {
                    let p = PathBuf::from(icon_path.trim_end_matches('"'));
                    if p.exists() {
                        return Some(p);
                    }
                }
                if let Ok(install_loc) = subkey.get_value::<String, _>("InstallLocation") {
                    for exe_name in variant.windows_exe_names {
                        let exe_path = PathBuf::from(&install_loc).join(exe_name);
                        if exe_path.exists() {
                            return Some(exe_path);
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
pub fn scan_trae_path() -> Result<String> {
    // 按当前目标应用的 bundle 名称扫描常见安装位置
    let variant = crate::trae_app::current();
    for path in variant.bundle_paths {
        let expanded = if let Some(rest) = path.strip_prefix("~/") {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest)
        } else {
            PathBuf::from(path)
        };
        if expanded.exists() {
            return Ok(expanded.to_string_lossy().to_string());
        }
    }

    Err(anyhow!(
        "未找到 {}，请手动设置路径",
        variant.display_name
    ))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn scan_trae_path() -> Result<String> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}

/// 打开 Trae IDE
#[cfg(target_os = "windows")]
pub fn open_trae() -> Result<()> {
    let trae_exe = match get_saved_trae_path() {
        Ok(path) => PathBuf::from(path),
        Err(_) => return Err(anyhow!("未设置 Trae IDE 路径，请在设置中配置")),
    };

    if !trae_exe.exists() {
        return Err(anyhow!("Trae IDE 路径无效，请在设置中重新配置"));
    }

    println!("[INFO] 正在启动 Trae IDE: {}", trae_exe.display());

    Command::new(&trae_exe)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| anyhow!("启动 Trae IDE 失败: {}", e))?;

    println!("[INFO] Trae IDE 已启动");
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn open_trae() -> Result<()> {
    let trae_app = match get_saved_trae_path() {
        Ok(path) => PathBuf::from(path),
        Err(_) => {
            // 尝试自动扫描
            match scan_trae_path() {
                Ok(path) => PathBuf::from(path),
                Err(_) => return Err(anyhow!("未设置 Trae IDE 路径，请在设置中配置")),
            }
        }
    };

    if !trae_app.exists() {
        return Err(anyhow!("Trae IDE 路径无效，请在设置中重新配置"));
    }

    println!("[INFO] 正在启动 Trae IDE: {}", trae_app.display());

    Command::new("open")
        .arg("-a")
        .arg(&trae_app)
        .spawn()
        .map_err(|e| anyhow!("启动 Trae IDE 失败: {}", e))?;

    println!("[INFO] Trae IDE 已启动");
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn open_trae() -> Result<()> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}

/// 账号登录信息结构（用于写入 Trae IDE）
#[derive(Debug, Clone)]
pub struct TraeLoginInfo {
    pub token: String,
    pub refresh_token: Option<String>,
    pub user_id: String,
    pub email: String,
    pub username: String,
    pub avatar_url: String,
    pub host: String,
    pub region: String,
    /// Token 真实过期时间（RFC3339）。None 时回退硬编码 14 天（旧版调用方未传时兼容）。
    /// 注意：客户端 verifyStrictTokenInBackground 校验的是 JWT 的 exp claim，
    /// 这个 metadata 仅用于客户端 display 或部分边缘校验——但为避免运维混淆，
    /// 应尽量传入真实过期时间，而非硬编码 14 天。
    pub token_expired_at: Option<String>,
}

/// 将账号登录信息写入 Trae IDE
pub fn write_trae_login_info(info: &TraeLoginInfo) -> Result<()> {
    write_trae_login_info_for_variant(info, None)
}

/// 将账号登录信息写入指定 Trae 客户端变体（variant=None 时使用当前目标客户端）
pub fn write_trae_login_info_for_variant(info: &TraeLoginInfo, variant: Option<&crate::trae_app::TraeAppVariant>) -> Result<()> {
    let variant = variant.unwrap_or_else(|| crate::trae_app::current());
    let trae_path = crate::trae_app::data_dir_of(variant);

    // 确保目录存在
    let storage_dir = trae_path.join("User").join("globalStorage");
    fs::create_dir_all(&storage_dir)
        .map_err(|e| anyhow!("创建目录失败: {}", e))?;

    let storage_path = storage_dir.join("storage.json");

    // 读取现有配置或创建新的
    let mut json: serde_json::Value = if storage_path.exists() {
        let content = fs::read_to_string(&storage_path)
            .map_err(|e| anyhow!("读取 storage.json 失败: {}", e))?;
        serde_json::from_str(&content).unwrap_or(serde_json::json!({}))
    } else {
        serde_json::json!({})
    };

    let obj = json.as_object_mut()
        .ok_or_else(|| anyhow!("storage.json 格式错误"))?;

    // 计算 metadata 中的过期时间：优先使用真实 token 过期时间（避免硬编码 14 天造成
    // JWT 实际过期时间与 metadata 不一致），None 时回退 14 天（旧版调用方兼容）。
    let now = chrono::Utc::now();
    let expired_at_dt = info
        .token_expired_at
        .as_deref()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.with_timezone(&chrono::Utc))
        .unwrap_or_else(|| now + chrono::Duration::days(14));
    let refresh_expired_at = now + chrono::Duration::days(180);

    // 当前目标应用变体（决定 host 与区域格式）
    let region = if variant.is_cn {
        "CN".to_string()
    } else {
        info.region.to_uppercase()
    };

    // 构建 host URL：国内版固定 api.trae.cn，国际版按区域
    let host = if !info.host.is_empty() {
        info.host.clone()
    } else if variant.is_cn {
        "https://api.trae.cn".to_string()
    } else {
        match region.as_str() {
            "US" => "https://api-us-east.trae.ai".to_string(),
            _ => "https://api-sg-central.trae.ai".to_string(),
        }
    };

    // 构建 iCubeAuthInfo（结构对齐国内版 1.107 客户端实测格式）
    let auth_info = serde_json::json!({
        "token": info.token,
        "refreshToken": info.refresh_token.clone().unwrap_or_default(),
        "expiredAt": expired_at_dt.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        "refreshExpiredAt": refresh_expired_at.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        "tokenReleaseAt": now.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        "userId": info.user_id,
        "host": host,
        "userRegion": {
            "region": region,
            "_aiRegion": region
        },
        "account": {
            "username": info.username,
            "iss": "",
            "iat": 0,
            "organization": "",
            "work_country": "",
            "email": info.email,
            "avatar_url": info.avatar_url,
            "description": "",
            "scope": "marscode",
            "loginScope": "trae",
            "storeCountryCode": if variant.is_cn { "" } else { "cn" },
            "storeCountrySrc": "",
            "storeRegion": region,
            "userTag": if variant.is_cn { "cn" } else { "row" },
            "migrateToSG": false
        }
    });

    // 构建 iCubeServerData（明文存储，与客户端实际格式一致，登录后客户端会自行刷新）
    let server_data = serde_json::json!({
        "entitlementInfo": {
            "identityStr": "Free",
            "identity": 0,
            "isPayFreshman": false,
            "isSupportCommercialization": true,
            "hasPackage": false,
            "enableEntitlement": true
        }
    });

    // 写入登录信息：iCubeAuthInfo 按客户端格式加密，iCubeServerData 明文
    let auth_plain = serde_json::to_string(&auth_info).unwrap();
    let auth_stored = crate::crypto::write_storage_value(&auth_plain)
        .unwrap_or_else(|e| {
            println!("[WARN] 加密登录信息失败（回退明文）: {}", e);
            auth_plain.clone()
        });
    obj.insert(
        "iCubeAuthInfo://icube.cloudide".to_string(),
        serde_json::Value::String(auth_stored)
    );
    obj.insert(
        "iCubeServerData://icube.cloudide".to_string(),
        serde_json::Value::String(serde_json::to_string(&server_data).unwrap())
    );

    // 更新 usertag 映射（国内版按 userId 记录区域标签）
    if variant.is_cn {
        let usertag_plain = obj
            .get("iCubeAuthInfo://usertag")
            .and_then(|v| v.as_str())
            .map(|s| crate::crypto::read_storage_value(s))
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_else(|| serde_json::json!({}));
        if let Some(map) = usertag_plain.as_object() {
            let mut new_map = map.clone();
            new_map.insert(info.user_id.clone(), serde_json::json!(region.to_lowercase()));
            if let Ok(plain) = serde_json::to_string(&new_map) {
                if let Ok(enc) = crate::crypto::write_storage_value(&plain) {
                    obj.insert(
                        "iCubeAuthInfo://usertag".to_string(),
                        serde_json::Value::String(enc),
                    );
                }
            }
        }
    }

    // 写回文件
    let new_content = serde_json::to_string_pretty(&json)
        .map_err(|e| anyhow!("序列化 JSON 失败: {}", e))?;
    fs::write(&storage_path, new_content)
        .map_err(|e| anyhow!("写入 storage.json 失败: {}", e))?;

    println!("[INFO] 已写入 Trae IDE 登录信息: {}", info.email);
    Ok(())
}

/// 切换 Trae IDE 到指定账号（替换登录身份；可选是否当作全新设备清理客户端本地数据）
/// `clean_client_data == true` 时清除 state.vscdb / Local State / IndexedDB / Local & Session Storage / Cookies，
/// 该项会同时删除最近项目历史等客户端本地数据，仅供用户显式开启的"新设备登录"场景使用；
/// 默认 false：仅替换登录身份与机器码，保留客户端本地数据。
///
/// `oauth_machine_id`：OAuth 账号签发 refreshToken 时绑定的 MachineID（客户端
/// `telemetry.machineId`）。新版客户端（3.4.20+）自刷 ExchangeToken 时会把
/// `telemetry.machineId` 作为 DeviceInfo.MachineID 发送，存在绑定值时对齐回该值，
/// 避免每次切换随机重置导致客户端设备身份漂移；非 OAuth 账号传 None 维持旧行为。
pub fn switch_trae_account(
    info: &TraeLoginInfo,
    machine_id: Option<&str>,
    oauth_machine_id: Option<&str>,
    clean_client_data: bool,
) -> Result<()> {
    // 0. 先关闭 Trae IDE
    kill_trae()?;

    let trae_path = get_trae_data_path()?;

    // 1. 设置机器码（如果提供则使用，否则生成新的）
    let new_machine_id = match machine_id {
        Some(mid) => mid.to_string(),
        None => generate_machine_guid(),
    };
    let machine_id_path = trae_path.join("machineid");
    fs::write(&machine_id_path, &new_machine_id)
        .map_err(|e| anyhow!("写入 Trae 机器码失败: {}", e))?;
    println!("[INFO] 已设置 Trae 机器码: {}", new_machine_id);

    // 2~9. 可选：当作全新设备清理客户端本地数据
    if clean_client_data {
        // 2. 删除 state.vscdb 数据库（清除旧状态缓存，含最近项目/UI 状态等客户端本地数据）
        let state_db_path = trae_path.join("User").join("globalStorage").join("state.vscdb");
        if state_db_path.exists() {
            let _ = fs::remove_file(&state_db_path);
            println!("[INFO] 已删除 state.vscdb");
        }

        // 3. 删除 state.vscdb.backup
        let state_db_backup_path = trae_path.join("User").join("globalStorage").join("state.vscdb.backup");
        if state_db_backup_path.exists() {
            let _ = fs::remove_file(&state_db_backup_path);
        }

        // 4. 清除 Local State
        let local_state_path = trae_path.join("Local State");
        if local_state_path.exists() {
            let _ = fs::remove_file(&local_state_path);
        }

        // 5. 清除 IndexedDB
        let indexed_db_path = trae_path.join("IndexedDB");
        if indexed_db_path.exists() {
            let _ = fs::remove_dir_all(&indexed_db_path);
        }

        // 6. 清除 Local Storage
        let local_storage_path = trae_path.join("Local Storage");
        if local_storage_path.exists() {
            let _ = fs::remove_dir_all(&local_storage_path);
        }

        // 7. 清除 Session Storage
        let session_storage_path = trae_path.join("Session Storage");
        if session_storage_path.exists() {
            let _ = fs::remove_dir_all(&session_storage_path);
        }

        // 8. 清除 Cookies
        let cookies_path = trae_path.join("Network").join("Cookies");
        if cookies_path.exists() {
            let _ = fs::remove_file(&cookies_path);
            println!("[INFO] 已清除 Cookies");
        }

        // 9. 清除 Cookies-journal
        let cookies_journal_path = trae_path.join("Network").join("Cookies-journal");
        if cookies_journal_path.exists() {
            let _ = fs::remove_file(&cookies_journal_path);
        }
    }

    // 10. 更新 storage.json 中的 telemetry ID 并写入登录信息
    let storage_dir = trae_path.join("User").join("globalStorage");
    fs::create_dir_all(&storage_dir)
        .map_err(|e| anyhow!("创建目录失败: {}", e))?;
    let storage_path = storage_dir.join("storage.json");

    // 读取现有配置或创建新的
    let mut json: serde_json::Value = if storage_path.exists() {
        let content = fs::read_to_string(&storage_path)
            .map_err(|e| anyhow!("读取 storage.json 失败: {}", e))?;
        serde_json::from_str(&content).unwrap_or(serde_json::json!({}))
    } else {
        serde_json::json!({})
    };

    let obj = json.as_object_mut()
        .ok_or_else(|| anyhow!("storage.json 格式错误"))?;

    // 移除旧的登录信息
    obj.remove("iCubeAuthInfo://icube.cloudide");
    obj.remove("iCubeEntitlementInfo://icube.cloudide");
    obj.remove("iCubeServerData://icube.cloudide");
    obj.remove("iCubeAuthInfo://usertag");

    // 更新 telemetry ID
    // OAuth 账号：与签发 refreshToken 时绑定的 MachineID 对齐（客户端自刷 ExchangeToken
    // 会把 telemetry.machineId 作为 MachineID 发送），不再每次切号随机重置；
    // 非 OAuth 账号沿用原逻辑（由机器码派生）。
    let new_telemetry_id = match oauth_machine_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(bound_mid) => {
            println!("[INFO] OAuth 账号 telemetry.machineId 对齐凭证绑定的 MachineID: {}", bound_mid);
            bound_mid.to_string()
        }
        None => format!("{:x}", md5_hash(&new_machine_id)),
    };
    obj.insert("telemetry.machineId".to_string(), serde_json::Value::String(new_telemetry_id));
    obj.insert("telemetry.sqmId".to_string(), serde_json::Value::String(format!("{{{}}}", Uuid::new_v4().to_string().to_uppercase())));
    obj.insert("telemetry.devDeviceId".to_string(), serde_json::Value::String(Uuid::new_v4().to_string()));

    // 写回文件
    let new_content = serde_json::to_string_pretty(&json)
        .map_err(|e| anyhow!("序列化 JSON 失败: {}", e))?;
    fs::write(&storage_path, new_content)
        .map_err(|e| anyhow!("写入 storage.json 失败: {}", e))?;

    // 11. 写入新的登录信息
    write_trae_login_info(info)?;

    println!("[INFO] 已切换 Trae IDE 到账号: {}", info.email);

    // 12. 自动打开 Trae IDE
    if let Err(e) = open_trae() {
        println!("[WARN] 自动打开 Trae IDE 失败: {}", e);
    }

    Ok(())
}

/// 清除 Trae IDE 的登录状态（让 IDE 变成全新安装状态）
pub fn clear_trae_login_state() -> Result<()> {
    let trae_path = get_trae_data_path()?;

    // 1. 生成新的机器码
    let new_machine_id = generate_machine_guid();
    let machine_id_path = trae_path.join("machineid");
    fs::write(&machine_id_path, &new_machine_id)
        .map_err(|e| anyhow!("重置 Trae 机器码失败: {}", e))?;
    println!("[INFO] 已重置 Trae 机器码: {}", new_machine_id);

    // 2. 清除 storage.json 中的登录信息
    let storage_path = trae_path.join("User").join("globalStorage").join("storage.json");
    if storage_path.exists() {
        let content = fs::read_to_string(&storage_path)
            .map_err(|e| anyhow!("读取 storage.json 失败: {}", e))?;

        // 解析 JSON 并移除登录相关字段
        if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(obj) = json.as_object_mut() {
                // 移除登录相关字段
                obj.remove("iCubeAuthInfo://icube.cloudide");
                obj.remove("iCubeEntitlementInfo://icube.cloudide");
                obj.remove("iCubeServerData://icube.cloudide");
                obj.remove("iCubeAuthInfo://usertag");

                // 重置遥测 ID
                let new_telemetry_id = format!("{:x}", md5_hash(&new_machine_id));
                obj.insert("telemetry.machineId".to_string(), serde_json::Value::String(new_telemetry_id));
                obj.insert("telemetry.sqmId".to_string(), serde_json::Value::String(format!("{{{}}}", Uuid::new_v4().to_string().to_uppercase())));
                obj.insert("telemetry.devDeviceId".to_string(), serde_json::Value::String(Uuid::new_v4().to_string()));

                // 写回文件
                let new_content = serde_json::to_string_pretty(&json)
                    .map_err(|e| anyhow!("序列化 JSON 失败: {}", e))?;
                fs::write(&storage_path, new_content)
                    .map_err(|e| anyhow!("写入 storage.json 失败: {}", e))?;
                println!("[INFO] 已清除 storage.json 中的登录信息");
            }
        }
    }

    // 3. 删除 state.vscdb 数据库（包含更多登录状态）
    let state_db_path = trae_path.join("User").join("globalStorage").join("state.vscdb");
    if state_db_path.exists() {
        fs::remove_file(&state_db_path)
            .map_err(|e| anyhow!("删除 state.vscdb 失败: {}", e))?;
        println!("[INFO] 已删除 state.vscdb");
    }

    // 4. 删除 state.vscdb.backup
    let state_db_backup_path = trae_path.join("User").join("globalStorage").join("state.vscdb.backup");
    if state_db_backup_path.exists() {
        let _ = fs::remove_file(&state_db_backup_path);
        println!("[INFO] 已删除 state.vscdb.backup");
    }

    // 5. 清除 Local State 中的加密密钥
    let local_state_path = trae_path.join("Local State");
    if local_state_path.exists() {
        let _ = fs::remove_file(&local_state_path);
        println!("[INFO] 已删除 Local State");
    }

    // 6. 清除 IndexedDB（可能包含登录缓存）
    let indexed_db_path = trae_path.join("IndexedDB");
    if indexed_db_path.exists() {
        let _ = fs::remove_dir_all(&indexed_db_path);
        println!("[INFO] 已清除 IndexedDB");
    }

    // 7. 清除 Local Storage
    let local_storage_path = trae_path.join("Local Storage");
    if local_storage_path.exists() {
        let _ = fs::remove_dir_all(&local_storage_path);
        println!("[INFO] 已清除 Local Storage");
    }

    // 8. 清除 Session Storage
    let session_storage_path = trae_path.join("Session Storage");
    if session_storage_path.exists() {
        let _ = fs::remove_dir_all(&session_storage_path);
        println!("[INFO] 已清除 Session Storage");
    }

    // 9. 清除 Cookies
    let cookies_path = trae_path.join("Network").join("Cookies");
    if cookies_path.exists() {
        let _ = fs::remove_file(&cookies_path);
        println!("[INFO] 已清除 Cookies");
    }

    Ok(())
}

/// 简单的 MD5 哈希（用于生成 telemetry.machineId 格式）
fn md5_hash(input: &str) -> u128 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    input.hash(&mut hasher);
    let h1 = hasher.finish();

    let mut hasher2 = DefaultHasher::new();
    format!("{}{}", input, h1).hash(&mut hasher2);
    let h2 = hasher2.finish();

    ((h1 as u128) << 64) | (h2 as u128)
}

// macOS 平台实现
#[cfg(target_os = "macos")]
pub fn get_machine_guid() -> Result<String> {
    // 使用 ioreg 命令读取 IOPlatformUUID
    let output = Command::new("ioreg")
        .args(["-rd1", "-c", "IOPlatformExpertDevice"])
        .output()
        .map_err(|e| anyhow!("执行 ioreg 失败: {}", e))?;
    
    let stdout = String::from_utf8_lossy(&output.stdout);
    
    // 解析 IOPlatformUUID
    for line in stdout.lines() {
        if line.contains("IOPlatformUUID") {
            // 格式: "IOPlatformUUID" = "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"
            if let Some(uuid) = line.split('"').nth(3) {
                return Ok(uuid.to_string());
            }
        }
    }
    
    Err(anyhow!("无法获取 IOPlatformUUID"))
}

#[cfg(target_os = "macos")]
pub fn set_machine_guid(_new_guid: &str) -> Result<()> {
    // macOS 无法修改系统 UUID
    Err(anyhow!("macOS 不支持修改系统机器码"))
}

#[cfg(target_os = "macos")]
pub fn reset_machine_guid() -> Result<String> {
    // macOS 无法重置系统 UUID
    Err(anyhow!("macOS 不支持重置系统机器码"))
}

// 非 Windows/macOS 平台的占位实现
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn get_machine_guid() -> Result<String> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn set_machine_guid(_new_guid: &str) -> Result<()> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn reset_machine_guid() -> Result<String> {
    Err(anyhow!("此功能仅支持 Windows 和 macOS 系统"))
}
