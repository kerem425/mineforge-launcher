import { LoaderCircle, Search, Sparkles } from "lucide-react";
import { useState } from "react";
import { useLauncherStore } from "@/store/useLauncherStore";

export default function ModsPage() {
  const [query, setQuery] = useState("sodium");
  const searchMods = useLauncherStore((state) => state.searchMods);
  const results = useLauncherStore((state) => state.modrinthResults);
  const isSearching = useLauncherStore((state) => state.isSearchingMods);

  const handleSearch = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!query.trim()) return;
    await searchMods(query.trim());
  };

  return (
    <div className="animate-fade-up space-y-8">
      <header>
        <p className="text-[11px] font-semibold uppercase tracking-[0.35em] text-forge-400">Modrinth</p>
        <h1 className="mt-2 text-3xl font-semibold tracking-tight">Modlar</h1>
        <p className="mt-1.5 max-w-2xl text-sm leading-relaxed text-slate-400">
          Modrinth API'si üzerinden mod arayın. İstekler Rust (`reqwest`) tarafından yapılır, sonuçlar
          doğrudan arayüze aktarılır.
        </p>
      </header>

      <form onSubmit={handleSearch} className="flex gap-2">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-500" />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Mod adı, örn. sodium, create, jei..."
            className="w-full rounded-lg border border-white/10 bg-slate-950/60 py-2.5 pr-3 pl-9 text-sm text-slate-100 outline-none transition-colors placeholder:text-slate-600 focus:border-forge-500/60 focus:ring-2 focus:ring-forge-500/20"
          />
        </div>
        <button
          type="submit"
          disabled={isSearching || query.trim().length === 0}
          className="flex items-center gap-2 rounded-lg bg-forge-500 px-5 text-sm font-semibold text-slate-950 transition-colors hover:bg-forge-400 disabled:cursor-not-allowed disabled:bg-slate-700 disabled:text-slate-400"
        >
          {isSearching ? <LoaderCircle className="size-4 animate-spin" /> : <Search className="size-4" />}
          Ara
        </button>
      </form>

      {!results && !isSearching ? (
        <div className="rounded-2xl border border-dashed border-white/10 bg-white/[0.02] px-6 py-16 text-center">
          <Sparkles className="mx-auto size-8 text-slate-700" />
          <p className="mt-3 text-sm font-medium text-slate-300">Aramaya hazır</p>
          <p className="mx-auto mt-1 max-w-md text-xs leading-relaxed text-slate-500">
            Bir mod adı yazıp "Ara" butonuna basın. Faz 3'te sürüm filtreleri, mod paketleri ve tek tıkla
            kurulum eklenecek.
          </p>
        </div>
      ) : null}

      {results ? (
        <section className="space-y-4">
          <p className="text-xs text-slate-500">
            <span className="font-semibold text-slate-300">{results.totalHits.toLocaleString("tr-TR")}</span> sonuç
            bulundu — ilk {results.hits.length} tanesi gösteriliyor.
          </p>

          <div className="grid gap-3">
            {results.hits.map((project) => (
              <article
                key={project.projectId}
                className="flex items-start gap-4 rounded-xl border border-white/5 bg-white/[0.03] p-4 transition-colors hover:border-forge-500/30"
              >
                <div className="grid size-12 shrink-0 place-items-center overflow-hidden rounded-lg bg-slate-900/80">
                  {project.iconUrl ? (
                    <img src={project.iconUrl} alt="" className="size-12 object-cover" loading="lazy" />
                  ) : (
                    <Sparkles className="size-5 text-slate-600" />
                  )}
                </div>

                <div className="min-w-0 flex-1">
                  <h3 className="truncate text-sm font-semibold text-slate-100">{project.title}</h3>
                  <p className="mt-0.5 line-clamp-2 text-xs leading-relaxed text-slate-400">
                    {project.description}
                  </p>
                  <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-slate-500">
                    <span>{project.downloads.toLocaleString("tr-TR")} indirme</span>
                    {project.author ? <span>· {project.author}</span> : null}
                    {project.categories.slice(0, 3).map((category) => (
                      <span
                        key={category}
                        className="rounded-full bg-white/5 px-2 py-0.5 text-[10px] text-slate-400"
                      >
                        {category}
                      </span>
                    ))}
                  </div>
                </div>
              </article>
            ))}
          </div>
        </section>
      ) : null}
    </div>
  );
}
