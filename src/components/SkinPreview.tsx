import { useEffect, useRef, useState } from "react";
import { RotateCcw, RotateCw, Shirt } from "lucide-react";

/**
 * Minecraft cilt (skin) dokusu 64×64 pikseldir. Karakteri "kâğıt bebek"
 * biçiminde, dokunun ilgili bölgelerinden `background-position` ile kurarız;
 * iki yüz (ön/arka) `rotateY` ile döndürülerek 3B hissi verilir.
 */
type DollPart = {
  key: string;
  /** Karakter kutusu içindeki konum (skin pikseli birimi). */
  left: number;
  top: number;
  width: number;
  height: number;
  /** Dokudaki kaynak koordinatlar (64×64 doku). */
  texX: number;
  texY: number;
  /** Doku yoksa kullanılacak renk. */
  fallbackColor: string;
};

/** Ön yüz parçaları (dokunun ön yüzey koordinatları). */
const FRONT_PARTS: DollPart[] = [
  { key: "head", left: 4, top: 0, width: 8, height: 8, texX: 8, texY: 8, fallbackColor: "#e0ac69" },
  { key: "body", left: 4, top: 8, width: 8, height: 12, texX: 20, texY: 20, fallbackColor: "#3b82f6" },
  { key: "arm-r", left: 0, top: 8, width: 4, height: 12, texX: 44, texY: 20, fallbackColor: "#2563eb" },
  { key: "arm-l", left: 12, top: 8, width: 4, height: 12, texX: 36, texY: 52, fallbackColor: "#2563eb" },
  { key: "leg-r", left: 4, top: 20, width: 4, height: 12, texX: 4, texY: 20, fallbackColor: "#1e3a8a" },
  { key: "leg-l", left: 8, top: 20, width: 4, height: 12, texX: 20, texY: 52, fallbackColor: "#1e3a8a" },
];

/** Arka yüz parçaları (dokunun arka yüzey koordinatları). */
const BACK_PARTS: DollPart[] = [
  { key: "head", left: 4, top: 0, width: 8, height: 8, texX: 24, texY: 8, fallbackColor: "#c98d52" },
  { key: "body", left: 4, top: 8, width: 8, height: 12, texX: 32, texY: 20, fallbackColor: "#2f6fd0" },
  { key: "arm-r", left: 0, top: 8, width: 4, height: 12, texX: 52, texY: 20, fallbackColor: "#1e56b8" },
  { key: "arm-l", left: 12, top: 8, width: 4, height: 12, texX: 44, texY: 52, fallbackColor: "#1e56b8" },
  { key: "leg-r", left: 4, top: 20, width: 4, height: 12, texX: 12, texY: 20, fallbackColor: "#172554" },
  { key: "leg-l", left: 8, top: 20, width: 4, height: 12, texX: 28, texY: 52, fallbackColor: "#172554" },
];

/** 1 skin pikselinin ekrandaki karşılığı (px). */
const UNIT = 6;

/**
 * `http://textures.minecraft.net/...` → `https://...`
 *
 * WebView2 sayfası güvenli bağlamda açıldığı için karışık içerik (mixed content)
 * engellenir; Mojang aynı dokuları HTTPS üzerinden de sunar.
 */
export const normalizeSkinUrl = (url: string | null | undefined): string | null => {
  const trimmed = url?.trim();
  if (!trimmed) return null;

  if (trimmed.startsWith("http://textures.minecraft.net")) {
    return trimmed.replace("http://", "https://");
  }

  return trimmed;
};

interface SkinPreviewProps {
  skinUrl: string | null;
  /** Erişilebilirlik/etiket için kullanıcı adı. */
  username?: string;
}

export default function SkinPreview({ skinUrl, username }: SkinPreviewProps) {
  const textureUrl = normalizeSkinUrl(skinUrl);

  const [status, setStatus] = useState<"loading" | "loaded" | "failed">("loading");
  const [angle, setAngle] = useState(0);
  const [autoRotate, setAutoRotate] = useState(true);
  const [dragging, setDragging] = useState(false);

  const dragRef = useRef<{ lastX: number; startAngle: number } | null>(null);

  // Doku yüklenebiliyor mu? (Hatalı/boş URL → CSS fallback).
  useEffect(() => {
    if (!textureUrl) {
      setStatus("failed");
      return;
    }

    let cancelled = false;
    setStatus("loading");

    const image = new Image();
    image.onload = () => {
      if (!cancelled) setStatus("loaded");
    };
    image.onerror = () => {
      if (!cancelled) setStatus("failed");
    };
    image.src = textureUrl;

    return () => {
      cancelled = true;
      image.onload = null;
      image.onerror = null;
    };
  }, [textureUrl]);

  // Otomatik dönüş (sürükleme sırasında duraklar).
  useEffect(() => {
    if (!autoRotate || dragging) return;

    const timer = window.setInterval(() => {
      setAngle((value) => (value + 3) % 360);
    }, 60);

    return () => window.clearInterval(timer);
  }, [autoRotate, dragging]);

  const handlePointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    dragRef.current = { lastX: event.clientX, startAngle: angle };
    setDragging(true);
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const handlePointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current) return;
    const delta = event.clientX - dragRef.current.lastX;
    setAngle(dragRef.current.startAngle + delta * 0.8);
  };

  const endDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current) return;
    dragRef.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  const hasTexture = status === "loaded" && textureUrl !== null;

  const partStyle = (part: DollPart): React.CSSProperties => ({
    position: "absolute",
    left: part.left * UNIT,
    top: part.top * UNIT,
    width: part.width * UNIT,
    height: part.height * UNIT,
    backgroundColor: hasTexture ? undefined : part.fallbackColor,
    backgroundImage: hasTexture ? `url(${textureUrl})` : undefined,
    backgroundSize: `${64 * UNIT}px ${64 * UNIT}px`,
    backgroundPosition: `-${part.texX * UNIT}px -${part.texY * UNIT}px`,
    backgroundRepeat: "no-repeat",
    imageRendering: "pixelated",
  });

  const faceStyle = (back: boolean): React.CSSProperties => ({
    position: "absolute",
    inset: 0,
    backfaceVisibility: "hidden",
    transform: back ? "rotateY(180deg)" : undefined,
  });

  return (
    <div className="rounded-2xl border border-white/5 bg-white/[0.03] p-4">
      <div className="mb-3 flex items-center gap-2">
        <div className="grid size-8 place-items-center rounded-lg bg-forge-500/15 text-forge-300">
          <Shirt className="size-4" />
        </div>
        <div className="min-w-0">
          <p className="text-xs font-semibold text-slate-200">Cilt Önizleme</p>
          <p className="truncate text-[10px] text-slate-500">
            {username ? username : "Karakter"} · sürükleyerek döndür
          </p>
        </div>

        <div className="ml-auto flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => setAutoRotate((value) => !value)}
            title={autoRotate ? "Otomatik dönüşü kapat" : "Otomatik dönüşü aç"}
            className={[
              "rounded-lg border p-1.5 transition-colors",
              autoRotate
                ? "border-forge-500/40 text-forge-300"
                : "border-white/10 text-slate-500 hover:text-slate-300",
            ].join(" ")}
          >
            <RotateCw className="size-3.5" />
          </button>
          <button
            type="button"
            onClick={() => setAngle(0)}
            title="Başlangıç açısına dön"
            className="rounded-lg border border-white/10 p-1.5 text-slate-500 transition-colors hover:text-slate-300"
          >
            <RotateCcw className="size-3.5" />
          </button>
        </div>
      </div>

      <div
        className="flex h-[214px] touch-none items-center justify-center overflow-hidden rounded-xl bg-slate-950/50"
        style={{ perspective: "620px", cursor: dragging ? "grabbing" : "grab" }}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
        role="img"
        aria-label={`${username ?? "Karakter"} cilt önizlemesi`}
      >
        <div
          style={{
            width: 16 * UNIT,
            height: 32 * UNIT,
            position: "relative",
            transformStyle: "preserve-3d",
            transform: `rotateY(${angle}deg)`,
            transition: dragging ? "none" : "transform 60ms linear",
          }}
        >
          {/* Ön yüz */}
          <div style={faceStyle(false)}>
            {FRONT_PARTS.map((part) => (
              <div key={`f-${part.key}`} style={partStyle(part)} />
            ))}
          </div>

          {/* Arka yüz */}
          <div style={faceStyle(true)}>
            {BACK_PARTS.map((part) => (
              <div key={`b-${part.key}`} style={partStyle(part)} />
            ))}
          </div>
        </div>
      </div>

      <p className="mt-2 text-center text-[10px] text-slate-600">
        {status === "loading"
          ? "Cilt dokusu yükleniyor..."
          : hasTexture
            ? "Microsoft hesabındaki cilt dokusu gösteriliyor."
            : "Varsayılan görünüm — cilt dokusu bulunamadı ya da hesap çevrimdışı."}
      </p>
    </div>
  );
}
