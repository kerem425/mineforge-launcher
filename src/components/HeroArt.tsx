/**
 * Hero kartının sağ tarafındaki dekoratif illüstrasyon.
 *
 * Minecraft'ın voxel diline gönderme yapan **izometrik küpler** — hiçbir
 * Mojang görseli kullanılmaz, tamamen satır içi SVG'dir (harici istek yok,
 * CSP'yi değiştirmez, mevcut tema tokenlarıyla uyumludur).
 *
 * `pointer-events-none` + `aria-hidden`: süslemedir, etkileşimi engellemez.
 */
export default function HeroArt() {
  return (
    <svg
      aria-hidden
      viewBox="0 0 320 260"
      className="pointer-events-none absolute -bottom-10 -right-4 hidden h-[82%] w-auto opacity-70 select-none lg:block"
      style={{
        // Sol kenar yumuşakça kaybolur: metinle çakışma hissi olmaz.
        maskImage: "linear-gradient(to right, transparent 0%, #000 38%)",
        WebkitMaskImage: "linear-gradient(to right, transparent 0%, #000 38%)",
      }}
      fill="none"
    >
      <defs>
        <linearGradient id="mf-top" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#a78bfa" stopOpacity="0.95" />
          <stop offset="100%" stopColor="#6d28d9" stopOpacity="0.9" />
        </linearGradient>
        <linearGradient id="mf-left" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#4c1d95" stopOpacity="0.95" />
          <stop offset="100%" stopColor="#2e1065" stopOpacity="0.9" />
        </linearGradient>
        <linearGradient id="mf-right" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#6d28d9" stopOpacity="0.9" />
          <stop offset="100%" stopColor="#1e1b4b" stopOpacity="0.9" />
        </linearGradient>
        <linearGradient id="mf-mint" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#6ee7b7" stopOpacity="0.95" />
          <stop offset="100%" stopColor="#059669" stopOpacity="0.85" />
        </linearGradient>
      </defs>

      {/* Arka sıra: büyük bloklar */}
      <g opacity="0.55">
        <polygon points="150,40 210,72 150,104 90,72" fill="url(#mf-top)" />
        <polygon points="90,72 150,104 150,176 90,144" fill="url(#mf-left)" />
        <polygon points="210,72 150,104 150,176 210,144" fill="url(#mf-right)" />
      </g>

      {/* Orta sıra: ana blok + yan blok */}
      <polygon points="232,92 288,121 232,150 176,121" fill="url(#mf-top)" />
      <polygon points="176,121 232,150 232,214 176,185" fill="url(#mf-left)" />
      <polygon points="288,121 232,150 232,214 288,185" fill="url(#mf-right)" />

      {/* Yeşil "çim" bloğu — CTA rengiyle uyumlu tek sıcak vurgu */}
      <polygon points="118,110 168,135 118,160 68,135" fill="url(#mf-mint)" />
      <polygon points="68,135 118,160 118,220 68,195" fill="url(#mf-left)" />
      <polygon points="168,135 118,160 118,220 168,195" fill="url(#mf-right)" />

      {/* Üstte süzülen küçük parçalar */}
      <g opacity="0.7">
        <polygon points="48,48 70,59 48,70 26,59" fill="url(#mf-top)" />
        <polygon points="268,36 286,45 268,54 250,45" fill="url(#mf-mint)" />
        <polygon points="196,20 212,28 196,36 180,28" fill="url(#mf-top)" />
      </g>

      {/* Zemin ışıması */}
      <ellipse cx="176" cy="236" rx="120" ry="16" fill="#8b5cf6" opacity="0.1" />
    </svg>
  );
}
