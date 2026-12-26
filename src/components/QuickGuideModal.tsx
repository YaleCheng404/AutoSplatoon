import { X } from "lucide-react";
import { useWorkbenchStore } from "../store/useWorkbenchStore";
import { getDict, resolveLanguage } from "../i18n";

export function QuickGuideModal() {
  const { settings, guideModalOpen, setGuideModalOpen } = useWorkbenchStore();
  const lang = resolveLanguage(settings.language);
  const t = getDict(lang);

  if (!guideModalOpen) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label={t.guideTitle}
    >
      <div className="ink-card ink-pop-in w-full max-w-[560px] overflow-hidden" style={{ boxShadow: "var(--shadow-panel)" }}>
        <div
          className="flex items-center justify-between border-b-2 px-4 py-3"
          style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-elevated)" }}
        >
          <div className="flex items-center gap-3">
            <div
              className="flex h-10 w-10 items-center justify-center rounded-xl border-2"
              style={{ backgroundColor: "var(--ink-cyan)", borderColor: "#14131d" }}
            >
              <img src="/art/pad-guide.svg" alt="" className="h-6 w-6 brightness-0" />
            </div>
            <div>
              <div className="text-[16px] font-black">{t.guideTitle}</div>
              <div className="text-[11.5px] font-semibold" style={{ color: "var(--text-muted)" }}>
                {t.guideSubtitle}
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={() => setGuideModalOpen(false)}
            className="ink-btn p-1.5"
            aria-label={t.flashClose}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 p-4">
          <ol className="space-y-2">
            {(t.guideSteps as readonly string[]).map((step, i) => (
              <li
                key={i}
                className="flex gap-2.5 rounded-xl border px-3 py-2 text-[12.5px] leading-relaxed"
                style={{ borderColor: "var(--border)", backgroundColor: "var(--bg-input)" }}
              >
                <span
                  className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-md text-[11px] font-black"
                  style={{
                    backgroundColor: i % 2 === 0 ? "var(--ink-purple)" : "var(--ink-lime)",
                    color: i % 2 === 0 ? "#ffffff" : "#14131d",
                  }}
                >
                  {i + 1}
                </span>
                <span style={{ color: "var(--text-primary)" }}>{step}</span>
              </li>
            ))}
          </ol>

          <p className="text-[11.5px] font-semibold" style={{ color: "var(--text-muted)" }}>
            {t.guideNote}
          </p>

          <div className="flex justify-end pt-1">
            <button
              type="button"
              onClick={() => setGuideModalOpen(false)}
              className="ink-btn ink-btn-lime px-5 py-1.5 text-[13px]"
            >
              {t.guideDone}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
