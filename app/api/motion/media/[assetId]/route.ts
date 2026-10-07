import { proxyMotionMediaAsset } from "../proxy";

export const runtime = "edge";
export const dynamic = "force-dynamic";

export async function GET(request: Request, context: { params: Promise<{ assetId: string }> }) {
  const { assetId } = await context.params;
  return proxyMotionMediaAsset(request, assetId, "GET");
}

export async function DELETE(request: Request, context: { params: Promise<{ assetId: string }> }) {
  const { assetId } = await context.params;
  return proxyMotionMediaAsset(request, assetId, "DELETE");
}
