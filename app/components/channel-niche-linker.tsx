"use client";

import { useState } from "react";
import type { Platform } from "../domain/platform";
import type { NicheLinkRole } from "../lib/channel-niches";
import {
  useLinkChannelNicheMutation,
  useNichesCatalogQuery,
  useUnlinkChannelNicheMutation,
  useUpsertCustomNicheMutation,
} from "../store/api";

type ChannelSummary = {
  channelId: string;
  platform: Platform;
  channelName: string;
};

const ROLE_LABELS: Record<NicheLinkRole, string> = {
  core: "Cœur",
  adjacent: "Adjacent",
  experiment: "Test",
};

const ROLE_STYLE: Record<NicheLinkRole, { bg: string; fg: string; border: string }> = {
  core: { bg: "rgba(34, 197, 94, 0.14)", fg: "#166534", border: "rgba(34, 197, 94, 0.38)" },
  adjacent: { bg: "rgba(59, 130, 246, 0.14)", fg: "#1e40af", border: "rgba(59, 130, 246, 0.35)" },
  experiment: { bg: "rgba(245, 158, 11, 0.15)", fg: "#92400e", border: "rgba(245, 158, 11, 0.38)" },
};

export function NicheToChannelsBar({
  nicheId,
  nicheLabel,
  channels,
}: {
  nicheId: string;
  nicheLabel: string;
  channels: ChannelSummary[];
}) {
  const { data: catalog } = useNichesCatalogQuery();
  const [linkChannelNiche, linkState] = useLinkChannelNicheMutation();
  const [unlinkChannelNiche, unlinkState] = useUnlinkChannelNicheMutation();
  const [role, setRole] = useState<NicheLinkRole>("core");
  const [feedback, setFeedback] = useState<string | null>(null);
  const busy = linkState.isLoading || unlinkState.isLoading;

  const links = catalog?.links || [];
  const linkedMap = new Map(
    links
      .filter((link) => link.nicheId === nicheId)
      .map((link) => [`${link.platform}:${link.channelId}`, link]),
  );

  async function toggle(channel: ChannelSummary) {
    setFeedback(null);
    const key = `${channel.platform}:${channel.channelId}`;
    const existing = linkedMap.get(key);
    try {
      if (existing) {
        await unlinkChannelNiche({
          channelId: channel.channelId,
          platform: channel.platform,
          nicheId,
        }).unwrap();
        setFeedback(`« ${nicheLabel} » déliée de ${channel.channelName}.`);
      } else {
        await linkChannelNiche({
          channelId: channel.channelId,
          platform: channel.platform,
          nicheId,
          role,
        }).unwrap();
        setFeedback(`« ${nicheLabel} » reliée à ${channel.channelName} (${ROLE_LABELS[role]}).`);
      }
    } catch (error) {
      setFeedback(error instanceof Error ? error.message : "Action impossible.");
    }
  }

  return (
    <div
      className="niche-inspector-block"
      style={{
        display: "grid",
        gap: "8px",
        padding: "10px 12px",
        borderRadius: "10px",
        border: "1px solid rgba(15, 23, 42, 0.12)",
        background: "rgba(15, 23, 42, 0.02)",
      }}
    >
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "8px", flexWrap: "wrap" }}>
        <span>Relier en 1 clic à vos chaînes</span>
        <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", fontSize: "12px" }}>
          Rôle :
          <select
            value={role}
            onChange={(event) => setRole(event.target.value as NicheLinkRole)}
            aria-label="Rôle de la niche lors de la liaison"
            style={{ fontSize: "12px", padding: "2px 6px", borderRadius: "6px" }}
          >
            <option value="core">Cœur</option>
            <option value="adjacent">Adjacent</option>
            <option value="experiment">Expérimentation</option>
          </select>
        </label>
      </div>

      {!channels.length ? (
        <p style={{ margin: 0, fontSize: "12px", opacity: 0.72 }}>
          Ajoutez une chaîne dans la watchlist pour activer la liaison en 1 clic.
        </p>
      ) : (
        <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
          {channels.map((channel) => {
            const existing = linkedMap.get(`${channel.platform}:${channel.channelId}`);
            const palette = existing ? ROLE_STYLE[existing.role] : null;
            return (
              <button
                key={`${channel.platform}:${channel.channelId}`}
                type="button"
                disabled={busy}
                aria-pressed={Boolean(existing)}
                onClick={() => void toggle(channel)}
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  gap: "6px",
                  padding: "5px 10px",
                  borderRadius: "999px",
                  fontSize: "12px",
                  fontWeight: 600,
                  cursor: busy ? "wait" : "pointer",
                  border: palette ? `1px solid ${palette.border}` : "1px solid rgba(15, 23, 42, 0.2)",
                  background: palette ? palette.bg : "#fff",
                  color: palette ? palette.fg : "#0f172a",
                }}
              >
                <span>{existing ? "✓" : "+"}</span>
                <span>{channel.channelName}</span>
                {existing ? <small style={{ fontWeight: 500, opacity: 0.85 }}>{ROLE_LABELS[existing.role]}</small> : null}
              </button>
            );
          })}
        </div>
      )}

      {feedback ? <small style={{ fontSize: "11px", opacity: 0.85 }} aria-live="polite">{feedback}</small> : null}
    </div>
  );
}

export function ChannelNichesCell({ channel }: { channel: ChannelSummary }) {
  const { data: catalog } = useNichesCatalogQuery();
  const [linkChannelNiche, linkState] = useLinkChannelNicheMutation();
  const [unlinkChannelNiche, unlinkState] = useUnlinkChannelNicheMutation();
  const [upsertCustomNiche, createState] = useUpsertCustomNicheMutation();
  const [open, setOpen] = useState(false);
  const [newLabel, setNewLabel] = useState("");
  const [newRole, setNewRole] = useState<NicheLinkRole>("core");
  const [error, setError] = useState<string | null>(null);

  const niches = catalog?.niches || [];
  const channelLinks = (catalog?.links || []).filter(
    (link) => link.platform === channel.platform && link.channelId === channel.channelId,
  );
  const linkedById = new Map(channelLinks.map((link) => [link.nicheId, link]));
  const nicheLabelById = new Map(niches.map((niche) => [niche.id, niche.label]));
  const busy = linkState.isLoading || unlinkState.isLoading || createState.isLoading;

  async function toggleNiche(nicheId: string) {
    setError(null);
    try {
      if (linkedById.has(nicheId)) {
        await unlinkChannelNiche({
          channelId: channel.channelId,
          platform: channel.platform,
          nicheId,
        }).unwrap();
      } else {
        await linkChannelNiche({
          channelId: channel.channelId,
          platform: channel.platform,
          nicheId,
          role: newRole,
        }).unwrap();
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Action impossible.");
    }
  }

  async function createAndLink() {
    const label = newLabel.trim();
    if (!label) return;
    setError(null);
    try {
      const created = await upsertCustomNiche({ label, source: "custom" }).unwrap();
      await linkChannelNiche({
        channelId: channel.channelId,
        platform: channel.platform,
        nicheId: created.id,
        role: newRole,
      }).unwrap();
      setNewLabel("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Création impossible.");
    }
  }

  return (
    <div style={{ display: "grid", gap: "6px", width: "100%", paddingTop: "4px" }}>
      <div style={{ display: "flex", alignItems: "center", gap: "6px", flexWrap: "wrap" }}>
        {channelLinks.map((link) => {
          const palette = ROLE_STYLE[link.role];
          return (
            <button
              key={link.nicheId}
              type="button"
              disabled={busy}
              onClick={() => void toggleNiche(link.nicheId)}
              title="Cliquer pour délier cette niche"
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: "4px",
                padding: "2px 8px",
                borderRadius: "999px",
                fontSize: "11px",
                fontWeight: 600,
                border: `1px solid ${palette.border}`,
                background: palette.bg,
                color: palette.fg,
                cursor: busy ? "wait" : "pointer",
              }}
            >
              <span>{link.isPrimary ? "★ " : ""}{nicheLabelById.get(link.nicheId) || link.nicheId}</span>
              <span aria-hidden="true">×</span>
            </button>
          );
        })}
        <button
          type="button"
          className="watchlist-edit-trigger"
          onClick={() => setOpen((current) => !current)}
          aria-expanded={open}
        >
          {open ? "Fermer niches" : channelLinks.length ? `+ Niches (${channelLinks.length})` : "+ Relier une niche"}
        </button>
      </div>

      {open ? (
        <div
          style={{
            display: "grid",
            gap: "8px",
            padding: "8px 10px",
            borderRadius: "8px",
            border: "1px solid rgba(15, 23, 42, 0.14)",
            background: "rgba(15, 23, 42, 0.025)",
          }}
        >
          <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
            {niches.map((niche) => {
              const active = linkedById.has(niche.id);
              return (
                <button
                  key={niche.id}
                  type="button"
                  disabled={busy}
                  aria-pressed={active}
                  onClick={() => void toggleNiche(niche.id)}
                  style={{
                    padding: "3px 8px",
                    borderRadius: "999px",
                    fontSize: "11px",
                    cursor: busy ? "wait" : "pointer",
                    border: active ? "1px solid #16a34a" : "1px solid rgba(15, 23, 42, 0.18)",
                    background: active ? "rgba(34, 197, 94, 0.16)" : "#fff",
                    color: active ? "#166534" : "#0f172a",
                    fontWeight: active ? 600 : 400,
                  }}
                >
                  {active ? "✓ " : "+ "}{niche.label}
                </button>
              );
            })}
          </div>
          <div style={{ display: "flex", gap: "6px", flexWrap: "wrap", alignItems: "center" }}>
            <input
              type="text"
              value={newLabel}
              onChange={(event) => setNewLabel(event.target.value)}
              placeholder="Nouvelle niche rapide…"
              aria-label={`Nouvelle niche pour ${channel.channelName}`}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void createAndLink();
                }
              }}
              style={{ fontSize: "12px", padding: "4px 8px", borderRadius: "6px", minWidth: "170px" }}
            />
            <select
              value={newRole}
              onChange={(event) => setNewRole(event.target.value as NicheLinkRole)}
              aria-label="Rôle par défaut"
              style={{ fontSize: "12px", padding: "4px 6px", borderRadius: "6px" }}
            >
              <option value="core">Cœur</option>
              <option value="adjacent">Adjacent</option>
              <option value="experiment">Test</option>
            </select>
            <button
              type="button"
              className="watchlist-edit-trigger"
              disabled={busy || !newLabel.trim()}
              onClick={() => void createAndLink()}
            >
              Créer & relier
            </button>
          </div>
          {error ? <small style={{ color: "#b91c1c", fontSize: "11px" }} role="alert">{error}</small> : null}
        </div>
      ) : null}
    </div>
  );
}
