import type { Platform } from "./platform";

export type LinkItem = {
  label: string;
  url: string;
  source?: string;
};

export type Video = {
  id: string;
  title: string;
  description: string;
  publishedAt: string;
  updatedAt: string | null;
  views: number | null;
  likes: number | null;
  comments: number | null;
  durationSeconds: number | null;
  thumbnail: string;
  url: string;
  isShort: boolean;
};

export type ChannelPerformance = {
  sampleSize: number;
  averageViews: number | null;
  averageLikes: number | null;
  averageComments: number | null;
  likeRate: number | null;
};

export type ChannelData = {
  platform?: Platform;
  channelId: string;
  url: string;
  name: string;
  handle: string;
  description: string;
  avatar: string;
  subscribers: string;
  subscriberCount: number | null;
  videoCount: number | null;
  totalViews: number | null;
  joinedDate: string;
  country: string;
  lastUploadAt: string | null;
  postsLast30Days: number;
  postsLast90Days: number;
  averageDaysBetweenUploads: number | null;
  postingFrequency: string;
  links: LinkItem[];
  themes: string[];
  keywords: string[];
  videos: Video[];
  performance: ChannelPerformance;
  capturedAt: string;
  sourceNote: string;
};
