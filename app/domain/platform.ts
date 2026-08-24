export type Platform = "youtube" | "tiktok";

export type PlatformCapabilities = {
  profileStats: boolean;
  videoStats: boolean;
  captions: boolean;
  suggestions: boolean;
  hashtags: boolean;
};

export type PublicContent = {
  id: string;
  platform: Platform;
  profileId: string;
  channelName?: string | null;
  title: string;
  description: string;
  publishedAt: string | null;
  durationSeconds: number | null;
  views: number | null;
  likes: number | null;
  comments: number | null;
  thumbnail: string | null;
  url: string;
  isShort: boolean;
  hashtags: string[];
  firstSeenAt?: string;
  lastSeenAt?: string;
};

export type PublicProfile = {
  platform: Platform;
  profileId: string;
  profileUrl: string;
  name: string;
  handle: string;
  description: string;
  avatar: string | null;
  followers: number | null;
  followersText: string;
  totalViews: number | null;
  totalVideos: number | null;
  country: string | null;
  joinedDate: string | null;
  links: Array<{ label: string; url: string; source?: string }>;
  keywords: string[];
  themes: string[];
  contents: PublicContent[];
  capturedAt: string;
  sourceNote: string;
  capabilities: PlatformCapabilities;
};

export type PlatformAdapter = {
  platform: Platform;
  normalizeProfileUrl(rawUrl: string): string;
  normalizeContentUrl(rawUrl: string): { url: string; contentId: string };
  fetchProfile(rawUrl: string): Promise<PublicProfile>;
  fetchContent(rawUrl: string): Promise<PublicContent & { captions: Array<{ startSeconds: number; text: string }> }>;
};
