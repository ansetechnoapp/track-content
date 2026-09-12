"use client";

import { useEffect, useRef, type ReactNode } from "react";
import { Provider } from "react-redux";
import { bindIdeaDraftStore, bindProductionWorkspace } from "./bridges";
import { preferencesHydrateRequested } from "./preferences-slice";
import { toolsHydrateRequested } from "./tools-slice";
import { store } from "./store";

export default function StoreProvider({ children }: { children: ReactNode }) {
  const bound = useRef(false);

  useEffect(() => {
    if (bound.current) return;
    bound.current = true;
    store.dispatch(preferencesHydrateRequested());
    store.dispatch(toolsHydrateRequested());
    const unbindWorkspace = bindProductionWorkspace(store.dispatch);
    const unbindIdeaDrafts = bindIdeaDraftStore(store.dispatch);
    return () => {
      unbindWorkspace();
      unbindIdeaDrafts();
      bound.current = false;
    };
  }, []);

  return <Provider store={store}>{children}</Provider>;
}
