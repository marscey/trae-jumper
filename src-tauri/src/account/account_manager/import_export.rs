//! 账号数据导入导出与清空。

use super::*;

impl AccountManager {
    /// 清空所有账号数据
    pub fn clear_all_accounts(&mut self) -> Result<usize> {
        let count = self.store.accounts.len();
        self.store.accounts.clear();
        self.store.active_account_id = None;
        self.store.current_account_id = None;
        self.save_store()?;
        println!("[INFO] 已清空所有账号数据，共删除 {} 个账号", count);
        Ok(count)
    }

    /// 导出账号数据
    /// login_source 采用 AccountBrief 运行时修正后的有效值，而非 Account 原始值：
    /// - oauth_enabled=true → 强制 WebviewOauth（无论 Account.login_source 是什么）
    /// - Unknown + 有 cookies → 推断 WebviewCookie
    pub fn export_accounts(&self) -> Result<String> {
        let export_data: Vec<serde_json::Value> = self.store.accounts.iter().map(|acc| {
            // —— 计算修正后的有效 login_source（与 get_accounts 中 AccountBrief 推导逻辑一致）——
            let effective_source = if acc.oauth_enabled {
                // OAuth 凭证已启用，无论 Account.login_source 原始值是什么，导出值强制修正为 WebviewOauth
                AccountLoginSource::WebviewOauth
            } else if acc.login_source == AccountLoginSource::Unknown {
                // Unknown 按凭证特征推断
                if !acc.cookies.is_empty() { AccountLoginSource::WebviewCookie }
                else { AccountLoginSource::Unknown }
            } else {
                acc.login_source
            };
            serde_json::json!({
                "name": acc.name,
                "email": acc.email,
                "cookies": acc.cookies,
                "user_id": acc.user_id,
                "tenant_id": acc.tenant_id,
                "region": acc.region,
                "plan_type": acc.plan_type,
                "avatar_url": acc.avatar_url,
                "jwt_token": acc.jwt_token,
                "machine_id": acc.machine_id,
                "login_source": effective_source,
                "platform": acc.platform,
                // —— OAuth Native 完整凭证链（v1.0.0 新增，防止导入后 OAuth 账号丢失自管能力）——
                "oauth_enabled": acc.oauth_enabled,
                "oauth_refresh_token": acc.oauth_refresh_token,
                "oauth_refresh_expired_at": acc.oauth_refresh_expired_at,
                "oauth_public_key_pem": acc.oauth_public_key_pem,
                "oauth_private_key_pem": acc.oauth_private_key_pem,
                "oauth_device_id": acc.oauth_device_id,
                "oauth_machine_id": acc.oauth_machine_id,
                "oauth_host": acc.oauth_host,
            })
        }).collect();

        serde_json::to_string_pretty(&export_data)
            .map_err(|e| anyhow!("导出失败: {}", e))
    }

    /// 导入账号数据
    pub async fn import_accounts(&mut self, data: &str) -> Result<usize> {
        let import_data: Vec<serde_json::Value> = serde_json::from_str(data)
            .map_err(|e| anyhow!("JSON 解析失败: {}", e))?;
        let mut imported_count = 0;

        for item in import_data.iter() {
            let token = item.get("jwt_token")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let cookies = item.get("cookies")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let exported_name = item.get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let exported_avatar = item.get("avatar_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let exported_user_id = item.get("user_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let exported_region = item.get("region")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            // 读取导出的来源标记（老格式导出可能没有该字段，默认 Unknown）
            let exported_login_source: AccountLoginSource = item.get("login_source")
                .and_then(|v| serde_json::from_value::<AccountLoginSource>(v.clone()).ok())
                .unwrap_or_default();

            // 读取平台标记（老格式导出无此字段，默认 Trae，保证存量兼容）
            let exported_platform: AccountPlatform = item.get("platform")
                .and_then(|v| serde_json::from_value::<AccountPlatform>(v.clone()).ok())
                .unwrap_or_default();

            // 读取 OAuth Native 完整凭证链（老格式导出可能没有这些字段，默认零值）
            let oauth_enabled = item.get("oauth_enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            let oauth_refresh_token = item.get("oauth_refresh_token").and_then(|v| v.as_str().map(|s| s.to_string()));
            let oauth_refresh_expired_at = item.get("oauth_refresh_expired_at").and_then(|v| v.as_str().map(|s| s.to_string()));
            let oauth_public_key_pem = item.get("oauth_public_key_pem").and_then(|v| v.as_str().map(|s| s.to_string()));
            let oauth_private_key_pem = item.get("oauth_private_key_pem").and_then(|v| v.as_str().map(|s| s.to_string()));
            let oauth_device_id = item.get("oauth_device_id").and_then(|v| v.as_str().map(|s| s.to_string()));
            let oauth_machine_id = item.get("oauth_machine_id").and_then(|v| v.as_str().map(|s| s.to_string()));
            let oauth_host = item.get("oauth_host").and_then(|v| v.as_str().map(|s| s.to_string()));

            // 定位存量账号：优先 (platform, user_id)，回退 (platform, name)。
            // 为什么需要 name 兜底：refresh_account_info 曾用 entitlement 的 user_id 覆盖账号主键，
            // 存量账号的 user_id 可能与导出文件不一致，只按 user_id 匹配会全部落空 → 补丁静默失效。
            let existing_index = self.find_import_target(exported_platform, &exported_user_id, &exported_name);
            let mut created_id: Option<String> = None;

            // 优先使用 Token 添加（Token 方式更稳定，且不依赖 cookies）
            // 存量账号直接进入补丁阶段，不再调用新增接口（避免重复建号 / Token 过期时报错中断）
            let add_success = if existing_index.is_some() {
                true
            } else if !token.is_empty() {
                let cookies_opt = if cookies.is_empty() { None } else { Some(cookies.clone()) };
                let preferred_name = if exported_name.is_empty() { None } else { Some(exported_name.clone()) };
                // 使用导出的来源标记，而不是硬编码 ManualToken
                match self.add_account_by_token(token.clone(), cookies_opt, preferred_name, exported_login_source).await {
                    Ok(acc) => {
                        created_id = Some(acc.id.clone());
                        true
                    }
                    Err(e) => {
                        let err_str = e.to_string();
                        if err_str.contains("已存在") {
                            // 账号已存在，也算导入成功（后续会更新名称 + 来源 + OAuth 字段）
                            true
                        } else {
                            // API 调用失败（如网络不可达、Token 过期等），尝试直接从导出数据创建账号
                            let fallback_user_id = if !exported_user_id.is_empty() {
                                exported_user_id.clone()
                            } else {
                                crate::api::TraeApiClient::parse_jwt_user_id(&token).unwrap_or_default()
                            };
                            if !fallback_user_id.is_empty() {
                                let fallback_tenant_id = item.get("tenant_id")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let mut fallback_account = Account::new(
                                    exported_name.clone(),
                                    item.get("email").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                    cookies.clone(),
                                    fallback_user_id,
                                    fallback_tenant_id,
                                );
                                fallback_account.avatar_url = exported_avatar.clone();
                                fallback_account.region = exported_region.clone();
                                fallback_account.jwt_token = Some(token.clone());
                                // 从 JWT 解析 exp 设置 token_expired_at，避免后台 refresh 误判
                                fallback_account.token_expired_at = crate::api::TraeApiClient::parse_jwt_exp(&token)
                                    .ok()
                                    .and_then(|exp| {
                                        chrono::DateTime::from_timestamp(exp, 0)
                                            .map(|dt| dt.to_rfc3339())
                                    });
                                // 恢复导出的来源标记 + OAuth 凭证链（clone 保留原值供补丁阶段使用）
                                fallback_account.login_source = exported_login_source;
                                fallback_account.oauth_enabled = oauth_enabled;
                                fallback_account.oauth_refresh_token = oauth_refresh_token.clone();
                                fallback_account.oauth_refresh_expired_at = oauth_refresh_expired_at.clone();
                                fallback_account.oauth_public_key_pem = oauth_public_key_pem.clone();
                                fallback_account.oauth_private_key_pem = oauth_private_key_pem.clone();
                                fallback_account.oauth_device_id = oauth_device_id.clone();
                                fallback_account.oauth_machine_id = oauth_machine_id.clone();
                                fallback_account.oauth_host = oauth_host.clone();

                                let already_exists = self.store.accounts.iter().any(|a| a.user_id == fallback_account.user_id && a.platform == fallback_account.platform);
                                if already_exists {
                                    true
                                } else {
                                    created_id = Some(fallback_account.id.clone());
                                    self.store.accounts.push(fallback_account);
                                    if self.store.active_account_id.is_none() {
                                        self.store.active_account_id = Some(self.store.accounts.last().unwrap().id.clone());
                                    }
                                    true
                                }
                            } else {
                                false
                            }
                        }
                    }
                }
            } else if !cookies.is_empty() {
                if exported_platform == AccountPlatform::Doubao {
                    // 豆包账号：纯 Cookie 会话，走豆包新增校验；网络不可达时按导出数据直接落库兜底
                    match self.add_doubao_account(cookies.clone()).await {
                        Ok(acc) => {
                            created_id = Some(acc.id.clone());
                            true
                        }
                        Err(e) => {
                            if e.to_string().contains("已存在") {
                                true
                            } else if !exported_user_id.is_empty() {
                                let mut fallback = Account::new_doubao(
                                    exported_name.clone(),
                                    None,
                                    cookies.clone(),
                                    exported_user_id.clone(),
                                    None,
                                );
                                fallback.avatar_url = exported_avatar.clone();
                                fallback.region = exported_region.clone();
                                let exists = self.store.accounts.iter()
                                    .any(|a| a.platform == AccountPlatform::Doubao && a.user_id == fallback.user_id);
                                if !exists {
                                    created_id = Some(fallback.id.clone());
                                    self.store.accounts.push(fallback);
                                    if self.store.active_account_id.is_none() {
                                        self.store.active_account_id = Some(self.store.accounts.last().unwrap().id.clone());
                                    }
                                }
                                true
                            } else {
                                false
                            }
                        }
                    }
                } else {
                    match self.add_account(cookies.clone()).await {
                        Ok(acc) => {
                            created_id = Some(acc.id.clone());
                            true
                        }
                        Err(e) => {
                            !e.to_string().contains("已存在")
                        }
                    }
                }
            } else {
                false
            };

            // 补丁阶段：统一补全元信息 + OAuth 凭证链 + 凭据覆盖。
            // 目标账号来源：存量命中 → 本次新建 → 再按 (platform, user_id)/(platform, name) 兜底。
            let target_index = existing_index.or_else(|| {
                created_id.as_deref().and_then(|id| {
                    self.store.accounts.iter().position(|a| a.id == id)
                })
            });
            if let Some(acc) = target_index.and_then(|idx| self.store.accounts.get_mut(idx)) {
                if !exported_name.is_empty() {
                    acc.name = exported_name.clone();
                }
                if !exported_avatar.is_empty() {
                    acc.avatar_url = exported_avatar.clone();
                }
                if !exported_region.is_empty() {
                    acc.region = exported_region.clone();
                }
                // 恢复平台标记（老格式导入缺省 Trae）
                acc.platform = exported_platform;
                // 1. 先恢复 OAuth Native 凭证链（只要导出值有任何一个 OAuth 字段，就整体覆盖）
                let has_oauth_in_export = oauth_enabled || oauth_refresh_token.is_some();
                if has_oauth_in_export {
                    acc.oauth_enabled = oauth_enabled;
                    acc.oauth_refresh_token = oauth_refresh_token.clone();
                    acc.oauth_refresh_expired_at = oauth_refresh_expired_at.clone();
                    acc.oauth_public_key_pem = oauth_public_key_pem.clone();
                    acc.oauth_private_key_pem = oauth_private_key_pem.clone();
                    acc.oauth_device_id = oauth_device_id.clone();
                    acc.oauth_machine_id = oauth_machine_id.clone();
                    acc.oauth_host = oauth_host.clone();
                }
                // 2. 凭据覆盖：导入 Token 的 exp 比库里大才覆盖
                //    （保证导入能修复过期账号，又不会用旧导出把仍在自动续签的账号打回旧状态）
                if !token.is_empty() && imported_token_is_newer(acc.jwt_token.as_deref(), &token) {
                    let imported_expired_at = crate::api::TraeApiClient::parse_jwt_exp(&token)
                        .ok()
                        .and_then(|exp| {
                            chrono::DateTime::from_timestamp(exp, 0)
                                .map(|dt| dt.to_rfc3339())
                        });
                    acc.jwt_token = Some(token.clone());
                    acc.token_expired_at = imported_expired_at.clone();
                    if !cookies.is_empty() {
                        acc.cookies = cookies.clone();
                        // 换了另一套 session，重置保活时间戳，避免导入后立刻被判 session 超 12h 而续签
                        acc.last_cookie_renewal_at = Some(chrono::Utc::now().timestamp());
                    }
                    // 导入的 Token 只存在于 TJ，客户端未持有
                    acc.token_shared_with_client = false;
                    acc.updated_at = chrono::Utc::now().timestamp();
                    println!(
                        "[{}] [INFO import] 已用导入 Token 覆盖账号 {}({})，新过期时间 {:?}",
                        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                        acc.name, acc.id, imported_expired_at
                    );
                } else if !token.is_empty() {
                    println!(
                        "[{}] [INFO import] 账号 {}({}) 现有 Token 不早于导入 Token，保留原 Token",
                        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                        acc.name, acc.id
                    );
                } else if exported_platform == AccountPlatform::Doubao
                    && !cookies.is_empty()
                    && acc.cookies != cookies
                {
                    // 豆包纯 Cookie 会话：没有 jwt，直接用导入的 cookies 覆盖
                    acc.cookies = cookies.clone();
                    acc.updated_at = chrono::Utc::now().timestamp();
                }
                // 3. 确保 token_expired_at 被正确解析（所有路径兜底：add_account_by_token / fallback / 已存在账号）
                if acc.token_expired_at.is_none() {
                    if let Some(jwt) = acc.jwt_token.as_deref() {
                        acc.token_expired_at = crate::api::TraeApiClient::parse_jwt_exp(jwt)
                            .ok()
                            .and_then(|exp| {
                                chrono::DateTime::from_timestamp(exp, 0)
                                    .map(|dt| dt.to_rfc3339())
                            });
                    }
                }
                // 4. 再设置 login_source：OAuth 凭证优先修正（对齐 AccountBrief 运行时逻辑）
                if acc.oauth_enabled {
                    acc.login_source = AccountLoginSource::WebviewOauth;
                } else if exported_login_source != AccountLoginSource::Unknown {
                    acc.login_source = exported_login_source;
                }
            }

            if add_success {
                imported_count += 1;
            }
        }

        self.save_store()?;
        Ok(imported_count)
    }

    /// 定位导入目标账号：优先 (platform, user_id)，回退 (platform, name)。
    /// 同名账号多于一个时不猜，返回 None，避免把凭据写到错误账号上。
    fn find_import_target(&self, platform: AccountPlatform, user_id: &str, name: &str) -> Option<usize> {
        if !user_id.is_empty() {
            if let Some(idx) = self
                .store
                .accounts
                .iter()
                .position(|a| a.platform == platform && a.user_id == user_id)
            {
                return Some(idx);
            }
        }
        if !name.is_empty() {
            let mut matches = self
                .store
                .accounts
                .iter()
                .enumerate()
                .filter(|(_, a)| a.platform == platform && a.name == name);
            if let Some((idx, _)) = matches.next() {
                if matches.next().is_none() {
                    return Some(idx);
                }
            }
        }
        None
    }
}

/// 判断导入的 Token 是否比账号当前 Token 更新（按 JWT exp 比较）。
/// 目的：让导入能修复过期账号，同时避免用旧导出把仍在自动续签的账号打回旧状态。
fn imported_token_is_newer(current: Option<&str>, imported: &str) -> bool {
    let imported_exp = crate::api::TraeApiClient::parse_jwt_exp(imported).ok();
    let current_exp = current.and_then(|t| crate::api::TraeApiClient::parse_jwt_exp(t).ok());
    match (imported_exp, current_exp) {
        (Some(new_exp), Some(old_exp)) => new_exp > old_exp,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => current != Some(imported),
    }
}
