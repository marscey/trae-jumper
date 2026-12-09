import { useState, useCallback } from "react";
import * as api from "../../api";
import type { AccountWithUsage } from "../../types";
import type { AddToastFn } from "../../hooks/useToast";
import type { SetStateFn } from "./types";
import type { UpdateTokenModalState } from "../../hooks/useAppModals";
import { recordTraeCheckinStatus } from "../../hooks/useAccountsData";

interface UseTokenActionsParams {
  accounts: AccountWithUsage[];
  setAccounts: SetStateFn<AccountWithUsage[]>;
  markTokenExpired: (accountId: string, err: any) => void;
  addToast: AddToastFn;
  setUpdateTokenModal: SetStateFn<UpdateTokenModalState | null>;
}

/**
 * Token 相关操作：单账号数据刷新、cookies 手动续签、
 * 「续签并写回客户端」、更新 Token。
 */
export function useTokenActions({
  accounts,
  setAccounts,
  markTokenExpired,
  addToast,
  setUpdateTokenModal,
}: UseTokenActionsParams) {
  // 刷新中的账号 ID
  const [refreshingIds, setRefreshingIds] = useState<Set<string>>(new Set());
  const [renewingClientIds, setRenewingClientIds] = useState<Set<string>>(new Set());

  // 刷新单个账号
  const handleRefreshAccount = useCallback(async (accountId: string) => {
    // 防止重复刷新
    if (refreshingIds.has(accountId)) {
      return;
    }

    setRefreshingIds((prev) => new Set(prev).add(accountId));

    try {
      const current = accounts.find((a) => a.id === accountId);
      if (current?.platform === "doubao") {
        // 豆包：刷新资料 + 额度概览（D2）+ 签到状态（D10，右键刷新时请求一次，不轮询）
        const [account, quota, checkin] = await Promise.all([
          api.getAccount(accountId).catch(() => null),
          api.getDoubaoQuota(accountId).catch(() => null),
          api.doubaoCheckinStatus(accountId).catch(() => null),
        ]);
        setAccounts((prev) =>
          prev.map((a) =>
            a.id === accountId
              ? { ...a, ...(account || {}), doubao_quota: quota, ...(checkin ? { doubao_checkin: checkin } : {}) }
              : a
          )
        );
        addToast("success", "数据刷新成功");
        return;
      }
      const [account, usage, credits, checkin] = await Promise.all([
        api.getAccount(accountId).catch(() => null),
        api.getAccountUsage(accountId),
        api.getAccountCredits(accountId).catch(() => null),
        // 手动刷新时同步刷新签到状态（不受每日缓存限制），
        // 避免用户已在 TRAE 客户端签到、TJ 侧仍显示未签到
        api.checkinStatus(accountId).catch(() => null),
      ]);
      setAccounts((prev) =>
        prev.map((a) =>
          a.id === accountId
            ? { ...a, ...(account || {}), usage, credits, ...(checkin ? { checkin_status: checkin } : {}) }
            : a
        )
      );
      if (checkin) recordTraeCheckinStatus(accountId, checkin);
      addToast("success", "数据刷新成功");
    } catch (err: any) {
      markTokenExpired(accountId, err);
      addToast("error", err.message || "刷新失败");
    } finally {
      setRefreshingIds((prev) => {
        const next = new Set(prev);
        next.delete(accountId);
        return next;
      });
    }
  }, [refreshingIds, accounts, setAccounts, markTokenExpired, addToast]);

  // 手动续签 Token：调用后端 refresh_token（cookies 续签），成功后刷新账号数据
  const handleManualRefreshToken = useCallback(async (accountId: string) => {
    if (refreshingIds.has(accountId)) return;
    setRefreshingIds((prev) => new Set(prev).add(accountId));
    try {
      await api.refreshToken(accountId);
      addToast("success", "Token 续签成功");
      // 续签成功后刷新该账号数据（token、积分、用量）
      await handleRefreshAccount(accountId);
    } catch (err: any) {
      addToast("error", err.message || "续签失败");
    } finally {
      setRefreshingIds((prev) => {
        const next = new Set(prev);
        next.delete(accountId);
        return next;
      });
    }
  }, [refreshingIds, handleRefreshAccount, addToast]);

  // 手动「续签并写回客户端」：立即 GetUserToken 续签写入客户端 storage.json（不经 cookies 续签守卫，不重启客户端）
  const handleRenewClientToken = useCallback(async (accountId: string) => {
    if (renewingClientIds.has(accountId)) return;
    setRenewingClientIds((prev) => new Set(prev).add(accountId));
    try {
      const msg = await api.renewTokenAndWriteClient(accountId);
      addToast("success", msg || "已续签并写回客户端");
      // 写回后刷新该账号数据（token、续签时间等）
      await handleRefreshAccount(accountId);
    } catch (err: any) {
      addToast("error", err.message || "续签并写回客户端失败");
    } finally {
      setRenewingClientIds((prev) => {
        const next = new Set(prev);
        next.delete(accountId);
        return next;
      });
    }
  }, [renewingClientIds, handleRefreshAccount, addToast]);

  // 更新 Token
  const handleUpdateToken = useCallback(async (accountId: string, token: string) => {
    try {
      await api.updateAccountToken(accountId, token);
      addToast("success", "Token 更新成功，账号数据已刷新");
      // 更新 Token 后刷新该账号数据（与右击"刷新数据"同一逻辑：状态标签、用量、积分）
      await handleRefreshAccount(accountId);
    } catch (err: any) {
      throw err; // 让弹窗显示错误
    }
  }, [handleRefreshAccount, addToast]);

  // 打开更新 Token 弹窗
  const handleOpenUpdateToken = useCallback((accountId: string) => {
    const account = accounts.find((a) => a.id === accountId);
    if (account) {
      setUpdateTokenModal({
        accountId,
        accountName: account.email || account.name,
      });
    }
  }, [accounts, setUpdateTokenModal]);

  return {
    refreshingIds,
    renewingClientIds,
    handleRefreshAccount,
    handleManualRefreshToken,
    handleRenewClientToken,
    handleUpdateToken,
    handleOpenUpdateToken,
  };
}
