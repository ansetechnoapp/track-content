import { proxyMotionMediaUpload } from "./proxy";

export const runtime = "edge";
export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  return proxyMotionMediaUpload(request);
}
