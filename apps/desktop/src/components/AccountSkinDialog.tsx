import * as Dialog from "@radix-ui/react-dialog";
import {
  Check,
  Maximize2,
  Palette,
  RotateCcw,
  Upload,
  X,
} from "lucide-react";
import { useEffect, useRef, useState, type ChangeEvent } from "react";
import { api } from "../lib/ipc";
import {
  bytesToDataUrl,
  normalizeCapeTexture,
  normalizeSkinTexture,
  skinUploadError,
  type SkinVariant,
} from "../lib/skins";
import type { AccountSummary, AccountTextures } from "../lib/types";
import { Avatar, Segmented } from "./common";
import {
  ModelViewerDialog,
  SkinModel3D,
  type ViewerTarget,
} from "./ModelViewer";

interface Props {
  account: AccountSummary | null;
  face: string | null;
  onClose: () => void;
  onFaceChange: (uuid: string, face: string | null) => void;
  onNotify: (message: string) => void;
}

interface SelectedSkin {
  name: string;
  bytes: Uint8Array;
  textureDataUrl: string;
}

function CapePreview({
  source,
  label,
}: {
  source: string | null;
  label: string;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const context = canvas.getContext("2d");
    if (!context) return;
    context.clearRect(0, 0, canvas.width, canvas.height);
    if (!source) return;
    let cancelled = false;
    const image = new Image();
    image.onload = () => {
      if (cancelled) return;
      const scaleX = image.naturalWidth / 64;
      const scaleY = image.naturalHeight / 32;
      if (!Number.isFinite(scaleX) || !Number.isFinite(scaleY)) return;
      context.imageSmoothingEnabled = false;
      context.drawImage(
        image,
        1 * scaleX,
        1 * scaleY,
        10 * scaleX,
        16 * scaleY,
        0,
        0,
        canvas.width,
        canvas.height,
      );
    };
    image.src = source;
    return () => {
      cancelled = true;
      image.onload = null;
    };
  }, [source]);

  if (!source) {
    return (
      <span className="cape-preview cape-preview--empty" aria-hidden="true">
        <Palette size={16} />
      </span>
    );
  }
  return (
    <canvas
      ref={canvasRef}
      className="cape-preview"
      width={80}
      height={128}
      role="img"
      aria-label={label}
    />
  );
}

export function AccountSkinDialog({
  account,
  face,
  onClose,
  onFaceChange,
  onNotify,
}: Props) {
  const [textures, setTextures] = useState<AccountTextures | null>(null);
  const [loading, setLoading] = useState(false);
  const [texturesError, setTexturesError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [selectedFile, setSelectedFile] = useState<SelectedSkin | null>(null);
  const [variant, setVariant] = useState<SkinVariant>("classic");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  const [viewer, setViewer] = useState<ViewerTarget | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const accountUuid = account?.uuid ?? null;

  useEffect(() => {
    setSelectedFile(null);
    setError(null);
    setConfirmReset(false);
    setBusy(null);
    setTextures(null);
    setTexturesError(null);
    setViewer(null);
  }, [accountUuid]);

  useEffect(() => {
    if (!accountUuid) return;
    let cancelled = false;
    setLoading(true);
    setTexturesError(null);
    void api
      .accountTextures(accountUuid)
      .then(async (data) => {
        const skins = await Promise.all(
          data.skins.map(async (skin) => ({
            ...skin,
            preview: skin.preview
              ? await normalizeSkinTexture(skin.preview)
              : null,
          })),
        );
        const capes = await Promise.all(
          data.capes.map(async (cape) => ({
            ...cape,
            preview: cape.preview
              ? await normalizeCapeTexture(cape.preview)
              : null,
          })),
        );
        if (cancelled) return;
        setTextures({ skins, capes });
        const active = skins.find((skin) => skin.active) ?? skins[0];
        setVariant(active?.variant === "slim" ? "slim" : "classic");
      })
      .catch((loadError: unknown) => {
        if (cancelled) return;
        setTexturesError(
          loadError instanceof Error
            ? loadError.message
            : "Could not load skins and capes from Mojang",
        );
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [accountUuid, reloadKey]);

  const handleFileChange = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file || !account) return;
    setError(null);
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const validation = skinUploadError(file, bytes);
      if (validation) {
        setSelectedFile(null);
        setError(validation);
        return;
      }
      const dataUrl = await bytesToDataUrl(bytes);
      const textureDataUrl = await normalizeSkinTexture(dataUrl);
      setSelectedFile({ name: file.name, bytes, textureDataUrl });
    } catch (readError) {
      setError(
        readError instanceof Error
          ? readError.message
          : "Could not read the selected file",
      );
    }
  };

  const uploadSkin = async () => {
    if (!account || !selectedFile || busy) return;
    setBusy("upload");
    setError(null);
    try {
      const facePreview = await api.uploadAccountSkin(
        account.uuid,
        selectedFile.bytes,
        variant,
      );
      onFaceChange(account.uuid, facePreview);
      setSelectedFile(null);
      setConfirmReset(false);
      setReloadKey((key) => key + 1);
      onNotify(`Skin updated for ${account.name}`);
    } catch (uploadError) {
      setError(
        uploadError instanceof Error ? uploadError.message : "Could not upload skin",
      );
    } finally {
      setBusy(null);
    }
  };

  const resetSkin = async () => {
    if (!account || busy) return;
    setBusy("reset");
    setError(null);
    try {
      await api.resetAccountSkin(account.uuid);
      onFaceChange(account.uuid, null);
      setConfirmReset(false);
      setSelectedFile(null);
      setReloadKey((key) => key + 1);
      onNotify(`Skin reset for ${account.name}`);
    } catch (resetError) {
      setError(
        resetError instanceof Error ? resetError.message : "Could not reset skin",
      );
    } finally {
      setBusy(null);
    }
  };

  const changeCape = async (capeId: string | null) => {
    if (!account || busy) return;
    setBusy(capeId === null ? "cape:off" : `cape:${capeId}`);
    setError(null);
    try {
      await api.setAccountCape(account.uuid, capeId);
      setReloadKey((key) => key + 1);
      onNotify(capeId === null ? "Cape removed" : "Cape equipped");
    } catch (capeError) {
      setError(
        capeError instanceof Error ? capeError.message : "Could not update cape",
      );
    } finally {
      setBusy(null);
    }
  };

  const selectedSize = selectedFile
    ? selectedFile.bytes.length < 1024
      ? `${selectedFile.bytes.length} B`
      : `${Math.round(selectedFile.bytes.length / 1024)} KB`
    : null;
  const hasActiveCape = textures?.capes.some((cape) => cape.active) ?? false;
  const activeSkin = textures?.skins.find((skin) => skin.active) ?? textures?.skins[0];
  const activeCapeTexture =
    textures?.capes.find((cape) => cape.active)?.preview ?? null;
  const skinTexture =
    selectedFile?.textureDataUrl ?? activeSkin?.preview ?? null;

  const openSkinViewer = () => {
    if (!skinTexture) return;
    setViewer({
      kind: "skin",
      title: selectedFile ? "Selected skin preview" : "3D skin preview",
      subtitle: selectedFile
        ? "Drag to rotate the skin before uploading."
        : `Drag to rotate ${account?.name ?? "your"} skin.`,
      texture: skinTexture,
      variant,
      capeTexture: activeCapeTexture,
    });
  };

  return (
    <>
      <Dialog.Root
        open={account !== null}
        onOpenChange={(nextOpen) => {
          if (!nextOpen) onClose();
        }}
      >
        <Dialog.Portal>
          <Dialog.Overlay className="modal-overlay" />
          <Dialog.Content className="modal-content skin-dialog">
            <div className="skin-dialog-head">
              <div className="min-w-0">
                <Dialog.Title className="skin-dialog-title">
                  Skin &amp; capes
                </Dialog.Title>
                <Dialog.Description className="skin-dialog-sub">
                  {account
                    ? `Customize the Minecraft skin and cape for ${account.name}.`
                    : "Customize your Minecraft skin and cape."}
                </Dialog.Description>
              </div>
              <Dialog.Close asChild>
                <button
                  type="button"
                  className="chrome-btn shrink-0"
                  aria-label="Close skin and capes"
                >
                  <X size={15} />
                </button>
              </Dialog.Close>
            </div>

            <div className="skin-dialog-body">
              {error ? (
                <div className="skin-alert" role="alert">
                  {error}
                </div>
              ) : null}

              <section className="skin-panel" aria-labelledby="skin-section-title">
                <div className="skin-panel-head">
                  <div>
                    <h3 id="skin-section-title" className="skin-panel-title">
                      Skin
                    </h3>
                    <p className="skin-panel-hint">
                      PNG · 64×64 or 64×32 · max 64 KB
                    </p>
                  </div>
                  {confirmReset ? (
                    <div className="skin-confirm">
                      <span>Remove skin?</span>
                      <button
                        type="button"
                        className="btn btn--sm btn--danger"
                        disabled={busy !== null}
                        onClick={() => void resetSkin()}
                      >
                        {busy === "reset" ? "Resetting…" : "Reset"}
                      </button>
                      <button
                        type="button"
                        className="btn btn--sm btn--ghost"
                        disabled={busy !== null}
                        onClick={() => setConfirmReset(false)}
                      >
                        Cancel
                      </button>
                    </div>
                  ) : (
                    <button
                      type="button"
                      className="skin-quiet-action"
                      disabled={busy !== null}
                      onClick={() => setConfirmReset(true)}
                    >
                      <RotateCcw size={12} /> Reset skin
                    </button>
                  )}
                </div>

                <div className="skin-workbench">
                  <button
                    type="button"
                    className="skin-portrait"
                    disabled={!skinTexture}
                    onClick={openSkinViewer}
                    aria-label="Open 3D skin preview"
                    title="Open 3D skin preview"
                  >
                    {skinTexture ? (
                      <SkinModel3D texture={skinTexture} variant={variant} />
                    ) : (
                      <Avatar
                        name={account?.name ?? "?"}
                        skin={face}
                        size={68}
                      />
                    )}
                    <span className="skin-portrait-hint" aria-hidden="true">
                      <Maximize2 size={11} />
                    </span>
                  </button>

                  <div className="skin-editor">
                    <div className="skin-model-row">
                      <span className="skin-field-label">Model</span>
                      <Segmented<SkinVariant>
                        value={variant}
                        onChange={setVariant}
                        options={[
                          { value: "classic", label: "Classic" },
                          { value: "slim", label: "Slim" },
                        ]}
                      />
                    </div>
                    <div className="skin-file-row">
                      <button
                        type="button"
                        className="btn btn--sm"
                        disabled={busy !== null}
                        onClick={() => fileInputRef.current?.click()}
                      >
                        <Upload size={13} /> Choose PNG
                      </button>
                      <input
                        ref={fileInputRef}
                        type="file"
                        accept="image/png,.png"
                        className="skin-file-input"
                        aria-label="Choose skin PNG"
                        onChange={(event) => void handleFileChange(event)}
                      />
                      <span
                        className={`skin-file-hint${
                          selectedFile ? " skin-file-hint--ready" : ""
                        }`}
                        title={
                          selectedFile
                            ? `${selectedFile.name} · ${selectedSize ?? ""}`
                            : "No file selected"
                        }
                      >
                        {selectedFile
                          ? `${selectedFile.name} · ${selectedSize ?? ""}`
                          : "No file selected"}
                      </span>
                      <button
                        type="button"
                        className="btn btn--primary btn--sm skin-upload-btn"
                        disabled={!selectedFile || busy !== null}
                        onClick={() => void uploadSkin()}
                      >
                        {busy === "upload" ? "Uploading…" : "Upload skin"}
                      </button>
                    </div>
                  </div>
                </div>
              </section>

              <section className="skin-panel" aria-labelledby="capes-section-title">
                <div className="skin-panel-head">
                  <div>
                    <h3 id="capes-section-title" className="skin-panel-title">
                      Capes
                    </h3>
                    <p className="skin-panel-hint">
                      {textures
                        ? `${textures.capes.length} owned on this account`
                        : "From your Microsoft profile"}
                    </p>
                  </div>
                  {hasActiveCape ? (
                    <button
                      type="button"
                      className="skin-quiet-action"
                      disabled={busy !== null}
                      onClick={() => void changeCape(null)}
                    >
                      {busy === "cape:off" ? "Removing…" : "Remove cape"}
                    </button>
                  ) : null}
                </div>

                {loading ? (
                  <div className="skin-loading">Loading capes from Mojang…</div>
                ) : texturesError ? (
                  <div className="skin-alert" role="alert">
                    {texturesError}{" "}
                    <button
                      type="button"
                      className="text-link"
                      onClick={() => setReloadKey((key) => key + 1)}
                    >
                      Retry
                    </button>
                  </div>
                ) : textures && textures.capes.length > 0 ? (
                  <div className="cape-grid">
                    {textures.capes.map((cape) => {
                      const working =
                        busy === `cape:${cape.id}` ||
                        (cape.active && busy === "cape:off");
                      return (
                        <div
                          key={cape.id}
                          className="cape-card"
                          data-active={cape.active}
                        >
                          <button
                            type="button"
                            className="cape-card-preview"
                            disabled={!cape.preview}
                            aria-label={
                              cape.preview
                                ? `Open 3D preview of ${cape.alias}`
                                : `${cape.alias} preview unavailable`
                            }
                            title={
                              cape.preview
                                ? `Open 3D preview of ${cape.alias}`
                                : "Preview unavailable"
                            }
                            onClick={() => {
                              if (!cape.preview) return;
                              setViewer({
                                kind: "cape",
                                title: cape.alias,
                                subtitle: "Drag to rotate the cape in 3D.",
                                texture: cape.preview,
                              });
                            }}
                          >
                            <CapePreview
                              source={cape.preview}
                              label={`${cape.alias} front`}
                            />
                            {cape.preview ? (
                              <span className="cape-preview-hint" aria-hidden="true">
                                <Maximize2 size={9} />
                              </span>
                            ) : null}
                          </button>
                          <button
                            type="button"
                            className="cape-card-main"
                            disabled={busy !== null || cape.active}
                            aria-pressed={cape.active}
                            title={
                              cape.active
                                ? `${cape.alias} is equipped`
                                : `Equip ${cape.alias}`
                            }
                            onClick={() => {
                              if (!cape.active) void changeCape(cape.id);
                            }}
                          >
                            <span className="cape-card-text">
                              <span className="cape-card-name">{cape.alias}</span>
                              <span className="cape-card-meta">
                                {working
                                  ? "Saving…"
                                  : cape.active
                                    ? "Equipped"
                                    : "Equip"}
                              </span>
                            </span>
                            {cape.active ? (
                              <span className="cape-card-check" aria-hidden="true">
                                <Check size={12} />
                              </span>
                            ) : null}
                          </button>
                        </div>
                      );
                    })}
                  </div>
                ) : (
                  <div className="skin-empty">
                    <span className="skin-empty-icon" aria-hidden="true">
                      <Palette size={16} />
                    </span>
                    <div>
                      <div className="row-title">No capes on this account</div>
                      <div className="row-sub">
                        Capes you own in Minecraft will appear here.
                      </div>
                    </div>
                  </div>
                )}
              </section>
            </div>

            <div className="skin-dialog-footer">
              <span className="skin-footer-note">
                Changes apply to your Microsoft account profile.
              </span>
              <Dialog.Close asChild>
                <button type="button" className="btn btn--sm">
                  Done
                </button>
              </Dialog.Close>
            </div>
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
      <ModelViewerDialog target={viewer} onClose={() => setViewer(null)} />
    </>
  );
}
