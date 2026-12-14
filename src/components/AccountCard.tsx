import type { CheckinConfig, CheckinStatusResult, CreditSummary, DoubaoCheckinView, DoubaoQuotaView, UsageSummary } from "../types";

interface AccountCardProps {
  account: {
    id: string;
    name: string;
    email: string;
    avatar_url: string;
    plan_type: string;
    created_at: number;
    platform?: "trae" | "doubao";
    is_current?: boolean;
    is_client_active?: boolean;
    active_in_clients?: string[];
    has_cookies?: boolean;
    oauth_enabled?: boolean;
    oauth_refresh_expired_at?: string | null;
    oauth_relogin_required?: boolean;
    token_expired_at?: string | null;
    last_cookie_renewal_at?: number | null;
    login_source?: string;
    login_type?: string;
    checkin_status?: CheckinStatusResult;
    /** per-account 自动续签后重启客户端覆盖开关 */
    restart_after_refresh_override?: boolean | null;
    /** 豆包签到状态（仅 doubao 平台） */
    doubao_checkin?: DoubaoCheckinView | null;
  };
  usage: UsageSummary | null;
  credits: CreditSummary | null;
  doubaoQuota: DoubaoQuotaView | null;
  creditsLoading?: boolean;
  selected: boolean;
  onSelect: (id: string) => void;
  onContextMenu: (e: React.MouseEvent, id: string) => void;
  onViewDetail: (id: string) => void;
  onRefresh?: (id: string) => void;
  refreshing?: boolean;
  onRenewClient?: (id: string) => void;
  renewingClient?: boolean;
  /** 全局签到配置（用于 per-account override=null 时推导实际值） */
  checkinConfig?: CheckinConfig | null;
}

// 登录来源展示名（始终显示在账号旁边，不参与 Token 让位推导）
function sourceLabel(src?: string, platform?: string): string {
  switch (src) {
    case "webview_oauth": return "WebView · OAuth自管";
    case "webview_cookie": return "WebView · Cookie自管";
    case "client_import": return platform === "doubao" ? "豆包客户端读取" : "TRAE 客户端读取";
    case "manual_token": return "手动 Token/Cookie";
    default: return "未分类";
  }
}
// 客户端激活类型展示名（仅客户端活跃时显示在"当前"标签里，用于 Token 让位区分）
// Standalone 系列返回空字符串（客户端不活跃，不显示激活类型）
function activationLabel(type?: string): string {
  switch (type) {
    case "native_oauth": return "客户端 OAuth";
    case "injected_oauth": return "TJ OAuth";
    case "injected_cookie": return "TJ Cookie";
    case "injected_client": return "TJ 客户端";
    case "injected_manual": return "TJ 手动 Token";
    default: return ""; // standalone 系列不显示
  }
}
// 来源标签样式（始终显示，中性灰，低饱和不抢状态色）
function sourceTagClass(): string {
  return "login-source-tag";
}

export function AccountCard({ account, usage, credits, doubaoQuota, creditsLoading, selected, onSelect, onContextMenu, onViewDetail, onRefresh, refreshing, onRenewClient, renewingClient, checkinConfig }: AccountCardProps) {
  const isDoubao = account.platform === "doubao";
  const isCredits = !!credits?.is_credits_billing;

  // 将客户端显示名映射为短标签
  const shortClientName = (name: string): string => {
    if (name.includes("TraeCode")) return "TraeCode";
    if (name.includes("TraeWork") || name.includes("SOLO")) return "TraeWork";
    if (name.includes("国际")) return "Trae国际";
    return name;
  };
  const activeClients = (account.active_in_clients || []).map(shortClientName);
  // 激活标签：客户端显示名 · 注入方式（例如 "TRAE CN · 客户端 OAuth"）
  const activationLabelText = activationLabel(account.login_type);
  // 续签重启策略 effective 值：override=null 时跟随全局
  const effectiveRestart = account.restart_after_refresh_override ?? checkinConfig?.auto_restart_after_refresh ?? true;
  const restartLabel = activeClients.length > 0 ? (effectiveRestart ? "重启" : "不重启") : "";
  const currentTagText = activeClients.length > 0
    ? `${activeClients.join(" & ")}${activationLabelText ? ` · ${activationLabelText}` : ""}${restartLabel ? ` · ${restartLabel}` : ""}`
    : "";

  const formatCredits = (v: number) => {
    const n = Number.isFinite(v) ? v : 0;
    return n.toLocaleString("zh-CN", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  };

  // 额度数值：整数不带小数，非整数保留两位
  const formatQuota = (v: number) => {
    const n = Number.isFinite(v) ? v : 0;
    return Number.isInteger(n) ? n.toLocaleString("zh-CN") : n.toFixed(2);
  };

  const formatDate = (timestamp: number) => {
    if (!timestamp) return "-";
    const d = new Date(timestamp * 1000);
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  };

  // 仅日期格式：yyyy-MM-dd（用于"最后到期"）
  const formatDateOnly = (timestamp: number) => {
    if (!timestamp) return "-";
    const d = new Date(timestamp * 1000);
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  };

  // 短格式：MM-dd HH:mm（用于"续签于"）
  const formatShort = (timestamp: number) => {
    if (!timestamp) return "-";
    const d = new Date(timestamp * 1000);
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  };

  // 完整格式：yyyy-MM-dd HH:mm（用于豆包 cookie 续签时间）
  const formatFull = (timestamp: number) => {
    if (!timestamp) return "-";
    const d = new Date(timestamp * 1000);
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  };

  // 计算日期距今天数（负值表示已过期）
  const getDaysLeft = (timestamp: number): number => {
    if (!timestamp) return Number.MAX_SAFE_INTEGER; // 永久/未知视为安全
    const now = Date.now();
    const diff = (timestamp * 1000) - now;
    return Math.ceil(diff / (24 * 60 * 60 * 1000));
  };

  // 根据剩余天数返回颜色类名
  // 已过期 (<0) / 紧急 (0-3) / 临近 (4-7) / 安全 (>7 或 永久)
  const getExpiryClass = (timestamp: number): string => {
    const days = getDaysLeft(timestamp);
    if (days < 0) return "expiry-expired";
    if (days <= 3) return "expiry-urgent";
    if (days <= 7) return "expiry-near";
    return "expiry-safe";
  };

  // token 专用颜色：token 时效为 8 小时（cookies 续签签发），
  // 按小时判断——剩余不足 3 小时才变红，其余绿色
  const getTokenExpiryClass = (timestamp: number): string => {
    if (!timestamp) return "";
    const hoursLeft = (timestamp * 1000 - Date.now()) / (60 * 60 * 1000);
    if (hoursLeft < 0) return "expiry-expired";
    if (hoursLeft < 3) return "expiry-urgent";
    return "expiry-safe";
  };

  const getUsageColor = (pct: number) => {
    if (pct >= 80) return "var(--danger)";
    if (pct >= 50) return "var(--warning)";
    return "var(--success)";
  };

  const tokenStatus = ((): "normal" | "expiring" | "expired" | "unknown" => {
    if (!account.token_expired_at) return "unknown";
    const diffMs = new Date(account.token_expired_at).getTime() - Date.now();
    if (diffMs <= 0) return "expired";
    if (diffMs < 2 * 60 * 60 * 1000) return "expiring";
    return "normal";
  })();

  const statusText = tokenStatus === "expired" ? "已过期" : tokenStatus === "expiring" ? "即将过期" : "正常";
  const statusClass = tokenStatus === "expired" ? "expired" : tokenStatus === "expiring" ? "expiring" : "normal";
  // OAuth 凭证已被服务端作废 → 显示"需重新登录"（优先于过期状态）
  const reloginRequired = !isDoubao && account.oauth_relogin_required === true;
  const finalStatusText = reloginRequired ? "需重新登录" : statusText;
  const finalStatusClass = reloginRequired ? "expired" : statusClass;

  // Token 过期的相对时长描述（仅 expiring/expired 时展示，健康账号保持简洁）
  const expiryHint = ((): string => {
    if (tokenStatus !== "expiring" && tokenStatus !== "expired") return "";
    if (!account.token_expired_at) return "";
    const expiry = new Date(account.token_expired_at).getTime();
    if (isNaN(expiry)) return "";
    const diffMs = expiry - Date.now();
    const absMin = Math.floor(Math.abs(diffMs) / 60000);
    if (absMin < 60) return diffMs >= 0 ? `剩 ${absMin}分钟` : `${absMin}分钟前`;
    const hours = absMin / 60;
    if (hours < 24) return diffMs >= 0 ? `剩 ${hours.toFixed(1)}h` : `${hours.toFixed(1)}h 前`;
    const days = hours / 24;
    return diffMs >= 0 ? `剩 ${days.toFixed(1)}天` : `${days.toFixed(1)}天前`;
  })();
  const expiryTooltip = account.token_expired_at
    ? `过期时间: ${new Date(account.token_expired_at).toLocaleString("zh-CN")}`
    : "无过期时间信息";

  const planLabel = (() => {
    if (isDoubao) return doubaoQuota?.plan_name || account.plan_type || "免费体验";
    const raw = isCredits ? credits?.plan_name || "Credits" : usage?.plan_type || account.plan_type || "Free";
    if (raw && String(raw).toLowerCase() === "free") return "免费";
    return raw;
  })();

  // 豆包额度包：最近到期且仍有剩余的包
  const doubaoNearestExpiry = (() => {
    if (!isDoubao || !doubaoQuota) return null;
    const withLeft = doubaoQuota.packages.filter((p) => p.total_amount > p.used_amount && p.end_time_ms);
    if (withLeft.length === 0) return null;
    withLeft.sort((a, b) => (a.end_time_ms ?? 0) - (b.end_time_ms ?? 0));
    return withLeft[0];
  })();

  // 豆包额度汇总：优先服务端窗口聚合（总量/已用/剩余/百分比），无窗口数据时按额度包求和兜底
  const doubaoAgg = (() => {
    if (!isDoubao || !doubaoQuota) return null;
    const agg = doubaoQuota.aggregate;
    if (agg && agg.total_amount > 0) {
      return {
        total: agg.total_amount,
        used: agg.used_amount,
        left: agg.left_amount,
        hasPackages: true,
        pct: agg.used_percent,
      };
    }
    let total = 0;
    let used = 0;
    for (const p of doubaoQuota.packages) {
      total += Number(p.total_amount) || 0;
      used += Number(p.used_amount) || 0;
    }
    const hasPackages = doubaoQuota.packages.length > 0 && total > 0;
    const pct = total > 0 ? Math.round((used / total) * 100) : 0;
    return { total, used, left: Math.max(0, total - used), hasPackages, pct };
  })();
  const doubaoNearestLeft = doubaoNearestExpiry
    ? Math.max(0, Number(doubaoNearestExpiry.total_amount) - Number(doubaoNearestExpiry.used_amount))
    : 0;
  const doubaoBarColor = doubaoAgg ? getUsageColor(doubaoAgg.pct) : "var(--success)";
  // 豆包最后到期 = 所有额度包中最晚的 end_time_ms
  const doubaoLastExpiryMs = (() => {
    if (!isDoubao || !doubaoQuota) return 0;
    const ends = doubaoQuota.packages.map((p) => p.end_time_ms || 0).filter((v) => v > 0);
    return ends.length ? Math.max(...ends) : 0;
  })();

  const { totalUsed, totalLimit, totalLeft, usagePercent } = isCredits
    ? (() => {
        const used = (credits!.general?.used ?? 0) + (credits!.work_exclusive?.used ?? 0);
        const limit = (credits!.general?.total_limit ?? 0) + (credits!.work_exclusive?.total_limit ?? 0);
        const left = (credits!.general?.left ?? 0) + (credits!.work_exclusive?.left ?? 0);
        const pct = limit > 0 ? Math.round((used / limit) * 100) : 0;
        return { totalUsed: used, totalLimit: limit, totalLeft: left, usagePercent: pct };
      })()
    : (() => {
        const used = usage ? usage.fast_request_used + usage.extra_fast_request_used : 0;
        const limit = usage ? usage.fast_request_limit + usage.extra_fast_request_limit : 0;
        const left = usage ? usage.fast_request_left + usage.extra_fast_request_left : 0;
        const pct = limit > 0 ? Math.round((used / limit) * 100) : 0;
        return { totalUsed: used, totalLimit: limit, totalLeft: left, usagePercent: pct };
      })();

  // 计算最近到期且有剩余的积分明细
  // 注意：只使用 reward_entries 明细 —— 因为只有明细的 expire_time 与剩余(total-used)是一一对应的
  // 大类 general/work_exclusive.nearest_expire_time 指向"该类下最早到期的子笔(可能已用完)"，
  // 而大类 left 是整类总剩余，二者语义不匹配，严禁组合使用，否则会出现
  // "1287.04积分将于 9/2 到期"这种错误（9/2 到期的那笔实际剩余为 0）
  const expiryInfo = (() => {
    if (!isCredits || !credits) return null;

    const entries: Array<{ time: number; left: number }> = [];

    // 奖励积分明细：逐笔到期时间 ↔ 逐笔剩余，语义严格匹配
    for (const e of credits.reward_entries || []) {
      if (e.expire_time) {
        const left = Math.max(0, (e.total ?? 0) - (e.used ?? 0));
        if (left > 0) {
          entries.push({ time: e.expire_time, left });
        }
      }
    }

    if (entries.length === 0) return null;

    // 按到期时间升序排列：最近到期排最前
    entries.sort((a, b) => a.time - b.time);

    return {
      nearest: entries[0],                     // 最近到期（且剩余>0）
      last: entries[entries.length - 1],       // 最远到期（且剩余>0）
    };
  })();

  // 账号总可用积分 = 通用 + Work 专属 + 奖励（用于判断是否"无可用积分"）
  const totalAvailableCredits = isCredits
    ? (totalLeft || 0) + (credits?.reward_total_left ?? 0)
    : 0;

  // 旧配额体系的重置时间
  const resetTime = !isCredits ? (usage?.reset_time || 0) : 0;

  // token/cookie 时间（完整格式 yyyy-MM-dd HH:mm:ss）：
  // token 过期时间 = token_expired_at（RFC3339 字符串，转秒）；
  // 续签时间 = last_cookie_renewal_at（上次用 cookies 续签的秒级时间戳）
  const tokenExpiryTime = account.token_expired_at
    ? Math.floor(new Date(account.token_expired_at).getTime() / 1000)
    : 0;
  const cookieRenewalTime = account.last_cookie_renewal_at || 0;
  // OAuth 长期凭证（refresh_token）到期时间（秒）
  const refreshExpiryTime = account.oauth_enabled && account.oauth_refresh_expired_at
    ? Math.floor(new Date(account.oauth_refresh_expired_at).getTime() / 1000)
    : 0;

  const displayName = account.email || account.name;
  const avatarLetter = (account.email || account.name || "?").charAt(0).toUpperCase();
  const barColor = getUsageColor(usagePercent);

  return (
    <div
      className={`account-card ${selected ? "selected" : ""} ${activeClients.length > 0 && tokenStatus !== "expired" ? "current" : ""} ${tokenStatus === "expired" ? "expired" : ""}`}
      onClick={() => onSelect(account.id)}
      onContextMenu={(e) => onContextMenu(e, account.id)}
    >
      <div className="card-header">
        <div className="card-checkbox" onClick={(e) => e.stopPropagation()}>
          <input
            type="checkbox"
            checked={selected}
            onChange={() => onSelect(account.id)}
          />
        </div>

        <div className="card-avatar">
          {account.avatar_url ? (
            <img src={account.avatar_url} alt={displayName} />
          ) : (
            <div className="avatar-placeholder">{avatarLetter}</div>
          )}
        </div>

        <div className="card-info" onClick={(e) => { e.stopPropagation(); onViewDetail(account.id); }} title="查看详情">
          <div className="card-email">
            {displayName}
            {currentTagText && tokenStatus !== "expired" && (
              <span className="current-tag-inline" title={activeClients.join("、")}>
                {currentTagText}
              </span>
            )}
          </div>
          <div className="card-name">
            {isDoubao ? "豆包账号" : "TRAE 账号"}
            <span
              className={sourceTagClass()}
              title={`登录来源：${sourceLabel(account.login_source, account.platform)}${account.oauth_enabled ? "；OAuth 凭证与客户端共用，在客户端退出此账号会导致凭证失效，需重新授权" : ""}`}
            >
              {sourceLabel(account.login_source, account.platform)}
            </span>
          </div>
        </div>

        <div className="card-badges">
          <span className={`plan-badge ${planLabel.toLowerCase() === "free" ? "free" : ""}`}>
            {planLabel}
          </span>
          <span
            className={`status-tag ${isDoubao ? "normal" : finalStatusClass}`}
            title={isDoubao ? "豆包 Cookie 会话" : reloginRequired ? "OAuth 凭证已被服务端作废（通常是在其他端退出登录），请重新授权登录" : expiryTooltip}
          >
            <span className="status-dot"></span>
            {isDoubao ? "正常" : finalStatusText}
            {!isDoubao && !reloginRequired && expiryHint && <span className="status-hint"> · {expiryHint}</span>}
          </span>
          {/* 续签按钮：cookies 模式或 OAuth 模式都可（豆包账号不参与 Token 续签；
              OAuth 凭证已作废时隐藏——续签只会重复 401，需走重新授权流程） */}
          {onRefresh && !isDoubao && (account.has_cookies || account.oauth_enabled) && !account.is_client_active && !reloginRequired && (
            <button
              className={`refresh-btn ${refreshing ? "loading" : ""}`}
              title={account.oauth_enabled ? "手动续签 Token（ExchangeToken Refresh Flow）" : "手动续签 Token（GetUserToken via cookies）"}
              onClick={(e) => { e.stopPropagation(); onRefresh(account.id); }}
              disabled={refreshing}
            >
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
                <path d="M23 4v6h-6"/>
                <path d="M1 20v-6h6"/>
                <path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/>
              </svg>
              {refreshing ? "续签中" : "续签"}
            </button>
          )}
          {/* 写回客户端按钮：两种模式服务端都会作废旧 access_token → 都需要重启客户端加载新 token */}
          {onRenewClient && !isDoubao && account.is_client_active && (account.has_cookies || account.oauth_enabled) && !reloginRequired && (
            <button
              className={`refresh-btn ${renewingClient ? "loading" : ""}`}
              title="续签并写回客户端（服务端作废旧 token，需重启客户端加载新 token）"
              onClick={(e) => { e.stopPropagation(); onRenewClient(account.id); }}
              disabled={renewingClient}
            >
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
                <path d="M23 4v6h-6"/>
                <path d="M1 20v-6h6"/>
                <path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/>
              </svg>
              {renewingClient ? "写回中" : "写回客户端"}
            </button>
          )}
          {!isDoubao && account.checkin_status && tokenStatus !== "expired" && (
            account.checkin_status.code === 0 ? (
              account.checkin_status.checked_in ? (
                <span className="checkin-tag checked" title="今日已完成签到">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" width="10" height="10">
                    <path d="M20 6L9 17l-5-5"/>
                  </svg>
                  已签到
                </span>
              ) : (
                <span className="checkin-tag unchecked" title="今日尚未签到">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" width="10" height="10">
                    <rect x="3" y="4" width="18" height="18" rx="2"/>
                    <line x1="16" y1="2" x2="16" y2="6"/>
                    <line x1="8" y1="2" x2="8" y2="6"/>
                    <line x1="3" y1="10" x2="21" y2="10"/>
                  </svg>
                  待签到
                </span>
              )
            ) : (
              <span className="checkin-tag error" title={`签到状态获取失败：${account.checkin_status.message}`}>
                签到状态未知
              </span>
            )
          )}
          {isDoubao && account.doubao_checkin && (
            account.doubao_checkin.checked_in ? (
              <span className="checkin-tag checked" title={`已签到 · 连续 ${account.doubao_checkin.continuous_days} 天 · +${account.doubao_checkin.reward_amount} 额度`}>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" width="10" height="10">
                  <path d="M20 6L9 17l-5-5"/>
                </svg>
                已签 {account.doubao_checkin.continuous_days}天
              </span>
            ) : (
              <span className="checkin-tag unchecked" title="今日尚未签到">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" width="10" height="10">
                  <rect x="3" y="4" width="18" height="18" rx="2"/>
                  <line x1="16" y1="2" x2="16" y2="6"/>
                  <line x1="8" y1="2" x2="8" y2="6"/>
                  <line x1="3" y1="10" x2="21" y2="10"/>
                </svg>
                待签到
              </span>
            )
          )}
        </div>
      </div>

      <div className="card-usage">
        {isDoubao ? (
          doubaoQuota ? (
            <>
              <div className="usage-header-row">
                <div className="usage-header-label">
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                    <circle cx="12" cy="12" r="10"/>
                    <path d="M12 6v6l4 2"/>
                  </svg>
                  剩余额度
                </div>
                <div className="usage-header-pct" style={{ color: doubaoBarColor }}>
                  {doubaoAgg?.hasPackages ? `${doubaoAgg.pct}%` : `${doubaoQuota.packages.length} 个额度包`}
                </div>
              </div>
              {doubaoAgg?.hasPackages && (
                <div className="usage-bar">
                  <div
                    className="usage-bar-fill"
                    style={{ width: `${Math.min(doubaoAgg.pct, 100)}%`, background: doubaoBarColor }}
                  />
                </div>
              )}
              <div className="usage-bottom-row">
                <div className="usage-left-group">
                  <span className="usage-left-primary" style={{ color: "var(--success)" }}>
                    {doubaoQuota.total_remaining}
                  </span>
                  {doubaoAgg?.hasPackages && (
                    <>
                      <span className="usage-divider">/</span>
                      <span className="usage-total">{formatQuota(doubaoAgg.total)}</span>
                    </>
                  )}
                </div>
                <div className="usage-right-used">
                  {doubaoAgg?.hasPackages ? (
                    <>已使用 <strong>{formatQuota(doubaoAgg.used)}</strong></>
                  ) : (
                    doubaoQuota.plan_name
                  )}
                </div>
              </div>
            </>
          ) : (
            <div className="usage-loading-placeholder">
              <div className="usage-loading-shimmer" />
              <div className="usage-loading-shimmer short" />
            </div>
          )
        ) : creditsLoading && !credits && !usage ? (
          // 积分数据加载占位，避免显示成"无数据"
          <div className="usage-loading-placeholder">
            <div className="usage-loading-shimmer" />
            <div className="usage-loading-shimmer short" />
          </div>
        ) : (
          <>
            <div className="usage-header-row">
          <div className="usage-header-label">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <circle cx="12" cy="12" r="10"/>
              <path d="M12 6v6l4 2"/>
            </svg>
            积分
          </div>
          <div className="usage-header-pct" style={{ color: barColor }}>{usagePercent}%</div>
        </div>
        <div className="usage-bar">
          <div
            className="usage-bar-fill"
            style={{ width: `${Math.min(usagePercent, 100)}%`, background: barColor }}
          />
        </div>
        <div className="usage-bottom-row">
          <div className="usage-left-group">
            <span className="usage-left-primary" style={{ color: barColor }}>
              {formatCredits(totalLeft)}
            </span>
            <span className="usage-divider">/</span>
            <span className="usage-total">{formatCredits(totalLimit)}</span>
          </div>
          <div className="usage-right-used">
            已使用 <strong>{formatCredits(totalUsed)}</strong>
          </div>
        </div>
          </>
        )}
      </div>

      <div className="card-meta">
        {isDoubao ? (
          <>
            {doubaoNearestExpiry?.end_time_ms ? (
              <span className="meta-item" title={doubaoNearestExpiry.display_name || "最近到期额度包"}>
                <span className="credit-number">{formatQuota(doubaoNearestLeft)}</span>
                额度将于
                <span className={getExpiryClass(Math.floor(doubaoNearestExpiry.end_time_ms! / 1000))}>
                  {formatFull(Math.floor(doubaoNearestExpiry.end_time_ms! / 1000))}
                </span>
                到期，最后到期：
                <span>
                  {doubaoLastExpiryMs > 0 ? formatDateOnly(Math.floor(doubaoLastExpiryMs / 1000)) : "-"}
                </span>
              </span>
            ) : (
              <span className="meta-item">暂无额度包</span>
            )}
            <span className="meta-item-sep">|</span>
            <span className="meta-item" title="cookies 上次续签时间">
              cookie 续签于{" "}
              <span>{cookieRenewalTime ? formatFull(cookieRenewalTime) : "尚未续签"}</span>
            </span>
          </>
        ) : (
          <>
        {isCredits && expiryInfo ? (
          totalAvailableCredits > 0 ? (
            <>
              <span className="meta-item">
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                  <circle cx="12" cy="12" r="10"/>
                  <polyline points="12 6 12 12 16 14"/>
                </svg>
                <span className="credit-number">{formatCredits(expiryInfo.nearest.left)}</span>
                积分将于
                <span className={getExpiryClass(expiryInfo.nearest.time)}>
                  {formatDate(expiryInfo.nearest.time)}
                </span>
                到期
              </span>
              <span className="meta-item-sep">·</span>
              <span className="meta-item">
                最后到期{" "}
                <span>
                  {formatDateOnly(expiryInfo.last.time)}
                </span>
              </span>
            </>
          ) : (
            <>
              <span className="meta-item">
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                  <circle cx="12" cy="12" r="10"/>
                  <path d="M12 6v6l4 2"/>
                </svg>
                <span className="no-available-credits">无可用积分</span>
              </span>
            </>
          )
        ) : !isCredits && resetTime ? (
          <>
            <span className="meta-item">
              重置 {formatDate(resetTime)}
            </span>
          </>
        ) : null}
        <span className="meta-item-sep">|</span>
        <span className="meta-item">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
            <rect x="3" y="11" width="18" height="11" rx="2" ry="2"/>
            <path d="M7 11V7a5 5 0 0 1 10 0v4"/>
          </svg>
          token 将于
          <span className={tokenExpiryTime ? getTokenExpiryClass(tokenExpiryTime) : ""}>
            {tokenExpiryTime ? formatDate(tokenExpiryTime) : "未知"}
          </span>
          过期
        </span>
        <span className="meta-item-sep">·</span>
        {account.oauth_enabled ? (
          <span className="meta-item" title="OAuth refresh_token 长期有效，TraeJumper 自动续签 Access Token">
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" style={{ verticalAlign: "-2px" }}>
              <polyline points="23 4 23 10 17 10"/>
              <polyline points="1 20 1 14 7 14"/>
              <path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/>
            </svg>
            Refresh 有效至{" "}
            <span style={{ color: "var(--color-success, #3ba55d)" }}>
              {refreshExpiryTime ? formatDate(refreshExpiryTime) : "未知"}
            </span>
          </span>
        ) : (
          <span className="meta-item">
            cookie 续签于{" "}
            <span>
              {cookieRenewalTime ? formatShort(cookieRenewalTime) : "尚未续签"}
            </span>
          </span>
        )}
          </>
        )}
      </div>
    </div>
  );
}
