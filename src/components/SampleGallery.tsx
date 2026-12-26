import { useRef, useState } from "react";
import { UploadCloud } from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { api, isTauriRuntime } from "../lib/tauri";
import { formatText, getDict, resolveLanguage } from "../i18n";

export function SampleGallery() {
  const { settings, samples, loadSample, applyLoadedImage, showToast } = useWorkbenchStore();
  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);
  const [dragging, setDragging] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const pickFile = async () => {
    if (isTauriRuntime()) {
      const path = await api.pickImageDialog(t.importImage);
      if (!path) return;
      try {
        const payload = await api.importImagePath(path);
        applyLoadedImage(payload, false);
      } catch (err) {
        showToast(formatText(t.importFailed, { error: String(err) }), "error");
      }
    } else {
      fileInputRef.current?.click();
    }
  };

  const handleBrowserFile = async (file: File) => {
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      const payload = await api.importImageBytes(buf, file.name);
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
    <div className="ink-pop-in relative flex h-full w-full flex-col items-center justify-center overflow-y-auto p-5 sm:p-8">
      {/* Decorative ink splatter corners */}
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

      <input
        ref={fileInputRef}
        type="file"
        accept="image/*,.svg"
        className="hidden"
        onChange={(e) => {
          const f = e.target.files?.[0];
          e.target.value = "";
          if (f) void handleBrowserFile(f);
        }}
      />

      <div className="relative z-10 w-full max-w-3xl">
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

        {/* Drag-and-drop dropzone */}
        <button
          type="button"
          onClick={pickFile}
          onDragOver={(e) => {
            e.preventDefault();
            setDragging(true);
          }}
          onDragLeave={() => setDragging(false)}
          onDrop={(e) => {
            e.preventDefault();
            setDragging(false);
            const f = e.dataTransfer.files?.[0];
            if (f) void handleBrowserFile(f);
          }}
          className="mb-6 flex w-full cursor-pointer flex-col items-center justify-center rounded-2xl border-2 border-dashed px-6 py-7 transition-all"
          style={{
            borderColor: dragging ? "var(--ink-lime)" : "var(--ink-purple)",
            backgroundColor: dragging ? "var(--bg-hover)" : "var(--bg-surface)",
            boxShadow: dragging ? "var(--shadow-sticker-lime)" : "var(--shadow-sticker)",
          }}
        >
          <div
            className="mb-2.5 flex h-11 w-11 items-center justify-center rounded-xl border-2"
            style={{
              backgroundColor: dragging ? "var(--ink-lime)" : "var(--ink-purple)",
              borderColor: "#14131d",
              color: dragging ? "#14131d" : "#ffffff",
            }}
          >
            <UploadCloud className="h-6 w-6" />
          </div>
          <div className="text-[14px] font-extrabold">
            {dragging ? t.dropActiveTitle : t.dropzoneTitle}
          </div>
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
  );
}
