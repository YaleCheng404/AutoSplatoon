import { ArrowUpRight, Cpu, Pencil, UploadCloud, WifiOff } from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { api } from "../lib/tauri";
import { formatText, getDict, resolveLanguage } from "../i18n";

export function SampleGallery() {
  const { settings, samples, loadSample, applyLoadedImage, showToast } = useWorkbenchStore();
  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);

  const pickFile = async () => {
    const path = await api.pickImageDialog(t.importImage);
    if (!path) return;
    try {
      const payload = await api.importImagePath(path);
      applyLoadedImage(payload, false);
    } catch (err) {
      showToast(formatText(t.importFailed, { error: String(err) }), "error");
    }
  };

  const sampleText: Record<string, { title: string; desc: string }> = {
    "squid-party": { title: t.sampleSquidPartyTitle, desc: t.sampleSquidPartyDesc },
    "ink-party": { title: t.sampleInkPartyTitle, desc: t.sampleInkPartyDesc },
    "controller-lines": { title: t.sampleControllerLinesTitle, desc: t.sampleControllerLinesDesc },
  };
  const titleFor = (id: string) => (sampleText[id] ?? sampleText["controller-lines"]).title;
  const descFor = (id: string) => (sampleText[id] ?? sampleText["controller-lines"]).desc;

  const featuredSample = samples.find((s) => s.id === "squid-party") ?? samples[0];
  const secondarySamples = samples.filter((s) => s.id !== featuredSample?.id).slice(0, 2);

  return (
    <div className="relative h-full w-full overflow-hidden">
      {/* Subtle clipped Splatoon ambient splash artwork */}
      <img
        src="/art/ink-splash.svg"
        alt=""
        aria-hidden
        className="pointer-events-none absolute -right-14 -top-12 h-72 w-72 select-none"
        style={{ opacity: "var(--splash-opacity)" }}
      />
      <img
        src="/art/splatter-purple.svg"
        alt=""
        aria-hidden
        className="pointer-events-none absolute -bottom-16 -left-14 h-64 w-64 select-none"
        style={{ opacity: "calc(var(--splash-opacity) * 0.7)" }}
      />

      <div className="scroll-isolate relative z-10 flex h-full w-full overflow-x-hidden overflow-y-auto px-5 py-6 sm:px-8 lg:px-12">
        <div className="mx-auto my-auto w-full max-w-[1040px] space-y-6">
          {/* Asymmetric 12-Col Kinetic Hero Row */}
          <div className="grid grid-cols-1 items-stretch gap-5 lg:grid-cols-12">
            <div className="stagger-in flex flex-col justify-center lg:col-span-7">
              <div className="mb-3 flex flex-wrap items-center gap-2">
                <span
                  className="chamfer-badge inline-flex items-center px-3 py-1 font-mono-num text-[11px] font-semibold tracking-wide"
                  style={{
                    backgroundColor: "var(--lime)",
                    color: "var(--lime-ink)",
                  }}
                >
                  {t.galleryEyebrow}
                </span>
                <span
                  className="inline-block h-2 w-2 rounded-full"
                  style={{ backgroundColor: "var(--magenta)" }}
                  aria-hidden
                />
              </div>

              <h1
                className="font-semibold tracking-tight"
                style={{
                  fontSize: "clamp(1.85rem, 3.1vw, 2.45rem)",
                  lineHeight: 1.22,
                  textWrap: "balance",
                  color: "var(--text-primary)",
                }}
              >
                {t.galleryHeading}
              </h1>

              <p
                className="mt-3 max-w-[40em] text-[13.5px] leading-relaxed"
                style={{ color: "var(--text-secondary)", textWrap: "pretty" }}
              >
                {t.gallerySub.split("ESP32-S3").map((part, idx, arr) =>
                  idx < arr.length - 1 ? (
                    <span key={idx}>
                      {part}
                      <span className="whitespace-nowrap">ESP32-S3</span>
                    </span>
                  ) : (
                    <span key={idx}>{part}</span>
                  ),
                )}
              </p>

              <div className="mt-4 flex flex-wrap items-center gap-2">
                {[
                  { Icon: WifiOff, text: t.welcomeCapOffline },
                  { Icon: Pencil, text: t.welcomeCapPixel },
                  { Icon: Cpu, text: t.welcomeCapBoard },
                ].map(({ Icon, text }) => (
                  <span
                    key={text}
                    className="inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-[12px] font-medium"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border)",
                      color: "var(--text-secondary)",
                    }}
                  >
                    <Icon className="h-3.5 w-3.5" style={{ color: "var(--text-primary)" }} />
                    <span>{text}</span>
                  </span>
                ))}
              </div>
            </div>

            {/* Expressive Ceramic Dropzone */}
            <div className="stagger-in lg:col-span-5" style={{ animationDelay: "50ms" }}>
              <button
                type="button"
                onClick={pickFile}
                className="ceramic-sample-tile turf-drop-band group relative flex h-full min-h-[196px] w-full cursor-pointer flex-col items-center justify-center overflow-hidden rounded-[22px] border border-dashed px-6 py-7 text-center"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--lime-line)",
                  boxShadow: "var(--shadow-ceramic-md)",
                }}
              >
                <div
                  className="mb-3.5 flex h-12 w-12 items-center justify-center rounded-2xl transition-transform duration-200 group-hover:scale-105"
                  style={{
                    backgroundColor: "var(--lime)",
                    color: "var(--lime-ink)",
                    boxShadow: "var(--shadow-lime)",
                  }}
                >
                  <UploadCloud className="h-6 w-6" />
                </div>
                <div className="text-[14.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                  {t.dropzoneTitle}
                </div>
                <div className="mt-1.5 font-mono-num text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                  {t.dropzoneHint}
                </div>
              </button>
            </div>
          </div>

          {/* Asymmetric 12-Col Dense Bento Sample Showcase (Zero Voids) */}
          {featuredSample && (
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
              {/* Featured Large Card */}
              <button
                type="button"
                onClick={() => void loadSample(featuredSample.id)}
                title={`${descFor(featuredSample.id)}\n${featuredSample.credit}`}
                className="ceramic-card ceramic-sample-tile stagger-in group flex cursor-pointer flex-col overflow-hidden text-left lg:col-span-7"
                style={{ animationDelay: "95ms" }}
              >
                <div
                  className="relative flex flex-1 items-center justify-center overflow-hidden border-b bg-white p-4"
                  style={{ borderColor: "var(--border)" }}
                >
                  <img
                    src={featuredSample.thumbnailDataUrl}
                    alt={titleFor(featuredSample.id)}
                    className="aspect-[320/120] w-full rounded-lg object-cover transition-transform duration-200 group-hover:scale-[1.02]"
                  />
                  <span
                    className="chamfer-badge absolute left-3 top-3 px-2.5 py-0.5 text-[11px] font-semibold"
                    style={{
                      backgroundColor: "var(--magenta)",
                      color: "#ffffff",
                    }}
                  >
                    {t.featuredSampleTag}
                  </span>
                </div>
                <div
                  className="h-1 w-full shrink-0"
                  style={{
                    backgroundImage:
                      "linear-gradient(90deg, var(--lime) 0%, var(--lime) 72%, var(--magenta) 72%, var(--magenta) 100%)",
                  }}
                  aria-hidden
                />
                <div className="flex items-center justify-between gap-3 px-4 py-3">
                  <div className="min-w-0">
                    <div className="text-[14.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                      {titleFor(featuredSample.id)}
                    </div>
                    <div className="mt-0.5 truncate text-[12px]" style={{ color: "var(--text-muted)" }}>
                      {descFor(featuredSample.id)}
                    </div>
                  </div>
                  <span
                    className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full border transition-colors group-hover:bg-[var(--lime)] group-hover:text-[var(--lime-ink)]"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                    aria-hidden
                  >
                    <ArrowUpRight className="h-4 w-4" />
                  </span>
                </div>
              </button>

              {/* Stacked Secondary Pair */}
              <div className="flex flex-col gap-4 lg:col-span-5">
                {secondarySamples.map((sample, idx) => (
                  <button
                    key={sample.id}
                    type="button"
                    onClick={() => void loadSample(sample.id)}
                    title={`${descFor(sample.id)}\n${sample.credit}`}
                    className="ceramic-card ceramic-sample-tile stagger-in group flex flex-1 cursor-pointer items-center gap-3.5 overflow-hidden p-3 text-left"
                    style={{ animationDelay: `${140 + idx * 45}ms` }}
                  >
                    <div
                      className="w-[46%] shrink-0 overflow-hidden rounded-xl border bg-white p-1.5"
                      style={{ borderColor: "var(--border)" }}
                    >
                      <img
                        src={sample.thumbnailDataUrl}
                        alt={titleFor(sample.id)}
                        className="aspect-[320/120] w-full rounded object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                      />
                    </div>
                    <div className="flex min-w-0 flex-1 items-center justify-between gap-2 pr-1">
                      <div className="min-w-0">
                        <div className="truncate text-[13.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                          {titleFor(sample.id)}
                        </div>
                        <div className="mt-0.5 line-clamp-2 text-[12px] leading-snug" style={{ color: "var(--text-muted)" }}>
                          {descFor(sample.id)}
                        </div>
                      </div>
                      <ArrowUpRight
                        className="h-4 w-4 shrink-0 transition-transform duration-150 group-hover:translate-x-0.5 group-hover:-translate-y-0.5"
                        style={{ color: "var(--text-muted)" }}
                      />
                    </div>
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
