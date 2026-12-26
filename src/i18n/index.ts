import { zhCN, type TranslationKeys } from "./zh-CN";
import { en } from "./en";
import type { LanguagePreference } from "../lib/types";

export type ResolvedLanguage = "zh-CN" | "en";

export function resolveLanguage(pref: LanguagePreference): ResolvedLanguage {
  if (pref === "zh-CN" || pref === "en") return pref;
  if (typeof navigator !== "undefined") {
    const lang = (navigator.language || "").toLowerCase();
    if (lang.startsWith("zh")) return "zh-CN";
  }
  return "en";
}

export function getDict(lang: ResolvedLanguage) {
  return lang === "zh-CN" ? zhCN : en;
}

export function formatText(template: string, params: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (_, key) =>
    key in params ? String(params[key]) : `{${key}}`,
  );
}

export type { TranslationKeys };
