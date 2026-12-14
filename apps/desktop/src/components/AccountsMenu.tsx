import * as Popover from "@radix-ui/react-popover";
import { Check, ChevronDown, Plus, ShieldCheck } from "lucide-react";
import { useState } from "react";
import type { AccountSummary } from "../lib/types";
import { Avatar } from "./common";

interface Props {
  accounts: AccountSummary[];
  onSelect: (uuid: string) => void;
  onAdd: () => void;
  onNotify: (message: string) => void;
}

export function AccountsMenu({ accounts, onSelect, onAdd, onNotify }: Props) {
  const [open, setOpen] = useState(false);
  const active = accounts.find((account) => account.active) ?? accounts[0];

  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button type="button" className="account-pill" aria-label="Switch account">
          {active ? <Avatar name={active.name} hue={active.skinHue} size={22} /> : null}
          <span className="account-name">{active?.name ?? "Add account"}</span>
          <ChevronDown size={12} className="text-[var(--text-tertiary)]" />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="popover" align="end" sideOffset={8}>
          <div className="eyebrow px-2 pt-1 pb-2">Accounts</div>
          <div className="flex flex-col gap-0.5">
            {accounts.map((account) => (
              <button
                key={account.uuid}
                type="button"
                className="menu-item"
                onClick={() => {
                  onSelect(account.uuid);
                  setOpen(false);
                }}
              >
                <Avatar name={account.name} hue={account.skinHue} size={28} />
                <span className="flex-1 min-w-0">
                  <span className="row-title block truncate">{account.name}</span>
                  <span className="row-sub">
                    {account.kind === "microsoft" ? "Microsoft account" : "Offline profile"}
                  </span>
                </span>
                {account.active ? <Check size={14} className="text-[var(--accent-primary)]" /> : null}
              </button>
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
            <span className="icon-btn w-7 h-7">
              <Plus size={14} />
            </span>
            <span className="row-title">Add offline account</span>
          </button>
          <button
            type="button"
            className="menu-item"
            onClick={() => {
              setOpen(false);
              onNotify("Microsoft device-code sign-in arrives with the auth slice");
            }}
          >
            <span className="icon-btn w-7 h-7">
              <ShieldCheck size={14} />
            </span>
            <span className="flex-1 min-w-0 text-left">
              <span className="row-title block">Microsoft sign-in</span>
              <span className="row-sub">Not wired yet · tokens will stay in the keyring</span>
            </span>
          </button>
          <div className="flex items-start gap-2 px-2 py-2 text-[11px] leading-4 text-[var(--text-tertiary)]">
            <ShieldCheck size={13} className="mt-0.5 shrink-0 text-[var(--status-ready-fg)]" />
            Offline accounts never touch the network.
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
