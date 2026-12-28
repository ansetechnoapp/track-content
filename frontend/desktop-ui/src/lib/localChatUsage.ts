/**
 * Types et formateurs purs pour le suivi Quotas, Context Window & Relais (Lot Q2).
 */

export interface QuotaWindowSnapshot {
  label: string;
  windowMinutes: number;
  usedPercent: number | null;
  resetsAtMs: number | null;
  pacePercent: number | null;
  source: string;
  note: string | null;
}

export interface ProviderQuotaSnapshot {
  providerId: string;
  label: string;
  accountSlot: string;
  ready: boolean;
  provenance: 'server' | 'local_estimated' | 'unavailable' | string;
  provenanceLabel: string;
  primary: QuotaWindowSnapshot | null;
  secondary: QuotaWindowSnapshot | null;
  local5hTokens: number;
  local7dTokens: number;
  local5hTurns: number;
  local7dTurns: number;
  cooldownUntilMs: number | null;
  updatedAtMs: number;
  note: string | null;
}

export interface ThreadContextSnapshot {
  threadId: string;
  providerId: string;
  modelId: string;
  activeContextTokens: number;
  contextWindowMax: number;
  usedPercent: number;
  cacheReadTokens: number;
  cacheHitPercent: number | null;
  sessionTotalTokens: number;
  turnsCounted: number;
  updatedAtMs: number;
}

export interface FallbackPolicy {
  mode: 'ask' | 'auto';
  order: string[];
  allowClaudeOauthProbe: boolean;
}

export interface MediaQuotaItem {
  id: string;
  label: string;
  usedPercent: number;
  summary: string;
  inCooldown?: boolean;
}

export interface MediaQuotasSnapshot {
  stt: {
    utcDay: string;
    providers: MediaQuotaItem[];
  } | null;
  creative: MediaQuotaItem[];
}

export interface ChatUsageStatusPayload {
  ok: boolean;
  updatedAtMs: number;
  providers: ProviderQuotaSnapshot[];
  threadContext: ThreadContextSnapshot | null;
  fallbackPolicy: FallbackPolicy;
  mediaQuotas: MediaQuotasSnapshot | null;
}

export interface FallbackTargetSuggestion {
  providerId: string;
  providerLabel: string;
  modelId: string;
  usedPercent: number | null;
}

export interface FallbackOfferState {
  threadId: string;
  fromProviderId: string;
  errorKind: 'quota_exhausted' | 'rate_limit_transient';
  errorMessage: string;
  resetsAtText: string | null;
  toolsExecutedCount: number;
  suggested: FallbackTargetSuggestion | null;
  originalPrompt: string;
}

export type QuotaTone = 'neutral' | 'warn' | 'danger';

export function quotaTone(percent: number | null | undefined): QuotaTone {
  if (typeof percent !== 'number' || !Number.isFinite(percent)) return 'neutral';
  if (percent >= 90) return 'danger';
  if (percent >= 70) return 'warn';
  return 'neutral';
}

export function formatTokenCompact(tokens: number): string {
  if (!Number.isFinite(tokens) || tokens <= 0) return '0';
  if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(1).replace(/\.0$/, '')}M`;
  if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}k`;
  return String(Math.round(tokens));
}

export function formatResetCountdown(resetsAtMs: number | null | undefined, nowMs = Date.now()): string | null {
  if (!resetsAtMs || !Number.isFinite(resetsAtMs)) return null;
  const diffSec = Math.max(0, Math.floor((resetsAtMs - nowMs) / 1000));
  if (diffSec < 60) return 'reset imminent';
  const totalMin = Math.floor(diffSec / 60);
  const days = Math.floor(totalMin / (60 * 24));
  const hours = Math.floor((totalMin % (60 * 24)) / 60);
  const mins = totalMin % 60;
  if (days > 0) return `reset dans ${days}j ${hours}h`;
  if (hours > 0) return `reset dans ${hours}h ${String(mins).padStart(2, '0')}m`;
  return `reset dans ${mins}m`;
}

export function formatFreshness(updatedAtMs: number | null | undefined, nowMs = Date.now()): string {
  if (!updatedAtMs) return '';
  const diffSec = Math.max(0, Math.floor((nowMs - updatedAtMs) / 1000));
  if (diffSec < 45) return 'à l’instant';
  const min = Math.floor(diffSec / 60);
  if (min < 60) return `il y a ${min} min`;
  const h = Math.floor(min / 60);
  return `il y a ${h} h`;
}

/** Retourne le résumé compact pour l'en-tête d'un fournisseur dans ChatModelPicker. */
export function compactProviderQuotaLine(q: ProviderQuotaSnapshot | undefined): {
  text: string | null;
  tone: QuotaTone;
} {
  if (!q) return { text: null, tone: 'neutral' };
  const p = q.primary?.usedPercent;
  const s = q.secondary?.usedPercent;
  if (typeof p === 'number' && typeof s === 'number') {
    const worst = Math.max(p, s);
    return {
      text: `${q.primary?.label ?? '5h'} ${Math.round(p)}% · ${q.secondary?.label ?? '7j'} ${Math.round(s)}%`,
      tone: quotaTone(worst),
    };
  }
  if (typeof p === 'number') {
    return {
      text: `${q.primary?.label ?? '5h'} ${Math.round(p)}%`,
      tone: quotaTone(p),
    };
  }
  if (q.local5hTurns > 0) {
    return {
      text: `${q.local5hTurns} tour${q.local5hTurns > 1 ? 's' : ''} (5h)`,
      tone: 'neutral',
    };
  }
  return { text: null, tone: 'neutral' };
}

/** Calcule le pourcentage et le libellé de la micro-pilule anneau dans `.lc-context-strip`. */
export function computeRingIndicator(
  activeProvider: ProviderQuotaSnapshot | undefined,
  threadContext: ThreadContextSnapshot | null,
): {
  percent: number | null;
  label: string;
  tone: QuotaTone;
  tooltip: string;
} {
  const ctxPct = threadContext && threadContext.turnsCounted > 0 ? threadContext.usedPercent : null;
  const pPct = activeProvider?.primary?.usedPercent ?? null;
  const sPct = activeProvider?.secondary?.usedPercent ?? null;
  const quotaWorst =
    typeof pPct === 'number' && typeof sPct === 'number'
      ? Math.max(pPct, sPct)
      : (pPct ?? sPct);

  // Priorité visuelle : si une limite abonnement >= 70% est tendue, l'afficher en priorité ; sinon la Context Window du fil.
  if (typeof quotaWorst === 'number' && (quotaWorst >= 70 || ctxPct === null)) {
    const parts = [activeProvider?.label ?? 'Abonnement'];
    if (typeof pPct === 'number') parts.push(`5h ${Math.round(pPct)}%`);
    if (typeof sPct === 'number') parts.push(`7j ${Math.round(sPct)}%`);
    if (typeof ctxPct === 'number') parts.push(`Contexte ${Math.round(ctxPct)}%`);
    return {
      percent: quotaWorst,
      label: `${Math.round(quotaWorst)}%`,
      tone: quotaTone(quotaWorst),
      tooltip: `${parts.join(' · ')} — cliquer pour les détails`,
    };
  }
  if (typeof ctxPct === 'number') {
    return {
      percent: ctxPct,
      label: `${Math.round(ctxPct)}%`,
      tone: quotaTone(ctxPct),
      tooltip: `Contexte du fil : ${formatTokenCompact(threadContext!.activeContextTokens)} / ${formatTokenCompact(threadContext!.contextWindowMax)} (${Math.round(ctxPct)}%) — cliquer pour les quotas`,
    };
  }
  return {
    percent: null,
    label: '—',
    tone: 'neutral',
    tooltip: 'Quotas d’abonnements & fenêtre de contexte — cliquer pour consulter',
  };
}
