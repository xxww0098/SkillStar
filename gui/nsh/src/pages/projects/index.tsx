import { View, effect, type InputRef } from "nsh";
import { CountPill, EmptyState, PrimaryButton } from "../../chrome/Controls";
import { PageBar } from "../../chrome/PageBar";
import { WorkspacePane } from "../../chrome/WorkspacePane";
import {
  agentsVersion,
  barHeight,
  skillsVersion,
  tsxPageFocusSearch,
  tsxPageKeyHandler,
  tsxPageModalOpen,
} from "../../services/events";
import { t } from "../../services/i18n";
import { ProjectsDetail } from "./Detail";
import { ProjectsDialogs } from "./Dialogs";
import { ProjectsRail } from "./Rail";
import { createProjectsStore, realProjectsBridge } from "./state";
import type { ProjectsBridgeApi } from "./types";

/**
 * Pure TSX Projects page backed by the async `ProjectsDomain` Rust `nshm` module.
 * Coordinates modals and Escape handling with the Shell via shared event signals
 * (zero imports from any sibling page).
 */
export function ProjectsPage(props: { bridge?: ProjectsBridgeApi } = {}) {
  const store = createProjectsStore(props.bridge ?? realProjectsBridge);
  const hasProjects = () => store.projects().length > 0;
  let searchInput: InputRef | null = null;
  tsxPageFocusSearch.set((page) => {
    if (page === "projects") {
      searchInput?.focus();
    }
  });
  void store.loadAll();

  // Refresh candidates when other pages modify skills or agent settings.
  let seenSkills = skillsVersion();
  let seenAgents = agentsVersion();
  effect(() => {
    const s = skillsVersion();
    const a = agentsVersion();
    if (s !== seenSkills || a !== seenAgents) {
      seenSkills = s;
      seenAgents = a;
      void store.loadAll();
    }
  });

  // Expose modal open flag and Escape dismissal to the TSX Shell.
  effect(() => {
    const isOpen = store.dialog() !== null;
    queueMicrotask(() => {
      tsxPageModalOpen.set(isOpen);
      tsxPageKeyHandler.set(
        isOpen
          ? (key: string) => {
              if (key === "escape") {
                store.closeDialog();
                return true;
              }
              return false;
            }
          : null,
      );
    });
  });

  return (
    <View
      testID="projects-page"
      style={{
        flex: 1,
        minHeight: 0,
        minWidth: 0,
        display: "flex",
        flexDirection: "column",
        position: "relative",
      }}
    >
      <PageBar
        testID="projects-page-bar"
        searchTestID="projects-search"
        searchRef={(el) => {
          searchInput = el;
        }}
        searchValue={store.searchQuery()}
        searchPlaceholder={t("projects.searchPlaceholder")}
        onSearchChange={hasProjects() ? (next) => store.searchQuery.set(next) : undefined}
        onMeasureHeight={(h) => barHeight.set(h)}
        right={hasProjects() ? (
          <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
            <CountPill
              testID="projects-count"
              icon="layers"
              count={store.filteredProjects().length}
            />
            <PrimaryButton
              testID="projects-register"
              label={t("projects.register")}
              disabled={store.dirty() || store.saving()}
              onPress={() => store.openRegisterDialog()}
            />
          </View>
        ) : null}
      />

      <WorkspacePane testID="projects-workspace">
        {hasProjects() || store.loading() ? (
          <View style={{ flex: 1, width: "100%", minHeight: 0, display: "flex", flexDirection: "row" }}>
            <ProjectsRail store={store} />
            {hasProjects() ? <ProjectsDetail store={store} /> : null}
          </View>
        ) : store.error() ? (
          <EmptyState
            testID="projects-load-error"
            title={t("projects.loadFailed")}
            description={store.error() ?? ""}
            action={
              <PrimaryButton
                testID="projects-retry"
                label={t("common.retry")}
                onPress={() => void store.loadAll()}
              />
            }
          />
        ) : (
          <EmptyState
            testID="projects-empty"
            icon="briefcase"
            title={t("projects.emptyTitle")}
            description={t("projects.emptyHint")}
            action={
              <PrimaryButton
                testID="projects-empty-register"
                label={t("projects.register")}
                onPress={() => store.openRegisterDialog()}
              />
            }
          />
        )}
      </WorkspacePane>

      <ProjectsDialogs store={store} />
    </View>
  );
}
