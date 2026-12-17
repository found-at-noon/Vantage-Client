import * as Tabs from "@radix-ui/react-tabs";
import { AlertTriangle, PackageMinus, Trash2 } from "lucide-react";
import { useState } from "react";
import { api } from "../../lib/ipc";
import { loaderLabels } from "../../lib/labels";
import { sortProfilesByRecency } from "../../lib/profiles";
import type { ProfileSummary } from "../../lib/types";
import { Pill } from "../common";

interface Props {
  profiles: ProfileSummary[];
  activeProfileId: string | null;
  onSelect: (profileId: string) => void;
  onDeleted: (profileId: string) => void;
  onProfileChanged: () => void;
  onNotify: (message: string) => void;
}

export function ProfilesPanel({
  profiles,
  activeProfileId,
  onSelect,
  onDeleted,
  onProfileChanged,
  onNotify,
}: Props) {
  const [pendingId, setPendingId] = useState<string | null>(null);
  const [workingId, setWorkingId] = useState<string | null>(null);
  const orderedProfiles = sortProfilesByRecency(profiles);
  const readyProfiles = orderedProfiles.filter((profile) => profile.readyMade);
  const customProfiles = orderedProfiles.filter((profile) => !profile.readyMade);
  const pending = profiles.find((profile) => profile.id === pendingId) ?? null;
  const canDelete = customProfiles.length > 0 && profiles.length > 1;
  const [tab, setTab] = useState<"vantage" | "custom">(() => {
    const active = profiles.find((profile) => profile.id === activeProfileId);
    if (active) return active.readyMade ? "vantage" : "custom";
    return readyProfiles.length > 0 ? "vantage" : "custom";
  });

  const confirmAction = () => {
    if (!pending || workingId) return;
    const profile = pending;
    setWorkingId(profile.id);
    const action = profile.readyMade
      ? api.uninstallProfile(profile.id)
      : api.deleteProfile(profile.id);
    void action
      .then(() => {
        setPendingId(null);
        if (profile.readyMade) {
          onProfileChanged();
          onNotify(`Uninstalled ${profile.name} — profile kept`);
        } else {
          onDeleted(profile.id);
          onNotify(`Deleted ${profile.name}`);
        }
      })
      .catch((error: unknown) => {
        onNotify(error instanceof Error ? error.message : "Profile action failed");
      })
      .finally(() => setWorkingId(null));
  };

  const renderProfile = (profile: ProfileSummary) => {
    const active = profile.id === activeProfileId;
    const busy = workingId === profile.id;
    const isReady = profile.readyMade;
    return (
      <div key={profile.id} className="profile-card" data-active={active}>
        <button
          type="button"
          className="profile-main"
          aria-pressed={active}
          onClick={() => onSelect(profile.id)}
          title={`Make ${profile.name} active`}
        >
          <span className="profile-radio" aria-hidden="true" />
          <span className="profile-text">
            <span className="profile-name-line">
              <span className="row-title truncate">{profile.name}</span>
              {active ? (
                <Pill tone="ready" dot>
                  Active
                </Pill>
              ) : null}
              {isReady && !profile.installed ? <Pill>Not installed</Pill> : null}
            </span>
            <span className="row-sub mono profile-meta truncate">
              {profile.mcVersion} · {loaderLabels[profile.loader]} · {profile.runtime} ·{" "}
              {profile.installed
                ? `${profile.modCount} mods`
                : "Not installed — launch to reinstall"}
            </span>
          </span>
        </button>
        {isReady ? (
          profile.installed ? (
            <button
              type="button"
              className="btn btn--ghost btn--sm profile-action"
              disabled={busy}
              title={`Uninstall ${profile.name}`}
              aria-label={`Uninstall ${profile.name}`}
              onClick={() => setPendingId(profile.id)}
            >
              <PackageMinus size={13} /> Uninstall
            </button>
          ) : null
        ) : (
          <button
            type="button"
            className="btn btn--ghost btn--sm profile-action"
            disabled={!canDelete || busy}
            title={
              canDelete ? `Delete ${profile.name}` : "At least one profile must remain"
            }
            aria-label={`Delete ${profile.name}`}
            onClick={() => setPendingId(profile.id)}
          >
            <Trash2 size={13} /> Delete
          </button>
        )}
      </div>
    );
  };

  return (
    <Tabs.Root
      value={tab}
      onValueChange={(value) => setTab(value === "custom" ? "custom" : "vantage")}
    >
      <section className="flat-card profiles-panel" aria-label="Profiles">
        <div className="card-head profiles-head">
          <div>
            <h2 className="section-title">Profiles</h2>
            <div className="row-sub">
              Click a profile to make it active. Vantage profiles stay listed when
              uninstalled.
            </div>
          </div>
          <Tabs.List className="profile-tabs" aria-label="Profile collections">
            <Tabs.Trigger value="vantage" className="profile-tab">
              Vantage profiles
              <span className="profile-tab-count">{readyProfiles.length}</span>
            </Tabs.Trigger>
            <Tabs.Trigger value="custom" className="profile-tab">
              My profiles
              <span className="profile-tab-count">{customProfiles.length}</span>
            </Tabs.Trigger>
          </Tabs.List>
        </div>

        <Tabs.Content value="vantage" className="card-body profiles-panel-body">
          {readyProfiles.length > 0 ? (
            <div className="profile-grid">{readyProfiles.map(renderProfile)}</div>
          ) : (
            <div className="row-sub">Ready-made Vantage profiles are created automatically.</div>
          )}
        </Tabs.Content>

        <Tabs.Content value="custom" className="card-body profiles-panel-body">
          {customProfiles.length > 0 ? (
            <div className="profile-grid">{customProfiles.map(renderProfile)}</div>
          ) : (
            <div className="row-sub">
              No custom profiles yet. Use + New Profile or Import bundle to create one.
            </div>
          )}
        </Tabs.Content>

        {pending ? (
          <div className="profiles-confirm-wrap">
            <div className="profile-confirm" role="alert">
              <div className="flex items-start gap-2">
                <AlertTriangle size={15} className="profile-confirm-icon" />
                <div className="min-w-0">
                  <div className="row-title">
                    {pending.readyMade
                      ? `Uninstall ${pending.name}?`
                      : `Delete ${pending.name}?`}
                  </div>
                  <div className="row-sub">
                    {pending.readyMade
                      ? "Removes this profile's instance files — including singleplayer saves and worlds — and its snapshots. The Vantage profile and its tracked playtime stay listed so you can launch and reinstall it later."
                      : "Removes its instance files (including singleplayer saves and worlds), snapshots and measured session stats. This cannot be undone."}
                  </div>
                </div>
              </div>
              <div className="chip-row">
                <button
                  type="button"
                  className="btn btn--sm btn--danger"
                  disabled={workingId === pending.id}
                  onClick={() => void confirmAction()}
                >
                  {workingId === pending.id
                    ? pending.readyMade
                      ? "Uninstalling…"
                      : "Deleting…"
                    : pending.readyMade
                      ? "Uninstall files"
                      : "Delete permanently"}
                </button>
                <button
                  type="button"
                  className="btn btn--sm"
                  disabled={workingId === pending.id}
                  onClick={() => setPendingId(null)}
                >
                  Cancel
                </button>
              </div>
            </div>
          </div>
        ) : null}
      </section>
    </Tabs.Root>
  );
}
