import * as Popover from "@radix-ui/react-popover";
import { Check, ChevronDown, Palette, Plus, ShieldCheck } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../lib/ipc";
import type { AccountSummary, DeviceCodeInfo } from "../lib/types";
import { AccountSkinDialog } from "./AccountSkinDialog";
import { Avatar } from "./common";

interface Props {
  accounts: AccountSummary[];
  onSelect: (uuid: string) => void;
  onAdd: () => void;
  onMicrosoftSignedIn: () => void;
  onNotify: (message: string) => void;
}

export function AccountsMenu({
  accounts,
  onSelect,
  onAdd,
  onMicrosoftSignedIn,
  onNotify,
}: Props) {
  const [open, setOpen] = useState(false);
  const [device, setDevice] = useState<DeviceCodeInfo | null>(null);
  const [starting, setStarting] = useState(false);
  const [skins, setSkins] = useState<Record<string, string | null>>({});
  const [skinAccountUuid, setSkinAccountUuid] = useState<string | null>(null);
  const requestedSkins = useRef<Set<string>>(new Set());
  const callbacks = useRef({ onMicrosoftSignedIn, onNotify });
  const active = accounts.find((account) => account.active) ?? accounts[0];
  const skinAccount =
    accounts.find((account) => account.uuid === skinAccountUuid) ?? null;

  useEffect(() => {
    callbacks.current = { onMicrosoftSignedIn, onNotify };
  }, [onMicrosoftSignedIn, onNotify]);

  useEffect(() => {
    // Skins are fetched only after the user explicitly opens the account menu.
    if (!open) return;
    for (const account of accounts) {
      if (account.kind !== "microsoft") continue;
      if (requestedSkins.current.has(account.uuid)) continue;
      requestedSkins.current.add(account.uuid);
      void api
        .accountSkin(account.uuid)
        .then((skin) => {
          setSkins((current) => ({ ...current, [account.uuid]: skin }));
        })
        .catch(() => {
          requestedSkins.current.delete(account.uuid);
          setSkins((current) => ({ ...current, [account.uuid]: null }));
        });
    }
  }, [accounts, open]);

  useEffect(() => {
    if (!device) return;
    let stopped = false;
    let timer: number | undefined;
    const interval = Math.max(2, device.interval || 5) * 1000;
    const poll = async () => {
      try {
        const account = await api.pollMicrosoftLogin();
        if (stopped) return;
        if (account) {
          setDevice(null);
          setStarting(false);
          callbacks.current.onMicrosoftSignedIn();
          callbacks.current.onNotify(`Signed in as ${account.name}`);
          setOpen(false);
          return;
        }
        timer = window.setTimeout(() => void poll(), interval);
      } catch (error) {
        if (stopped) return;
        setDevice(null);
        setStarting(false);
        callbacks.current.onNotify(
          error instanceof Error ? error.message : "Microsoft sign-in failed",
        );
      }
    };
    timer = window.setTimeout(() => void poll(), interval);
    return () => {
      stopped = true;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [device]);

  const startMicrosoftSignIn = async () => {
    setStarting(true);
    try {
      const info = await api.startMicrosoftLogin();
      setDevice(info);
    } catch (error) {
      setStarting(false);
      onNotify(error instanceof Error ? error.message : "Could not start Microsoft sign-in");
    }
  };

  return (
    <>
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button type="button" className="account-chip" aria-label="Switch account">
          {active ? (
            <Avatar name={active.name} skin={skins[active.uuid]} active size={22} />
          ) : null}
          <span className="account-chip-name">{active?.name ?? "Add account"}</span>
          <ChevronDown size={12} />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="popover" align="end" sideOffset={8}>
          {device ? (
            <div className="flex flex-col gap-2 px-2 py-1">
              <div className="eyebrow">Sign in with Microsoft</div>
              <p className="row-sub">{device.message}</p>
              <div className="row-title mono selectable">{device.userCode}</div>
              <div className="row-sub mono selectable">{device.verificationUri}</div>
              <div className="row-sub">Waiting for Microsoft approval…</div>
              <div className="chip-row mt-1">
                <button
                  type="button"
                  className="btn btn--sm"
                  onClick={() => {
                    setDevice(null);
                    setStarting(false);
                  }}
                >
                  Cancel
                </button>
              </div>
            </div>
          ) : (
            <>
              <div className="eyebrow px-2 pt-1 pb-2">Accounts</div>
              <div className="flex flex-col gap-1">
                {accounts.map((account) => (
                  <div key={account.uuid} className="account-menu-row">
                    <button
                      type="button"
                      className="menu-item account-menu-main"
                      onClick={() => {
                        onSelect(account.uuid);
                        setOpen(false);
                      }}
                    >
                      <Avatar
                        name={account.name}
                        skin={skins[account.uuid]}
                        active={account.active}
                        size={28}
                      />
                      <span className="flex-1 min-w-0">
                        <span className="row-title block truncate">{account.name}</span>
                        <span className="row-sub">
                          {account.kind === "microsoft"
                            ? "Microsoft account"
                            : "Offline profile"}
                        </span>
                      </span>
                      {account.active ? (
                        <Check size={14} className="text-[var(--accent-fg)]" />
                      ) : null}
                    </button>
                    {account.kind === "microsoft" ? (
                      <button
                        type="button"
                        className="chrome-btn account-skin-btn"
                        title={`Change skin and capes for ${account.name}`}
                        aria-label={`Change skin and capes for ${account.name}`}
                        onClick={() => {
                          setOpen(false);
                          setSkinAccountUuid(account.uuid);
                        }}
                      >
                        <Palette size={14} />
                      </button>
                    ) : null}
                  </div>
                ))}
              </div>
              <div className="divider my-2" />
              <button
                type="button"
                className="menu-item"
                onClick={() => {
                  onAdd();
                  setOpen(false);
                }}
              >
                <span className="chrome-btn">
                  <Plus size={14} />
                </span>
                <span className="row-title">Add offline account</span>
              </button>
              <button
                type="button"
                className="menu-item"
                disabled={starting}
                onClick={() => void startMicrosoftSignIn()}
              >
                <span className="chrome-btn">
                  <ShieldCheck size={14} />
                </span>
                <span className="flex-1 min-w-0 text-left">
                  <span className="row-title block">
                    {starting ? "Starting Microsoft sign-in…" : "Microsoft sign-in"}
                  </span>
                  <span className="row-sub">Device code · tokens stay in OS keyring</span>
                </span>
              </button>
              <div className="flex items-start gap-2 px-2 py-2 row-sub">
                <ShieldCheck size={13} className="mt-0.5 shrink-0 text-[var(--state-ready-fg)]" />
                <span>Offline accounts never touch the network.</span>
              </div>
            </>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
    <AccountSkinDialog
      account={skinAccount}
      face={skinAccount ? (skins[skinAccount.uuid] ?? null) : null}
      onClose={() => setSkinAccountUuid(null)}
      onFaceChange={(uuid, face) => {
        setSkins((current) => ({ ...current, [uuid]: face }));
        if (face === null) requestedSkins.current.delete(uuid);
      }}
      onNotify={onNotify}
    />
    </>
  );
}
