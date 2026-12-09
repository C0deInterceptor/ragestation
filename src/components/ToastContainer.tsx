import React from "react";
import { AlertCircle, CheckCircle2, Info } from "lucide-react";
import { ToastMessage } from "../types";

interface ToastContainerProps {
  toasts: ToastMessage[];
  onDismiss: (id: string) => void;
}

export const ToastContainer: React.FC<ToastContainerProps> = ({ toasts, onDismiss }) => {
  if (toasts.length === 0) return null;

  return (
    <div className="toast-container">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className={`toast ${toast.type}`}
          onClick={() => onDismiss(toast.id)}
          style={{ cursor: "pointer" }}
        >
          {toast.type === "error" && <AlertCircle size={16} color="var(--danger)" />}
          {toast.type === "success" && <CheckCircle2 size={16} color="var(--success)" />}
          {toast.type === "info" && <Info size={16} color="var(--accent)" />}
          <span>{toast.message}</span>
        </div>
      ))}
    </div>
  );
};
