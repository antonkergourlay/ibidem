// Display formatting (dates, sizes, addresses). Locale = BCP 47 tag ("fr", "en-GB"…).

import type { Address } from "../api/types";

function sameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

function safeFormat(locale: string, options: Intl.DateTimeFormatOptions, date: Date): string {
  try {
    return new Intl.DateTimeFormat(locale, options).format(date);
  } catch {
    return date.toISOString();
  }
}

/** Short date in the list: today → time, this year → "Mar 12", otherwise full date. */
export function formatListDate(ts: number | null, now: Date, locale: string): string {
  if (ts === null || !Number.isFinite(ts)) return "";
  const d = new Date(ts * 1000);
  if (Number.isNaN(d.getTime())) return "";
  if (sameDay(d, now)) return safeFormat(locale, { hour: "2-digit", minute: "2-digit" }, d);
  if (d.getFullYear() === now.getFullYear()) return safeFormat(locale, { day: "numeric", month: "short" }, d);
  return safeFormat(locale, { day: "2-digit", month: "2-digit", year: "numeric" }, d);
}

/** Full date (tooltip, message headers). */
export function formatFullDate(ts: number | null, locale: string): string {
  if (ts === null || !Number.isFinite(ts)) return "";
  const d = new Date(ts * 1000);
  if (Number.isNaN(d.getTime())) return "";
  return safeFormat(locale, { dateStyle: "full", timeStyle: "short" }, d);
}

/** Date without the time, in local time ("Jan 8, 2026", "8 janv. 2026"); "" for an unknown date. */
export function formatDate(ts: number | null, locale: string): string {
  if (ts === null || !Number.isFinite(ts)) return "";
  const d = new Date(ts * 1000);
  if (Number.isNaN(d.getTime())) return "";
  return safeFormat(locale, { dateStyle: "medium" }, d);
}

/** Time without the date, in local time ("10:30 AM", "10:30"); "" for an unknown date. */
export function formatTime(ts: number | null, locale: string): string {
  if (ts === null || !Number.isFinite(ts)) return "";
  const d = new Date(ts * 1000);
  if (Number.isNaN(d.getTime())) return "";
  return safeFormat(locale, { timeStyle: "short" }, d);
}

/** Month and year in local time ("Mar 2019", "mars 2019"); "" for an unknown date. */
export function formatMonth(ts: number | null, locale: string): string {
  if (ts === null || !Number.isFinite(ts)) return "";
  const d = new Date(ts * 1000);
  if (Number.isNaN(d.getTime())) return "";
  return safeFormat(locale, { month: "short", year: "numeric" }, d);
}

const UNITS_FR = ["o", "Ko", "Mo", "Go", "To"];
const UNITS_EN = ["B", "KB", "MB", "GB", "TB"];

/**
 * Size in decimal units with one decimal, the rule of the backend's `not_enough_disk_space`
 * message (`1.5 GB`, `512.0 MB`, `900 bytes`; 1 KB = 1,000 bytes), in the locale's number format
 * and units ("52,5 Go" in French).
 */
export function formatDecimalSize(bytes: number, locale: string): string {
  const fr = locale.toLowerCase().startsWith("fr");
  const value0 = Number.isFinite(bytes) && bytes > 0 ? bytes : 0;
  if (value0 < 1000) return `${formatNumber(value0, locale)} ${fr ? "octets" : "bytes"}`;
  const units = fr ? UNITS_FR : UNITS_EN;
  let value = value0 / 1000;
  let unit = 1;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  let text: string;
  try {
    text = new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(value);
  } catch {
    text = value.toFixed(1);
  }
  return `${text} ${units[unit]}`;
}

/**
 * Whole decimal megabytes ("149 MB", "149 Mo"; 1 MB = 1,000,000 bytes), the unit of the local model
 * download size and of its progress.
 */
export function formatMegabytes(bytes: number, locale: string): string {
  const value = Number.isFinite(bytes) && bytes > 0 ? Math.round(bytes / 1_000_000) : 0;
  return `${formatNumber(value, locale)} ${locale.toLowerCase().startsWith("fr") ? "Mo" : "MB"}`;
}

/** Human-readable size in base 1024 ("1.5 KB", "25 MB"). */
export function formatSize(bytes: number, locale: string): string {
  const units = locale.toLowerCase().startsWith("fr") ? UNITS_FR : UNITS_EN;
  let value = Number.isFinite(bytes) && bytes > 0 ? bytes : 0;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  let text: string;
  try {
    text = new Intl.NumberFormat(locale, { maximumFractionDigits: unit > 0 && value < 10 ? 1 : 0 }).format(value);
  } catch {
    text = String(Math.round(value));
  }
  return `${text} ${units[unit]}`;
}

/** Localized number (thousands separator). */
export function formatNumber(n: number, locale: string): string {
  try {
    return new Intl.NumberFormat(locale).format(n);
  } catch {
    return String(n);
  }
}

/** Display name of an address: name, otherwise address, otherwise "". */
export function formatAddress(a: Address): string {
  const name = a.name?.trim();
  if (name) return name;
  return a.address?.trim() ?? "";
}

/** List of addresses; `full` → "Name <address>". */
export function formatAddressList(list: readonly Address[], full = false): string {
  return list
    .map((a) => {
      const name = a.name?.trim();
      const address = a.address?.trim();
      if (full && name && address) return `${name} <${address}>`;
      return name || address || "";
    })
    .filter(Boolean)
    .join(", ");
}
