import { zhCN, type TranslationDict, type TranslationKeys } from "./zh-CN";
import { en } from "./en";
import type { LanguagePreference, SerialStateSnapshot } from "../lib/types";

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

export function formatSerialStatus(serial: SerialStateSnapshot, t: TranslationDict): string {
  const detail = serial.statusDetail ?? serial.error ?? "";
  const map: Record<string, string> = {
    restarting: t.serialRestarting,
    connecting: t.serialConnecting,
    connecting_no_reset: t.serialConnectingNoReset,
    ready: t.serialReady,
    ready_no_reset: t.serialReadyNoReset,
    hid_active: t.serialHidActive,
    waiting_pair: t.serialWaitingPair,
    hid_lost: t.serialHidLost,
    timeout: t.serialTimeout,
    timeout_no_reset: t.serialTimeoutNoReset,
    packet_rejected: t.serialPacketRejected,
    open_failed: formatText(t.serialOpenFailed, { detail }),
    reset_failed: formatText(t.serialResetFailed, { detail }),
    reset_release_failed: formatText(t.serialResetReleaseFailed, { detail }),
    write_failed: formatText(t.serialWriteFailed, { detail }),
    serial_error: formatText(t.serialError, { detail }),
  };
  return map[serial.statusCode] ?? t.serialDisconnected;
}

export type { TranslationKeys, TranslationDict };
