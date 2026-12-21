import type { ImportJob } from "@leiqvtt/client-sdk";
import { render } from "@solidjs/web";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { ContentImport } from "./ContentImport";

vi.mock("../api", () => ({
  api: { uploadFile: vi.fn(), startImport: vi.fn(), waitForImport: vi.fn() },
}));
vi.mock("../compendium", () => ({ loadSources: vi.fn(async () => {}) }));

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const job = (extra: Partial<ImportJob>): ImportJob => ({
  job_id: "job-1",
  state: "done",
  sources_total: 153,
  sources_done: 153,
  current_source: null,
  entries_stored: 0,
  warnings: 0,
  skipped_files: 0,
  unrecognized_files: 0,
  sources_unchanged: 0,
  error: null,
  ...extra,
});

describe("ContentImport", () => {
  let host: HTMLDivElement;
  let dispose: (() => void) | undefined;

  beforeEach(() => {
    vi.mocked(api.uploadFile).mockResolvedValue({ upload_id: "up-1" } as never);
    vi.mocked(api.startImport).mockResolvedValue(job({ state: "reading" }));
    host = document.createElement("div");
    document.body.append(host);
    dispose = render(() => <ContentImport />, host);
  });

  afterEach(() => {
    dispose?.();
    host.remove();
  });

  /** Picks a ZIP, imports it, and returns the message shown at the end. */
  const importAndRead = async (result: ImportJob) => {
    vi.mocked(api.waitForImport).mockResolvedValue(result);
    const input = host.querySelector<HTMLInputElement>('input[type="file"]');
    if (!input) throw new Error("no file input");
    Object.defineProperty(input, "files", {
      value: [new File(["zip"], "5etools.zip", { type: "application/zip" })],
    });
    input.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    host.querySelector("form")?.dispatchEvent(new Event("submit", { cancelable: true }));
    for (let i = 0; i < 5; i += 1) await flush();
    return host.querySelector(".import__done")?.textContent;
  };

  it("counts the entries of a first import", async () => {
    expect(await importAndRead(job({ entries_stored: 22536 }))).toBe(
      "Importação concluída. Itens importados: 22.536.",
    );
  });

  it("says the content was up to date when no source changed, not '0 imported'", async () => {
    expect(await importAndRead(job({ entries_stored: 0, sources_unchanged: 153 }))).toBe(
      "Importação concluída. Todo o conteúdo já estava atualizado, então nada precisou mudar.",
    );
  });

  it("counts both when only some sources changed", async () => {
    expect(await importAndRead(job({ entries_stored: 1580, sources_unchanged: 148 }))).toBe(
      "Importação concluída. Itens importados: 1.580. Fontes que já estavam atualizadas: 148.",
    );
  });
});
