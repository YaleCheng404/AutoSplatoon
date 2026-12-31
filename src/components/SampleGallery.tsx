import { UploadCloud } from "lucide-react";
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

  const metaFor = (id: string) => {
    if (id === "squid-party") {
      return {
        title: t.sampleSquidPartyTitle,
        desc: t.sampleSquidPartyDesc,
        tilt: "ink-tilt-left",
        badgeColor: "var(--ink-lime)",
      };
    }
    if (id === "ink-party") {
      return {
        title: t.sampleInkPartyTitle,
        desc: t.sampleInkPartyDesc,
        tilt: "ink-tilt-mid",
        badgeColor: "var(--ink-magenta)",
      };
    }
    return {
      title: t.sampleControllerLinesTitle,
      desc: t.sampleControllerLinesDesc,
      tilt: "ink-tilt-right",
      badgeColor: "var(--ink-cyan)",
    };
  };

  return (
    <div className="relative h-full w-full overflow-hidden">
      {/* Decorative ink splatter corners (clipped so they never create scrollbars) */}
      <img
        src="/art/ink-splash.svg"
        alt=""
        aria-hidden
        className="pointer-events-none absolute -right-10 -top-10 h-56 w-56 select-none opacity-15"
      />
      <img
        src="/art/splatter-purple.svg"
        alt=""
        aria-hidden
        className="pointer-events-none absolute -bottom-12 -left-10 h-52 w-52 select-none opacity-15"
      />

      <div className="relative z-10 flex h-full w-full flex-col overflow-x-hidden overflow-y-auto px-5 py-5 sm:px-8 sm:py-6">
        <div className="ink-pop-in mx-auto my-auto w-full max-w-3xl py-1">
        {/* Heading */}
        <div className="mb-5 text-center sm:text-left">
          <span
            className="inline-block rounded-full border-2 px-3 py-0.5 text-[11px] font-black uppercase tracking-wider"
            style={{
              backgroundColor: "var(--ink-lime)",
              borderColor: "#14131d",
              color: "#14131d",
              boxShadow: "2px 2px 0px var(--ink-purple)",
            }}
          >
            {t.galleryEyebrow}
          </span>
          <h1 className="mt-3 text-3xl font-black tracking-tight sm:text-4xl">
            {t.galleryHeading}
          </h1>
          <p className="mt-1.5 max-w-2xl text-[13.5px] font-medium" style={{ color: "var(--text-secondary)" }}>
            {t.gallerySub}
          </p>
        </div>

        <button
          type="button"
          onClick={pickFile}
          className="mb-6 flex w-full cursor-pointer flex-col items-center justify-center rounded-2xl border-2 border-dashed px-6 py-7 transition-all hover:border-[var(--ink-lime)]"
          style={{
            borderColor: "var(--ink-purple)",
            backgroundColor: "var(--bg-surface)",
            boxShadow: "var(--shadow-sticker)",
          }}
        >
          <div
            className="mb-2.5 flex h-11 w-11 items-center justify-center rounded-xl border-2"
            style={{
              backgroundColor: "var(--ink-purple)",
              borderColor: "#14131d",
              color: "#ffffff",
            }}
          >
            <UploadCloud className="h-6 w-6" />
          </div>
          <div className="text-[14px] font-extrabold">{t.dropzoneTitle}</div>
          <div className="mt-0.5 text-[11.5px] font-medium" style={{ color: "var(--text-muted)" }}>
            {t.dropzoneHint}
          </div>
        </button>

        {/* 3 Tilted Splatoon sample cards */}
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          {samples.map((sample) => {
            const m = metaFor(sample.id);
            return (
              <button
                key={sample.id}
                type="button"
                onClick={() => void loadSample(sample.id)}
                title={`${m.desc}\n${sample.credit}`}
                className={`ink-card ink-sample-card ${m.tilt} group flex cursor-pointer flex-col overflow-hidden text-left`}
              >
                <div className="relative overflow-hidden border-b-2 bg-white p-2" style={{ borderColor: "var(--border)" }}>
                  <img
                    src={sample.thumbnailDataUrl}
                    alt={m.title}
                    className="aspect-[320/120] w-full rounded object-cover"
                  />
                  <span
                    className="absolute right-2 top-2 h-2.5 w-2.5 rounded-full border border-[#14131d]"
                    style={{ backgroundColor: m.badgeColor }}
                  />
                </div>
                <div className="px-3 py-2.5">
                  <div className="text-[13.5px] font-extrabold">{m.title}</div>
                  <div className="mt-0.5 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                    {m.desc}
                  </div>
                </div>
              </button>
            );
          })}
        </div>
        </div>
      </div>
    </div>
  );
}
