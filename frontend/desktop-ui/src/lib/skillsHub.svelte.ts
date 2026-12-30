import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import type { EffectiveStepSkill } from './activePlanner.svelte';
import type { SkillItem, SkillSectionId, VideoMontageSkillsPayload } from './types';

export interface SkillSectionMeta {
  id: SkillSectionId;
  label: string;
  shortLabel: string;
  defaultCategory: string;
}

export const SKILL_SECTIONS: readonly SkillSectionMeta[] = [
  { id: 'video_montage', label: 'Montage vidéo', shortLabel: 'Montage', defaultCategory: 'Montage' },
  { id: 'text_motion', label: 'Texte & Motion', shortLabel: 'Texte & Motion', defaultCategory: 'Typographie' },
  { id: 'audio', label: 'Audio & Voix', shortLabel: 'Audio & Voix', defaultCategory: 'Audio' },
  { id: 'visual_research', label: 'Recherche visuelle', shortLabel: 'Visuels', defaultCategory: 'Recherche média' },
  { id: 'workflow_delivery', label: 'Gouvernance & Livraison', shortLabel: 'Livraison', defaultCategory: 'Gouvernance & Qualité' },
] as const;

export interface SkillsSyncReport {
  outDir: string;
  dryRun: boolean;
  totalExported: number;
  routerCount: number;
  referenceFiles: number;
  written: number;
  unchanged: number;
  removedStale: number;
  skillDirs: string[];
}

class SkillsHubStore {
  sections = $state<Partial<Record<SkillSectionId, VideoMontageSkillsPayload>>>({});
  activeTab = $state<'global' | 'channel' | 'project' | 'cascade' | 'proposals'>('global');
  sectionFilter = $state<'all' | SkillSectionId>('all');
  searchQuery = $state('');
  selectedGlobalKey = $state<{ section: SkillSectionId; id: string } | null>(null);
  selectedNicheSkillId = $state<string | null>(null);
  selectedProjectSkillId = $state<string | null>(null);
  pendingEditSection = $state<SkillSectionId | null>(null);
  syncingStandard = $state(false);
  lastSyncReport = $state<SkillsSyncReport | null>(null);
  cascadeStepKey = $state<string>('');
  cascadeEffective = $state<EffectiveStepSkill | null>(null);
  cascadeLoading = $state(false);
  measuredMissionBytes = $state<number | null>(null);
  measuringMission = $state(false);
  loading = $state(false);
  initialized = $state(false);

  private loadedOnce = false;

  get totalGlobalCount(): number {
    let total = 0;
    for (const meta of SKILL_SECTIONS) {
      total += this.sections[meta.id]?.items.length ?? 0;
    }
    return total;
  }

  get allGlobalEntries(): Array<{ section: SkillSectionId; sectionLabel: string; item: SkillItem; softDeleted: boolean }> {
    const out: Array<{ section: SkillSectionId; sectionLabel: string; item: SkillItem; softDeleted: boolean }> = [];
    for (const meta of SKILL_SECTIONS) {
      const payload = this.sections[meta.id];
      if (!payload) continue;
      const deleted = new Set(payload.softDeletedIds ?? []);
      for (const item of payload.items) {
        out.push({ section: meta.id, sectionLabel: meta.shortLabel, item, softDeleted: deleted.has(item.id) });
      }
    }
    return out;
  }

  get selectedGlobalEntry(): { section: SkillSectionId; sectionLabel: string; item: SkillItem; softDeleted: boolean } | null {
    const key = this.selectedGlobalKey;
    if (!key) return null;
    const payload = this.sections[key.section];
    if (!payload) return null;
    const item = payload.items.find((s) => s.id === key.id);
    if (!item) return null;
    const meta = SKILL_SECTIONS.find((m) => m.id === key.section);
    return {
      section: key.section,
      sectionLabel: meta?.shortLabel ?? key.section,
      item,
      softDeleted: (payload.softDeletedIds ?? []).includes(item.id),
    };
  }

  async loadAllGlobalSections(force = false): Promise<void> {
    if (this.loadedOnce && !force) return;
    this.loading = true;
    try {
      const results = await Promise.all(
        SKILL_SECTIONS.map((meta) =>
          bridge
            .call<VideoMontageSkillsPayload>('studio.skills.list', { section: meta.id })
            .then((payload) => ({ id: meta.id, payload }))
            .catch(() => null),
        ),
      );
      const next: Partial<Record<SkillSectionId, VideoMontageSkillsPayload>> = { ...this.sections };
      for (const entry of results) {
        if (entry) {
          next[entry.id] = entry.payload;
        }
      }
      this.sections = next;
      this.loadedOnce = true;
      if (!this.selectedGlobalKey) {
        const first = this.allGlobalEntries[0];
        if (first) {
          this.selectedGlobalKey = { section: first.section, id: first.item.id };
        }
      }
    } finally {
      this.initialized = true;
      this.loading = false;
    }
  }

  private syncStudioCache(section: SkillSectionId, payload: VideoMontageSkillsPayload): void {
    if (section === 'video_montage') {
      if (studio.data) {
        studio.data.videoMontageSkills = payload;
      }
      studio.skillSections = { ...studio.skillSections, [section]: payload };
    } else {
      studio.skillSections = { ...studio.skillSections, [section]: payload };
    }
  }

  async reloadSection(section: SkillSectionId): Promise<void> {
    try {
      const payload = await bridge.call<VideoMontageSkillsPayload>('studio.skills.list', { section });
      this.sections = { ...this.sections, [section]: payload };
      this.syncStudioCache(section, payload);
    } catch (error) {
      app.notify('error', `Impossible de recharger la section ${section} : ${String(error)}`);
    }
  }

  openCreateModal(section: SkillSectionId): void {
    const meta = SKILL_SECTIONS.find((m) => m.id === section);
    this.pendingEditSection = section;
    const compatSection =
      section === 'video_montage' || section === 'text_motion' || section === 'audio' ? section : undefined;
    studio.skillEditModal = {
      mode: 'create',
      item: {
        name_fr: '',
        category_fr: meta?.defaultCategory ?? 'Montage',
        summary_fr: '',
        intent_fr: '',
        use_when_fr: '',
        not_when_fr: '',
        entry_command: '',
        prompt_template_fr: '',
        markdown_guide: '',
      },
      section: compatSection,
    };
  }

  openEditModal(section: SkillSectionId, item: SkillItem): void {
    this.pendingEditSection = section;
    const compatSection =
      section === 'video_montage' || section === 'text_motion' || section === 'audio' ? section : undefined;
    studio.skillEditModal = {
      mode: 'edit',
      item: { ...item },
      section: compatSection,
    };
  }

  async saveModalSkill(
    item: Partial<SkillItem>,
    isEdit: boolean,
    fallbackSection: SkillSectionId,
  ): Promise<void> {
    const targetSection = this.pendingEditSection ?? fallbackSection;
    const payload: Record<string, unknown> = {
      section: targetSection,
      name_fr: item.name_fr ?? '',
      category_fr: item.category_fr ?? '',
      summary_fr: item.summary_fr ?? '',
      intent_fr: item.intent_fr ?? '',
      use_when_fr: item.use_when_fr ?? '',
      not_when_fr: item.not_when_fr ?? '',
      entry_command: item.entry_command ?? '',
      prompt_template_fr: item.prompt_template_fr ?? '',
      markdown_guide: item.markdown_guide ?? '',
    };
    try {
      const rpc = isEdit ? 'studio.skills.update' : 'studio.skills.create';
      if (isEdit && item.id) {
        payload.id = item.id;
      }
      const result = await bridge.call<VideoMontageSkillsPayload>(rpc, payload);
      this.sections = { ...this.sections, [targetSection]: result };
      this.syncStudioCache(targetSection, result);
      this.pendingEditSection = null;
      studio.skillEditModal = null;
      await this.reloadSection(targetSection);
      app.notify('success', isEdit ? 'Skill mis à jour.' : 'Nouveau skill créé.');
    } catch (error) {
      app.notify('error', `Échec de l’enregistrement du skill : ${String(error)}`);
    }
  }

  async softDelete(section: SkillSectionId, id: string, deleted: boolean): Promise<void> {
    try {
      const result = await bridge.call<VideoMontageSkillsPayload>('studio.skills.soft_delete', {
        section,
        id,
        deleted,
      });
      this.sections = { ...this.sections, [section]: result };
      this.syncStudioCache(section, result);
      app.notify('info', deleted ? 'Skill masqué dans la corbeille.' : 'Skill restauré.');
    } catch (error) {
      app.notify('error', `Action impossible : ${String(error)}`);
    }
  }

  async restoreAll(section: SkillSectionId): Promise<void> {
    try {
      const result = await bridge.call<VideoMontageSkillsPayload>('studio.skills.restore_all', { section });
      this.sections = { ...this.sections, [section]: result };
      this.syncStudioCache(section, result);
      app.notify('success', 'Corbeille restaurée.');
    } catch (error) {
      app.notify('error', `Restauration impossible : ${String(error)}`);
    }
  }

  async hardDelete(section: SkillSectionId, id: string): Promise<void> {
    try {
      const result = await bridge.call<VideoMontageSkillsPayload>('studio.skills.hard_delete', {
        section,
        id,
      });
      this.sections = { ...this.sections, [section]: result };
      this.syncStudioCache(section, result);
      if (this.selectedGlobalKey?.section === section && this.selectedGlobalKey.id === id) {
        this.selectedGlobalKey = null;
      }
      app.notify('success', 'Skill supprimé définitivement.');
    } catch (error) {
      app.notify('error', `Suppression définitive impossible : ${String(error)}`);
    }
  }

  async syncAgentStandard(dryRun = false): Promise<void> {
    this.syncingStandard = true;
    try {
      const report = await bridge.call<SkillsSyncReport>('studio.skills.sync_agent_standard', { dryRun });
      this.lastSyncReport = report;
      const prefix = dryRun ? 'Vérification SKILL.md' : 'Synchronisation .agents/skills/';
      app.notify(
        'success',
        `${prefix} : ${report.totalExported} skills dans ${report.routerCount} domaines (${report.written} écrits, ${report.unchanged} inchangés, ${report.removedStale} nettoyés).`,
      );
    } catch (error) {
      app.notify('error', `Erreur sync agentskills.io : ${String(error)}`);
    } finally {
      this.syncingStandard = false;
    }
  }

  async openGlobalSkill(skillId: string): Promise<void> {
    await this.loadAllGlobalSections();
    const needle = skillId.trim().toLowerCase();
    const found = this.allGlobalEntries.find((entry) => entry.item.id.toLowerCase() === needle);
    this.activeTab = 'global';
    this.sectionFilter = 'all';
    if (found) {
      this.selectedGlobalKey = { section: found.section, id: found.item.id };
    } else {
      this.searchQuery = skillId;
    }
    app.openScreen('skills_hub');
  }

  async loadCascadeForStep(stepKey: string): Promise<void> {
    const projectId = app.activeProject?.projectId;
    if (!projectId || !stepKey) {
      this.cascadeEffective = null;
      return;
    }
    this.cascadeStepKey = stepKey;
    this.cascadeLoading = true;
    this.measuredMissionBytes = null;
    try {
      const effective = await bridge.call<EffectiveStepSkill>('active_planner.effective_skill', {
        projectId,
        stepKey,
      });
      this.cascadeEffective = effective;
    } catch (error) {
      this.cascadeEffective = null;
      app.notify('error', `Impossible de charger la cascade : ${String(error)}`);
    } finally {
      this.cascadeLoading = false;
    }
  }

  async measureRealMissionBudget(): Promise<void> {
    const projectId = app.activeProject?.projectId;
    if (!projectId) return;
    this.measuringMission = true;
    try {
      const res = await bridge.call<{ budgetBytes?: number }>('active_planner.next', { projectId });
      this.measuredMissionBytes = typeof res?.budgetBytes === 'number' ? res.budgetBytes : null;
    } catch (error) {
      app.notify('error', `Mesure budget mission impossible : ${String(error)}`);
    } finally {
      this.measuringMission = false;
    }
  }
}

export const skillsHub = new SkillsHubStore();
