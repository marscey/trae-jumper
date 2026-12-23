import type { ReactNode } from "react";

interface ConfirmModalProps {
  isOpen: boolean;
  title: string;
  /** 支持字符串或自定义 JSX（如带样式的警示块） */
  message: string | ReactNode;
  confirmText?: string;
  cancelText?: string;
  type?: "danger" | "warning" | "info";
  /** 自定义图标（emoji），覆盖 type 默认图标 */
  icon?: string;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmModal({
  isOpen,
  title,
  message,
  confirmText = "确定",
  cancelText = "取消",
  type = "info",
  icon,
  onConfirm,
  onCancel,
}: ConfirmModalProps) {
  if (!isOpen) return null;

  const icons = {
    danger: "🗑️",
    warning: "⚠️",
    info: "ℹ️",
  };

  return (
    <div className="modal-overlay confirm-overlay" onClick={onCancel}>
      <div className={`confirm-modal confirm-${type}`} onClick={(e) => e.stopPropagation()}>
        <div className="confirm-icon">{icon || icons[type]}</div>
        <h3 className="confirm-title">{title}</h3>
        {typeof message === "string" ? (
          <p className="confirm-message">{message}</p>
        ) : (
          <div className="confirm-message">{message}</div>
        )}
        <div className="confirm-actions">
          <button className="confirm-btn cancel" onClick={onCancel}>
            {cancelText}
          </button>
          <button className={`confirm-btn ${type}`} onClick={onConfirm}>
            {confirmText}
          </button>
        </div>
      </div>
    </div>
  );
}
