import { useEffect } from "react";
import { X } from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { getDict, resolveLanguage } from "../i18n";

export function QuickGuideModal() {
  const { settings, guideModalOpen, setGuideModalOpen } = useWorkbenchStore();
  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);

  useEffect(() => {
    if (!guideModalOpen) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setGuideModalOpen(false);
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [guideModalOpen, setGuideModalOpen]);

  if (!guideModalOpen) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-sm"
      style={{ backgroundColor: "var(--scrim)" }}
      role="dialog"
      aria-modal="true"
      aria-label={t.guideTitle}
      onClick={() => setGuideModalOpen(false)}
    >
      <div
        className="ceramic-card modal-enter w-full max-w-[660px] overflow-hidden"
        style={{ boxShadow: "var(--shadow-ceramic-lg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between border-b px-5 py-3.5"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
        >
          <div className="flex items-center gap-3">
            <div
              className="flex h-10 w-10 items-center justify-center rounded-2xl"
              style={{ backgroundColor: "var(--lime)", color: "var(--lime-ink)" }}
            >
              <img src="/art/pad-guide.svg" alt="" className="h-5 w-5 brightness-0" />
            </div>
            <div>
              <div className="text-[15.5px] font-semibold">{t.guideTitle}</div>
              <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
                {t.guideSubtitle}
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={() => setGuideModalOpen(false)}
            className="ceramic-btn h-8 w-8 p-0"
            aria-label={t.flashClose}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-5">
          <ol className="m-0 grid list-none grid-cols-1 gap-2.5 p-0 sm:grid-cols-2">
            {(t.guideSteps as readonly string[]).map((step, i) => (
              <li
                key={i}
                className="flex gap-3 rounded-2xl border p-3.5 text-[12.5px] leading-relaxed"
                style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-subtle)" }}
              >
                <span
                  className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-lg font-mono-num text-[11px] font-semibold"
                  style={{
                    backgroundColor: i === 5 ? "var(--magenta)" : "var(--lime)",
                    color: i === 5 ? "#ffffff" : "var(--lime-ink)",
                  }}
                >
                  {String(i + 1).padStart(2, "0")}
                </span>
                <span style={{ color: "var(--text-primary)" }}>{step}</span>
              </li>
            ))}
          </ol>

          <p
            className="m-0 rounded-xl border px-3.5 py-2.5 text-[12px] leading-relaxed"
            style={{
              borderColor: "var(--border)",
              backgroundColor: "var(--bg-well)",
              color: "var(--text-secondary)",
            }}
          >
            {t.guideNote}
          </p>

          <div className="flex justify-end">
            <button
              type="button"
              onClick={() => setGuideModalOpen(false)}
              className="ceramic-btn ceramic-btn-lime px-6 py-2 text-[13px]"
            >
              {t.guideDone}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
