import { describe, expect, it } from "vitest";
import {
  audioTemplatePreview,
  folderName,
  formatBytes,
  previewRelativePath,
  slugify,
  withExtension,
  yearOf,
} from "./format";
import type { Row } from "../types";

function row(partial: Partial<Row> & { relPath?: string; ext?: string; category?: string; stem?: string }): Row {
  return {
    file: {
      id: "1",
      path: "/tmp/IMG_1.jpg",
      relPath: partial.relPath ?? "IMG_1.jpg",
      name: "IMG_1.jpg",
      ext: partial.ext ?? "jpg",
      kind: "image",
      size: 1000,
      modifiedMs: 0,
      metadata: { year: 2024 },
      signature: "sig",
    },
    stem: partial.stem ?? "clouds_over_lake",
    category: partial.category ?? "Nature",
    selected: true,
    skipped: false,
    state: "ready",
    thumbTried: false,
    touchedStem: false,
    touchedCategory: false,
  };
}

describe("slugify", () => {
  it("matches the backend style vectors", () => {
    expect(slugify("Ação de Graças", "snake")).toBe("acao_de_gracas");
    expect(slugify("Café & Croissant", "kebab")).toBe("cafe-and-croissant");
    expect(slugify("clouds over lake sunset", "title")).toBe("Clouds Over Lake Sunset");
  });

  it("never returns an empty name", () => {
    expect(slugify("///", "snake")).toBe("untitled");
  });
});

describe("preview paths", () => {
  it("builds category folders", () => {
    expect(previewRelativePath(row({}), { organize: true, includeYear: false })).toBe(
      "Nature/clouds_over_lake.jpg",
    );
  });

  it("adds a year when asked", () => {
    expect(previewRelativePath(row({}), { organize: true, includeYear: true })).toBe(
      "Nature/2024/clouds_over_lake.jpg",
    );
  });

  it("keeps nested parents when only renaming", () => {
    expect(
      previewRelativePath(row({ relPath: "old/IMG_1.jpg" }), { organize: false, includeYear: false }),
    ).toBe("old/clouds_over_lake.jpg");
  });

  it("does not duplicate the extension", () => {
    expect(withExtension("cover.jpg", "jpg")).toBe("cover.jpg");
    expect(withExtension("cover", "JPG")).toBe("cover.jpg");
  });
});

describe("helpers", () => {
  it("formats sizes", () => {
    expect(formatBytes(999)).toBe("999 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
  });

  it("finds years", () => {
    expect(yearOf({ takenAt: "2021-04-02 10:00" })).toBe(2021);
    expect(yearOf({})).toBeNull();
  });

  it("renders audio templates and drops missing tags", () => {
    expect(
      audioTemplatePreview("{year}_{artist}_{album}_{title}", {
        year: 2024,
        artist: "Neon Harbor",
        album: "City Lights",
        title: "Midnight Drive",
      }),
    ).toBe("2024_Neon_Harbor_City_Lights_Midnight_Drive");
    expect(audioTemplatePreview("{year}_{title}", { title: "Solo" })).toBe("Solo");
    expect(
      audioTemplatePreview(
        "{year}_{artist}_{album}_{title}",
        { year: 2024, artist: "Neon Harbor", album: "City Lights", title: "Midnight Drive" },
        "kebab",
      ),
    ).toBe("2024_Neon-Harbor_City-Lights_Midnight-Drive");
  });

  it("extracts folder names from both separators", () => {
    expect(folderName("/home/me/Downloads/")).toBe("Downloads");
    expect(folderName("C:\\Users\\me\\Downloads")).toBe("Downloads");
  });
});
