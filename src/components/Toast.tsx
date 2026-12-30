import { AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { useT } from "@/i18n";
import { useLauncherStore } from "@/store/useLauncherStore";
import type { ToastKind } from "@/types";

/**
 * Sağ altta görünen kısa bildirimler (`store.toasts`).
 *
 * * Metinler **i18n anahtarı** olarak saklanır; dil değişince açık toast'lar
 *   da doğru dile döner.
 * * Otomatik kapanma süresi `pushToast` tarafından belirlenir (başarı/bilgi
 *   4,5 sn, hata 8 sn); `X` ile elle kapatılabilir.
 * * `pointer-events-none` kapsayıcı sayesinde arkadaki arayüz bloke olmaz.
 */
const KIND_STYLES: Record<ToastKind, { box: string; icon: string }> = {
  success: {
    box: "border-forge-500/40 bg-forge-500/10 text-forge-100",
    icon: "text-forge-300",
  },
  error: {
    box: "border-red-500/40 bg-red-500/10 text-red-100",
    icon: "text-red-300",
  },
  info: {
    box: "border-white/10 bg-slate-900/90 text-slate-100",
    icon: "text-slate-300",
  },
};

const KIND_ICONS = {
  success: CheckCircle2,
  error: AlertTriangle,
  info: Info,
} as const;

export default function ToastHost() {
  const t = useT();
  const toasts = useLauncherStore((state) => state.toasts);
  const dismissToast = useLauncherStore((state) => state.dismissToast);

  if (toasts.length === 0) return null;

  return (
    <div
      role="status"
      aria-live="polite"
      className="pointer-events-none fixed inset-x-0 bottom-5 z-50 flex flex-col items-end gap-2 px-6"
    >
      {toasts.map((toast) => {
        const style = KIND_STYLES[toast.kind];
        const Icon = KIND_ICONS[toast.kind];

        return (
          <div
            key={toast.id}
            className={`animate-fade-up pointer-events-auto flex w-full max-w-sm items-start gap-2.5 rounded-xl border px-4 py-3 text-sm shadow-2xl backdrop-blur ${style.box}`}
          >
            <Icon className={`mt-0.5 size-4 shrink-0 ${style.icon}`} />
            <p className="flex-1 leading-relaxed">{t(toast.key, toast.params)}</p>
            <button
              type="button"
              onClick={() => dismissToast(toast.id)}
              title={t("common.close")}
              className="rounded-md p-0.5 opacity-60 transition-opacity hover:opacity-100"
            >
              <X className="size-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
