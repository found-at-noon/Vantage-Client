export const SKIN_MAX_BYTES = 64 * 1024;

export type SkinVariant = "classic" | "slim";

const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

export interface SkinFileLike {
  name: string;
  type: string;
  size: number;
}

export function skinPngDimensions(
  bytes: Uint8Array,
): { width: number; height: number } | null {
  if (bytes.length < 24) return null;
  if (!PNG_SIGNATURE.every((value, index) => bytes[index] === value)) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return { width: view.getUint32(16), height: view.getUint32(20) };
}

/** Mirrors the backend upload validation so bad files fail before any request. */
export function skinUploadError(
  file: SkinFileLike,
  bytes: Uint8Array,
): string | null {
  if (file.size === 0 || bytes.length === 0) {
    return "The selected file is empty.";
  }
  if (file.size > SKIN_MAX_BYTES || bytes.length > SKIN_MAX_BYTES) {
    return "Skin PNG must be 64 KB or smaller.";
  }
  const looksPng =
    file.type === "image/png" || file.name.toLowerCase().endsWith(".png");
  if (!looksPng) {
    return "Choose a PNG skin file.";
  }
  const dimensions = skinPngDimensions(bytes);
  if (!dimensions) {
    return "The selected file is not a valid PNG image.";
  }
  const validSize =
    (dimensions.width === 64 && dimensions.height === 64) ||
    (dimensions.width === 64 && dimensions.height === 32);
  if (!validSize) {
    return `Skin PNG must be 64x64 or 64x32 pixels (got ${dimensions.width}x${dimensions.height}).`;
  }
  return null;
}

export function bytesToDataUrl(bytes: Uint8Array): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Could not read the selected file"));
    reader.onload = () =>
      resolve(typeof reader.result === "string" ? reader.result : "");
    reader.readAsDataURL(
      new Blob([Uint8Array.from(bytes)], { type: "image/png" }),
    );
  });
}

function loadImage(source: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("Could not decode PNG image"));
    image.src = source;
  });
}

/**
 * Builds an 8x8 face preview (hat layer composited over the base face) from a
 * selected skin PNG so the picker can show the result before uploading.
 */
export async function skinFacePreview(dataUrl: string): Promise<string | null> {
  try {
    const image = await loadImage(dataUrl);
    if (image.naturalWidth < 64 || image.naturalHeight < 32) return null;
    const canvas = document.createElement("canvas");
    canvas.width = 8;
    canvas.height = 8;
    const context = canvas.getContext("2d");
    if (!context) return null;
    context.imageSmoothingEnabled = false;
    context.drawImage(image, 8, 8, 8, 8, 0, 0, 8, 8);
    context.drawImage(image, 40, 8, 8, 8, 0, 0, 8, 8);
    return canvas.toDataURL("image/png");
  } catch {
    return null;
  }
}

/**
 * Normalizes a skin texture to the standard 64x64 1.8+ sheet. Legacy 64x32
 * skins get mirrored left limbs so the 3D preview can map every part.
 */
export async function normalizeSkinTexture(dataUrl: string): Promise<string> {
  try {
    const image = await loadImage(dataUrl);
    if (image.naturalWidth < 64 || image.naturalHeight < 32) return dataUrl;
    if (image.naturalWidth === 64 && image.naturalHeight === 64) return dataUrl;
    const canvas = document.createElement("canvas");
    canvas.width = 64;
    canvas.height = 64;
    const context = canvas.getContext("2d");
    if (!context) return dataUrl;
    context.imageSmoothingEnabled = false;
    if (image.naturalHeight >= image.naturalWidth) {
      context.drawImage(image, 0, 0, 64, 64);
    } else {
      context.drawImage(image, 0, 0, 64, 32);
      // Legacy skins reuse the right limbs mirrored on the left side.
      context.save();
      context.translate(32, 48);
      context.scale(-1, 1);
      context.drawImage(canvas, 0, 16, 16, 16, 0, 0, 16, 16);
      context.restore();
      context.save();
      context.translate(48, 48);
      context.scale(-1, 1);
      context.drawImage(canvas, 40, 16, 16, 16, 0, 0, 16, 16);
      context.restore();
    }
    return canvas.toDataURL("image/png");
  } catch {
    return dataUrl;
  }
}

/** Scales cape textures to the standard 64x32 atlas used by the 3D viewer. */
export async function normalizeCapeTexture(dataUrl: string): Promise<string> {
  try {
    const image = await loadImage(dataUrl);
    if (image.naturalWidth < 22 || image.naturalHeight < 17) return dataUrl;
    if (image.naturalWidth === 64 && image.naturalHeight === 32) return dataUrl;
    const canvas = document.createElement("canvas");
    canvas.width = 64;
    canvas.height = 32;
    const context = canvas.getContext("2d");
    if (!context) return dataUrl;
    context.imageSmoothingEnabled = false;
    context.drawImage(image, 0, 0, 64, 32);
    return canvas.toDataURL("image/png");
  } catch {
    return dataUrl;
  }
}
