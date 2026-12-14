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
        <button type="button" className="account-chip" aria-label="Switch account">
          {active ? <Avatar name={active.name} active size={22} /> : null}
          <span className="account-chip-name">{active?.name ?? "Add account"}</span>
          <ChevronDown size={12} />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="popover" align="end" sideOffset={8}>
          <div className="eyebrow px-2 pt-1 pb-2">Accounts</div>
          <div className="flex flex-col gap-1">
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
                <Avatar name={account.name} active={account.active} size={28} />
                <span className="flex-1 min-w-0">
                  <span className="row-title block truncate">{account.name}</span>
                  <span className="row-sub">
                    {account.kind === "microsoft" ? "Microsoft account" : "Offline profile"}
                  </span>
                </span>
                {account.active ? <Check size={14} className="text-[var(--accent-fg)]" /> : null}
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
            <span className="chrome-btn">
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
            <span className="chrome-btn">
              <ShieldCheck size={14} />
            </span>
            <span className="flex-1 min-w-0 text-left">
              <span className="row-title block">Microsoft sign-in</span>
              <span className="row-sub">Not wired yet · tokens stay in OS keyring</span>
            </span>
          </button>
          <div className="flex items-start gap-2 px-2 py-2 row-sub">
            <ShieldCheck size={13} className="mt-0.5 shrink-0 text-[var(--state-ready-fg)]" />
            <span>Offline accounts never touch the network.</span>
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
