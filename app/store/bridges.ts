import type { Dispatch } from "@reduxjs/toolkit";
import { ideaDraftStore } from "../features/ideas/idea-draft-store";
import { productionWorkspace } from "../features/production/workspace-store";
import { ideaDraftsSnapshotReceived } from "./idea-drafts-slice";
import { workspaceSnapshotReceived } from "./workspace-slice";

type StoreDispatch = Dispatch;

export function bindProductionWorkspace(dispatch: StoreDispatch): () => void {
  const publish = () => dispatch(workspaceSnapshotReceived(productionWorkspace.get()));
  const unsubscribe = productionWorkspace.subscribe(publish);
  publish();
  void productionWorkspace.initialize().then(publish).catch(publish);
  return unsubscribe;
}

export function bindIdeaDraftStore(dispatch: StoreDispatch): () => void {
  const publish = () => dispatch(ideaDraftsSnapshotReceived(ideaDraftStore.get()));
  const unsubscribe = ideaDraftStore.subscribe(publish);
  publish();
  void ideaDraftStore.initialize().then(publish).catch(publish);
  return unsubscribe;
}

