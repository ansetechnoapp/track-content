export const runtime = "edge";
export const dynamic = "force-dynamic";

const LOCAL_RENDERER_URL = "http://127.0.0.1:8788/api/video/contact-sheet";

export async function POST(request: Request) {
  try {
    const formData = await request.formData();
    const response = await fetch(LOCAL_RENDERER_URL, { method: "POST", body: formData });
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch {
    return Response.json({ error: "Le moteur vidéo local n’est pas démarré. Lancez le projet avec npm run dev." }, { status: 503 });
  }
}
