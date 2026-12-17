import { describe, expect, it } from "vitest";
import { SKIN_MAX_BYTES, skinPngDimensions, skinUploadError } from "./skins";

function pngHeader(width: number, height: number, extra = 24): Uint8Array {
  const bytes = new Uint8Array(Math.max(24, extra));
  bytes.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0);
  const view = new DataView(bytes.buffer);
  view.setUint32(16, width);
  view.setUint32(20, height);
  return bytes;
}

describe("skin upload validation", () => {
  it("reads PNG dimensions and accepts official skin sizes", () => {
    const classic = pngHeader(64, 32);
    expect(skinPngDimensions(classic)).toEqual({ width: 64, height: 32 });
    expect(
      skinUploadError(
        { name: "classic.png", type: "image/png", size: classic.length },
        classic,
      ),
    ).toBeNull();
    const modern = pngHeader(64, 64);
    expect(
      skinUploadError(
        { name: "modern.png", type: "image/png", size: modern.length },
        modern,
      ),
    ).toBeNull();
  });

  it("rejects wrong dimensions, non-PNG files and oversized files", () => {
    const wrong = pngHeader(128, 128);
    expect(
      skinUploadError(
        { name: "hd.png", type: "image/png", size: wrong.length },
        wrong,
      ),
    ).toContain("64x64 or 64x32");
    expect(
      skinUploadError(
        { name: "notes.txt", type: "text/plain", size: 10 },
        new Uint8Array(10),
      ),
    ).toBe("Choose a PNG skin file.");
    const fake = new Uint8Array(24);
    expect(
      skinUploadError(
        { name: "fake.png", type: "image/png", size: fake.length },
        fake,
      ),
    ).toContain("valid PNG");
    const large = pngHeader(64, 64, SKIN_MAX_BYTES + 1);
    expect(
      skinUploadError(
        { name: "large.png", type: "image/png", size: large.length },
        large,
      ),
    ).toBe("Skin PNG must be 64 KB or smaller.");
    expect(
      skinUploadError(
        { name: "empty.png", type: "image/png", size: 0 },
        new Uint8Array(0),
      ),
    ).toBe("The selected file is empty.");
  });
});
