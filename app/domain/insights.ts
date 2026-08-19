import type { Platform } from "./platform";

export type AuditFlag = {
  label: string;
  detail: string;
  tone: "positive" | "neutral" | "caution";
};

export type ChannelAudit = {
  platform?: Platform;
  titleAverageLength: number | null;
  titleQuestionShare: number;
  titleNumberShare: number;
  shortShare: number | null;
  medianViews: number | null;
  viewsPerSubscriber: number | null;
  recentThemes: string[];
  repeatedTerms: string[];
  flags: AuditFlag[];
  averageDurationSeconds?: number | null;
  topPerformers?: string[];
  underperformers?: string[];
  opportunities?: string[];
};

export type ComparisonRow = {
  platform?: Platform;
  channelId: string;
  channelName: string;
  handle: string;
  url: string;
  capturedAt: string;
  subscriberCount: number | null;
  videoCount: number | null;
  totalViews: number | null;
  postsLast30Days: number;
  postsLast90Days: number;
  averageDaysBetweenUploads: number | null;
  medianViews: number | null;
  averageViews?: number | null;
  averageLikes?: number | null;
  averageComments?: number | null;
  medianViewsPerSubscriber: number | null;
  likeRate: number | null;
  shortShare: number | null;
  themes: string[];
  latestVideoTitle: string | null;
  audit: ChannelAudit;
  error?: string;
};

export type ChannelComparison = {
  capturedAt: string;
  requestedIds: string[];
  results: ComparisonRow[];
  sourceNote: string;
};

export type KeywordResult = {
  term: string;
  frequency: number;
  channelCount: number;
  recentFrequency: number;
  trend: "en hausse" | "stable" | "à surveiller";
  source: "titres" | "descriptions" | "suggestion YouTube" | "hashtags";
  profileIds?: string[];
  confidence?: "faible" | "moyenne" | "forte";
  phraseType?: "sujet" | "format" | "promesse" | "intention" | "hashtag";
};

export type KeywordResearch = {
  platform?: Platform;
  mode?: "keywords" | "trends";
  query: string;
  capturedAt: string;
  results: KeywordResult[];
  suggestions: string[];
  selectedChannelIds: string[];
  googleTrendsUrl: string;
  sourceNote: string;
  region?: string | null;
  language?: string | null;
};

export type VideoAnalysisReport = {
  platform?: Platform;
  videoId: string;
  videoUrl: string;
  title: string;
  description: string;
  publishedAt: string | null;
  durationSeconds: number | null;
  thumbnail: string;
  views: number | null;
  likes: number | null;
  channelName: string | null;
  transcriptStatus: "captions disponibles" | "indisponible" | "mode local requis";
  transcriptExcerpt: string | null;
  structure: Array<{ label: string; detail: string; timestamp?: string }>;
  patterns: string[];
  inspiration: string[];
  caution: string;
  createdAt: string;
  audience?: string;
  promise?: string;
  format?: string;
  pace?: string;
  hashtags?: string[];
  adaptationPlan?: string[];
};
