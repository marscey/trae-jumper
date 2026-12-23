import type { DoubaoCheckinCache } from "../types";

/** 本地自然日 YYYY-MM-DD（与后端签到缓存的日期口径一致） */
function todayStr(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/**
 * 豆包签到徽章：只展示「当天」结论——未签到 / 已签到 / 签到失败+N。
 *
 * 豆包签到接口调用即签到，且服务端返回的连续天数无法反映今天是否已签，
 * 所以徽章不做历史展示；连续天数、奖励额度等信息收进悬停提示。
 * 缓存跨天（date 不是今天）自动视为未签到。
 */
export function DoubaoCheckinBadge({ cache }: { cache?: DoubaoCheckinCache | null }) {
  const active = cache && cache.date === todayStr() ? cache : null;

  if (active?.checked_in) {
    const days = active.continuous_days ?? 0;
    const tips = [
      `今日已签到${active.checkin_date ? `（${active.checkin_date}）` : ""}`,
      days > 0 ? `连续 ${days} 天` : "",
      active.reward_amount ? `+${active.reward_amount} 额度` : "",
    ].filter(Boolean);
    return (
      <span className="checkin-tag checked" title={tips.join(" · ")}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" width="10" height="10">
          <path d="M20 6L9 17l-5-5"/>
        </svg>
        已签到
      </span>
    );
  }

  if (active) {
    const suffix = active.fail_count >= 2 ? ` +${active.fail_count}` : "";
    return (
      <span
        className="checkin-tag error"
        title={`签到失败（今日第 ${active.fail_count} 次）：${active.error || "未知错误"}`}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" width="10" height="10">
          <circle cx="12" cy="12" r="9"/>
          <line x1="12" y1="8" x2="12" y2="13"/>
          <line x1="12" y1="16.5" x2="12" y2="16.5"/>
        </svg>
        签到失败{suffix}
      </span>
    );
  }

  return (
    <span className="checkin-tag unchecked" title="今日尚未签到">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" width="10" height="10">
        <rect x="3" y="4" width="18" height="18" rx="2"/>
        <line x1="16" y1="2" x2="16" y2="6"/>
        <line x1="8" y1="2" x2="8" y2="6"/>
        <line x1="3" y1="10" x2="21" y2="10"/>
      </svg>
      未签到
    </span>
  );
}
