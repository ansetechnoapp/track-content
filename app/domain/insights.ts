export type AuditFlag = {
  label: string;
  detail: string;
  tone: "positive" | "neutral" | "caution";
};

export type ChannelAudit = {
  titleAverageLength: number | null;
  titleQuestionShare: number;
  titleNumberShare: number;
  shortShare: number | null;
  medianViews: number | null;
  viewsPerSubscriber: number | null;
  recentThemes: string[];
  repeatedTerms: string[];
  flags: AuditFlag[];
};

export type ComparisonRow = {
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
  source: "titres" | "descriptions" | "suggestion YouTube";
};

export type KeywordResearch = {
  query: string;
  capturedAt: string;
  results: KeywordResult[];
  suggestions: string[];
  selectedChannelIds: string[];
  googleTrendsUrl: string;
  sourceNote: string;
};

export type VideoAnalysisReport = {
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
};

