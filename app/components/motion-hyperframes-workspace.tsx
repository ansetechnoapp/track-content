"use client";

import { useState } from "react";
import MotionTemplateWorkspace from "./motion-template-workspace";

type Props = { projectId?: string; linkedDraftId?: string };
type WorkspaceTab = "templates" | "editor" | "advanced";

export default function MotionHyperFramesWorkspace({ projectId = "", linkedDraftId = "" }: Props) {
  const [activeTab, setActiveTab] = useState<WorkspaceTab>("templates");
  return <MotionTemplateWorkspace
    toolId="motion-hyperframes"
    projectId={projectId}
    linkedDraftId={linkedDraftId}
    activeTab={activeTab}
    onTabChange={setActiveTab}
  />;
}

