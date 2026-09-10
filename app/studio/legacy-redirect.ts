import { redirect } from "next/navigation";
import { normalizeStudioRoute, studioSearch, toolsHref, type StudioEnvironment, type StudioRoute } from "../features/studio/studio-session";

type SearchParams = Record<string, string | string[] | undefined>;

export async function redirectLegacy(
  environment: StudioEnvironment,
  searchParams: Promise<SearchParams> | SearchParams | undefined,
  extra: Partial<StudioRoute> = {},
): Promise<never> {
  const source = searchParams ? await searchParams : {};
  const first = (value: string | string[] | undefined) => Array.isArray(value) ? value[0] : value;
  const route = normalizeStudioRoute({
    environment,
    projectId: first(source.projectId) || extra.projectId || "",
    ideaId: first(source.ideaId) || extra.ideaId || "",
    draftId: first(source.draftId) || extra.draftId || "",
    capcutDraftId: first(source.capcutDraftId) || extra.capcutDraftId || "",
    capcutMediaId: first(source.capcutMediaId) || extra.capcutMediaId || "",
    view: (first(source.view) || extra.view || "cockpit") as StudioRoute["view"],
    tool: (first(source.tool) || extra.tool || "speech") as StudioRoute["tool"],
  } satisfies Partial<StudioRoute>);
  redirect(environment === "tools" ? toolsHref(route) : `/studio${studioSearch(route)}`);
}
