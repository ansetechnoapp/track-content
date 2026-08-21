import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  experimental: {
    // vinext applies this limit to multipart POSTs before a route handler runs.
    // The video route enforces the stricter 250 MB limit itself.
    serverActions: { bodySizeLimit: "300mb" },
  },
};

export default nextConfig;
