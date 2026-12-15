export type ReferenceTier = 'local_leaders' | 'us_vanguard' | 'rising_challengers';

export type FreshnessStatus = 'fresh' | 'slow' | 'stale' | 'unknown';

export const REFERENCE_TIERS: readonly ReferenceTier[] = [
	'local_leaders',
	'us_vanguard',
	'rising_challengers',
];

export interface TierHealthSummary {
	tier: ReferenceTier;
	targetMin: number;
	total: number;
	fresh: number;
	slow: number;
	stale: number;
	unknown: number;
	defaultCadenceDays: number;
	meetsTarget: boolean;
}

export interface CreatorHealthAlert {
	creatorId: string;
	title: string;
	referenceTier: ReferenceTier;
	marketLang: string;
	daysSinceLastUpload: number | null;
	medianUploadIntervalDays: number | null;
	freshnessStatus: FreshnessStatus;
	reason: string;
}

export interface RadarHealthReport {
	accountId: string;
	channelId: string;
	channelName: string;
	nicheTopic: string;
	evaluatedAtMs: number;
	totalCreators: number;
	freshCount: number;
	slowCount: number;
	staleCount: number;
	unknownCount: number;
	tiers: TierHealthSummary[];
	staleCreators: CreatorHealthAlert[];
	slowUsVanguardCreators: CreatorHealthAlert[];
	readyForTriTierSynthesis: boolean;
	recommendations: string[];
}

export interface CreatorUpdatePatch {
	referenceTier?: ReferenceTier;
	marketLang?: string;
	cadenceTargetDays?: number;
	clearCadenceTarget?: boolean;
	subscriberCount?: number;
	title?: string;
	notes?: string;
}

export interface StaleCreatorNotice {
	creatorId: string;
	title: string;
	referenceTier: ReferenceTier;
	lastUploadAtMs: number | null;
	medianUploadIntervalDays: number | null;
}

export interface StudyTierCoverage {
	localLeadersCount: number;
	usVanguardCount: number;
	risingChallengersCount: number;
	readyForTriTierSynthesis: boolean;
}

export interface StudyTierGroups {
	localCalibrationCreatorIds: string[];
	usVanguardCreatorIds: string[];
	risingSignalsCreatorIds: string[];
}

export function normalizeTier(raw?: string | null): ReferenceTier {
	if (raw === 'local_leaders' || raw === 'us_vanguard' || raw === 'rising_challengers') {
		return raw;
	}
	return 'us_vanguard';
}

export function normalizeFreshness(raw?: string | null): FreshnessStatus {
	if (raw === 'fresh' || raw === 'slow' || raw === 'stale' || raw === 'unknown') {
		return raw;
	}
	return 'unknown';
}

export function defaultLangForTier(tier: ReferenceTier): string {
	return tier === 'local_leaders' ? 'fr' : 'en';
}

export function defaultCadenceForTier(tier: ReferenceTier): number {
	if (tier === 'local_leaders') return 21;
	if (tier === 'rising_challengers') return 14;
	return 7;
}

export function tierTitle(tier: ReferenceTier): string {
	switch (tier) {
		case 'local_leaders':
			return '1. Marché Cible (FR)';
		case 'us_vanguard':
			return '2. Avant-Garde US';
		case 'rising_challengers':
			return '3. En Croissance';
	}
}

export function tierShortLabel(tier: ReferenceTier): string {
	switch (tier) {
		case 'local_leaders':
			return 'Marché FR';
		case 'us_vanguard':
			return 'Avant-Garde US';
		case 'rising_challengers':
			return 'En Croissance';
	}
}

export function tierBadgeCode(tier: ReferenceTier): string {
	switch (tier) {
		case 'local_leaders':
			return 'FR';
		case 'us_vanguard':
			return 'US';
		case 'rising_challengers':
			return 'Croissance';
	}
}

export function tierSubtitle(tier: ReferenceTier): string {
	switch (tier) {
		case 'local_leaders':
			return 'Ton, langue & titres FR · ≤ 21 j';
		case 'us_vanguard':
			return 'Qualité, motion & rythme · cible ≤ 7 j';
		case 'rising_challengers':
			return 'Traction récente sans notoriété · ≤ 14 j';
	}
}

export function freshnessLabel(status: FreshnessStatus): string {
	switch (status) {
		case 'fresh':
			return 'Frais';
		case 'slow':
			return 'Lent';
		case 'stale':
			return 'Dormant';
		case 'unknown':
			return 'Non synchro';
	}
}

export function freshnessTone(status: FreshnessStatus): 'ok' | 'warn' | 'err' | 'idle' {
	switch (status) {
		case 'fresh':
			return 'ok';
		case 'slow':
			return 'warn';
		case 'stale':
			return 'err';
		case 'unknown':
			return 'idle';
	}
}

export function formatCadenceDays(days: number | null | undefined): string {
	if (days == null || !Number.isFinite(days) || days <= 0) return '—';
	const rounded = Math.round(days * 10) / 10;
	const formatted = Number.isInteger(rounded)
		? String(rounded)
		: rounded.toFixed(1).replace('.', ',');
	return `${formatted} j`;
}

export function formatRelativeDays(
	publishedAtMs: number | null | undefined,
	nowMs = Date.now(),
): string {
	if (!publishedAtMs || !Number.isFinite(publishedAtMs) || publishedAtMs <= 0) return '—';
	const diffDays = Math.floor((nowMs - publishedAtMs) / 86_400_000);
	if (diffDays < 1) return 'Aujourd’hui';
	if (diffDays < 60) return `il y a ${diffDays} j`;
	const months = Math.floor(diffDays / 30);
	return `il y a ${months} mois`;
}

export function formatVelocity(score: number | null | undefined): string {
	if (score == null || !Number.isFinite(score) || score <= 0) return '—';
	const formatted = (Math.round(score * 10) / 10).toFixed(1).replace('.', ',');
	return `×${formatted}`;
}
