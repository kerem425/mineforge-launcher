import { AlertTriangle, X } from "lucide-react";

interface ErrorBannerProps {
  message: string;
  onClose: () => void;
}

export default function ErrorBanner({ message, onClose }: ErrorBannerProps) {
  return (
    <div className="mx-8 mb-4 flex items-start gap-3 rounded-xl border border-red-500/30 bg-red-500/10 px-4 py-3 text-sm text-red-200">
      <AlertTriangle className="mt-0.5 size-4 shrink-0 text-red-400" />
      <p className="flex-1 leading-relaxed">{message}</p>
      <button
        type="button"
        onClick={onClose}
        title="Kapat"
        className="rounded-md p-1 text-red-300/70 transition-colors hover:bg-red-500/20 hover:text-red-100"
      >
        <X className="size-4" />
      </button>
    </div>
  );
}
