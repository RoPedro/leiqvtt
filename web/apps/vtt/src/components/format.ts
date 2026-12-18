import { locale } from "../i18n";

export function formatDate(iso: string): string {
  return new Intl.DateTimeFormat(locale(), { dateStyle: "medium" }).format(new Date(iso));
}

export function formatFileSize(bytes: number): string {
  const megabytes = bytes / 1_000_000;
  return megabytes >= 1
    ? new Intl.NumberFormat(locale(), {
        style: "unit",
        unit: "megabyte",
        maximumFractionDigits: 1,
      }).format(megabytes)
    : new Intl.NumberFormat(locale(), {
        style: "unit",
        unit: "kilobyte",
        maximumFractionDigits: 0,
      }).format(bytes / 1000);
}

export function formatDateTime(iso: string): string {
  return new Intl.DateTimeFormat(locale(), { dateStyle: "short", timeStyle: "short" }).format(
    new Date(iso),
  );
}

export function formatTime(iso: string): string {
  return new Intl.DateTimeFormat(locale(), { timeStyle: "short" }).format(new Date(iso));
}
