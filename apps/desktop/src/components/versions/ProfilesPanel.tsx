import { AlertTriangle, Trash2 } from "lucide-react";
import { useState } from "react";
import { api } from "../../lib/ipc";
import { loaderLabels } from "../../lib/labels";
import type { ProfileSummary } from "../../lib/types";
import { Pill } from "../common";

interface Props {
  profiles: ProfileSummary[];
  activeProfileId: string | null;
  onSelect: (profileId: string) => void;
  onDeleted: (profileId: string) => void;
  onNotify: (message: string) => void;
}

export function ProfilesPanel({
  profiles,
  activeProfileId,
  onSelect,
  onDeleted,
  onNotify,
}: Props) {
  const [pendingId, setPendingId] = useState<string | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const pending = profiles.find((profile) => profile.id === pendingId) ?? null;
  const canDelete = profiles.length > 1;

  const confirmDelete = () => {
    if (!pending || deletingId) return;
    const profile = pending;
    setDeletingId(profile.id);
    void api
      .deleteProfile(profile.id)
      .then(() => {
        setPendingId(null);
        onDeleted(profile.id);
        onNotify(`Deleted ${profile.name}`);
      })
      .catch((error: unknown) => {
        onNotify(error instanceof Error ? error.message : "Profile deletion failed");
      })
      .finally(() => setDeletingId(null));
  };

  return (
    <section className="flat-card profiles-panel" aria-label="Profiles">
      <div className="card-head">
        <div>
          <h2 className="section-title">Profiles</h2>
          <div className="row-sub">
            {profiles.length} local {profiles.length === 1 ? "profile" : "profiles"} · click a
            profile to make it active
          </div>
        </div>
      </div>
      <div className="card-body profiles-panel-body">
        <div className="profile-grid">
          {profiles.map((profile) => {
            const active = profile.id === activeProfileId;
            const busy = deletingId === profile.id;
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
                    </span>
                    <span className="row-sub mono profile-meta truncate">
                      {profile.mcVersion} · {loaderLabels[profile.loader]} · {profile.runtime} ·{" "}
                      {profile.modCount} mods
                    </span>
                  </span>
                </button>
                <button
                  type="button"
                  className="btn btn--ghost btn--sm profile-delete"
                  disabled={!canDelete || busy}
                  title={
                    canDelete
                      ? `Delete ${profile.name}`
                      : "At least one profile must remain"
                  }
                  aria-label={`Delete ${profile.name}`}
                  onClick={() => setPendingId(profile.id)}
                >
                  <Trash2 size={13} /> Delete
                </button>
              </div>
            );
          })}
        </div>

        {pending ? (
          <div className="profile-confirm" role="alert">
            <div className="flex items-start gap-2">
              <AlertTriangle size={15} className="profile-confirm-icon" />
              <div className="min-w-0">
                <div className="row-title">Delete {pending.name}?</div>
                <div className="row-sub">
                  Removes its instance files, snapshots and measured session stats. This cannot be
                  undone.
                </div>
              </div>
            </div>
            <div className="chip-row">
              <button
                type="button"
                className="btn btn--sm btn--danger"
                disabled={deletingId === pending.id}
                onClick={() => void confirmDelete()}
              >
                {deletingId === pending.id ? "Deleting…" : "Delete permanently"}
              </button>
              <button
                type="button"
                className="btn btn--sm"
                disabled={deletingId === pending.id}
                onClick={() => setPendingId(null)}
              >
                Cancel
              </button>
            </div>
          </div>
        ) : null}
      </div>
    </section>
  );
}
