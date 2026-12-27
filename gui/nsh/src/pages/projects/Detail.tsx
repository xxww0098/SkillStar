import { Image, Scroll, Text, View } from "nsh";
import { BrandAssets } from "skillstar-native";
import {
  Badge,
  EmptyState,
  PrimaryButton,
  SecondaryButton,
  SectionCard,
} from "../../chrome/Controls";
import { t } from "../../services/i18n";
import { isLightMode, tokenColor } from "../../services/theme";
import type { ProjectsStore } from "./state";

/** Right detail column: fixed header + scrollable cards + fixed save footer. */
export function ProjectsDetail(props: { store: ProjectsStore }) {
  const { store } = props;
  const project = () => store.selectedProject();

  return (
    <View
      testID="projects-detail"
      style={{
        flex: 1,
        minWidth: 0,
        minHeight: 0,
        display: "flex",
        flexDirection: "column",
      }}
    >
      {!project() ? (
        <EmptyState
          testID="projects-select-hint"
          icon="briefcase"
          title={t("projects.selectHint")}
        />
      ) : (
        <View style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
          {/* Fixed header */}
          <View
            style={{
              flexShrink: 0,
              padding: 16,
              borderBottomWidth: 1,
              borderBottomColor: tokenColor("borderSoft"),
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 12,
            }}
          >
            <View style={{ flex: 1, minWidth: 0, gap: 2 }}>
              <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
                <Text style={{ fontSize: 15, fontWeight: "600", color: tokenColor("fg") }}>
                  {project()?.name ?? ""}
                </Text>
                {store.dirty() ? (
                  <Badge label={t("projects.dirtyBadge")} tone="warn" />
                ) : null}
              </View>
              <Text style={{ fontSize: 11, color: tokenColor("fgMuted"), numberOfLines: 1 }}>
                {project()?.path ?? ""}
              </Text>
            </View>
            <View style={{ display: "flex", flexDirection: "row", gap: 8, flexShrink: 0 }}>
              <SecondaryButton
                testID="project-change-path"
                label={t("projects.changePath")}
                disabled={store.dirty() || store.saving()}
                onPress={() => store.openChangePathDialog()}
              />
              <SecondaryButton
                testID="project-remove"
                label={t("projects.removeProject")}
                disabled={store.dirty() || store.saving()}
                onPress={() => store.openRemoveDialog()}
              />
            </View>
          </View>

          {/* Scrollable middle section */}
          <Scroll style={{ flex: 1, minHeight: 0, width: "100%", padding: 16 }}>
            <View style={{ width: "100%", display: "flex", flexDirection: "column", gap: 12 }}>
              {store.error() ? (
                <View
                  style={{
                    padding: 10,
                    borderRadius: 10,
                    borderWidth: 1,
                    borderColor: tokenColor("dangerBorder"),
                    backgroundColor: tokenColor("dangerBg"),
                  }}
                >
                  <Text style={{ fontSize: 12, color: tokenColor("dangerFg") }}>
                    {store.error() ?? ""}
                  </Text>
                </View>
              ) : null}

              {store.statusMessage() ? (
                <View
                  style={{
                    padding: 10,
                    borderRadius: 10,
                    borderWidth: 1,
                    borderColor: tokenColor("okBorder"),
                    backgroundColor: tokenColor("okBg"),
                  }}
                >
                  <Text style={{ fontSize: 12, color: tokenColor("ok") }}>
                    {store.statusMessage() ?? ""}
                  </Text>
                </View>
              ) : null}

              {/* Pending MCP plan card */}
              {store.pendingPlan() ? (
                <SectionCard
                  testID="project-pending-plan"
                  title={t("projects.pendingPlan")}
                  right={
                    store.pendingPlan()?.approved ? (
                      <Badge label={t("projects.approvedBadge")} tone="ok" />
                    ) : (
                      <PrimaryButton
                        testID="project-approve-plan"
                        label={t("projects.approvePlan")}
                        height={26}
                        onPress={() => {
                          void store.approvePendingPlan();
                        }}
                      />
                    )
                  }
                >
                  <View style={{ gap: 6 }}>
                    {(store.pendingPlan()?.operations ?? []).map((op) => (
                      <View style={{ gap: 1 }}>
                        <Text style={{ fontSize: 12, fontWeight: "500", color: tokenColor("fg") }}>
                          {op.name} ({op.action})
                        </Text>
                        <Text style={{ fontSize: 11, color: tokenColor("fgFaint") }}>
                          {op.skillPath}
                        </Text>
                      </View>
                    ))}
                  </View>
                </SectionCard>
              ) : null}

              {/* Copy status card */}
              {store.copies().length > 0 ? (
                <SectionCard
                  testID="project-copies-card"
                  title={t("projects.copiesTitle")}
                  right={
                    <SecondaryButton
                      testID="project-retry-copies"
                      label={t("projects.retryCopies")}
                      height={26}
                      disabled={store.dirty() || store.saving()}
                      onPress={() => {
                        void store.retryCopies();
                      }}
                    />
                  }
                >
                  <View style={{ gap: 6 }}>
                    {store.copies().map((copy) => (
                      <View
                        style={{
                          display: "flex",
                          flexDirection: "row",
                          alignItems: "center",
                          justifyContent: "space-between",
                          gap: 8,
                        }}
                      >
                        <View style={{ flex: 1, minWidth: 0 }}>
                          <Text style={{ fontSize: 12, color: tokenColor("fg") }}>
                            {copy.skillName}
                          </Text>
                          <Text style={{ fontSize: 11, color: tokenColor("fgFaint") }}>
                            {copy.relativePath}
                          </Text>
                        </View>
                        <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
                          <Badge
                            label={copy.state}
                            tone={copy.state === "current" ? "ok" : "warn"}
                          />
                          {copy.state !== "current" ? (
                            <SecondaryButton
                              label={t("projects.forgetCopy")}
                              height={24}
                              disabled={store.dirty() || store.saving()}
                              onPress={() =>
                                store.openForgetCopyDialog(copy.relativePath, copy.skillName)
                              }
                            />
                          ) : null}
                        </View>
                      </View>
                    ))}
                  </View>
                </SectionCard>
              ) : null}

              {/* Agents & skills assignment card */}
              <SectionCard testID="project-agents-card" title={t("projects.agentsTitle")}>
                <View style={{ gap: 8 }}>
                  {store
                    .profiles()
                    .filter((p) => p.hasProjectSkills)
                    .map((profile) => {
                      const assigned = () => store.draftAgents()[profile.id] ?? [];
                      const isExpanded = () => store.expandedAgent() === profile.id;
                      const isEnabled = () =>
                        profile.id in store.draftAgents() || assigned().length > 0;
                      const rel = profile.projectSkillsRel ?? "";
                      const mode = () => store.draftDeployModes()[rel] ?? "symlink";

                      return (
                        <View
                          testID={`project-agent-${profile.id}`}
                          style={{
                            width: "100%",
                            display: "flex",
                            flexDirection: "column",
                            borderRadius: 10,
                            borderWidth: 1,
                            borderColor: tokenColor("borderSoft"),
                            padding: 10,
                            gap: 8,
                          }}
                        >
                          <View
                            style={{
                              width: "100%",
                              display: "flex",
                              flexDirection: "row",
                              alignItems: "center",
                              justifyContent: "space-between",
                              gap: 8,
                            }}
                          >
                            <View
                              testID={`project-agent-expand-${profile.id}`}
                              role="button"
                              accessibilityLabel={profile.displayName}
                              onPress={() =>
                                store.expandedAgent.set(isExpanded() ? null : profile.id)
                              }
                              style={{
                                flex: 1,
                                minWidth: 0,
                                overflow: "hidden",
                                display: "flex",
                                flexDirection: "row",
                                alignItems: "center",
                                gap: 8,
                                cursor: "pointer",
                              }}
                            >
                              <Image
                                src={BrandAssets.agentIconUri(profile.id, isLightMode())}
                                style={{
                                  width: 16,
                                  height: 16,
                                  opacity: profile.enabled ? 1 : 0.45,
                                  flexShrink: 0,
                                }}
                              />
                              <Text style={{ fontSize: 12, fontWeight: "600", color: tokenColor("fg"), numberOfLines: 1, flexShrink: 1 }}>
                                {profile.displayName}
                              </Text>
                              <Badge label={String(assigned().length)} />
                            </View>
                            <View style={{ display: "flex", flexDirection: "row", gap: 6, flexShrink: 0 }}>
                              {rel ? (
                                <SecondaryButton
                                  label={
                                    mode() === "copy"
                                      ? t("projects.deployCopy")
                                      : t("projects.deploySymlink")
                                  }
                                  height={24}
                                  onPress={() =>
                                    store.setDeployMode(
                                      rel,
                                      mode() === "copy" ? "symlink" : "copy",
                                    )
                                  }
                                />
                              ) : null}
                              <SecondaryButton
                                testID={`project-agent-toggle-${profile.id}`}
                                label={isEnabled() ? "ON" : "OFF"}
                                height={24}
                                onPress={() => store.toggleAgent(profile.id)}
                              />
                            </View>
                          </View>

                          {isExpanded() ? (
                            <View style={{ display: "flex", flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
                              {store.hubSkills().map((skill) => {
                                const picked = () => assigned().includes(skill);
                                return (
                                  <View
                                    testID={`project-skill-${profile.id}-${skill}`}
                                    role="button"
                                    onPress={() => store.toggleSkill(profile.id, skill)}
                                    style={{
                                      paddingLeft: 9,
                                      paddingRight: 9,
                                      paddingTop: 4,
                                      paddingBottom: 4,
                                      borderRadius: 999,
                                      borderWidth: 1,
                                      borderColor: picked()
                                        ? tokenColor("accentSoftEdge")
                                        : tokenColor("border"),
                                      backgroundColor: picked()
                                        ? tokenColor("accentSoft")
                                        : tokenColor("well"),
                                      cursor: "pointer",
                                    }}
                                  >
                                    <Text
                                      style={{
                                        fontSize: 11,
                                        color: picked() ? tokenColor("accentFg") : tokenColor("fgMuted"),
                                      }}
                                    >
                                      {skill}
                                    </Text>
                                  </View>
                                );
                              })}
                            </View>
                          ) : null}
                        </View>
                      );
                    })}
                </View>
              </SectionCard>

              {/* Deployment rules card */}
              {store.rules().length > 0 ? (
                <SectionCard testID="project-rules-card" title={t("projects.rulesTitle")}>
                  <View style={{ display: "flex", flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
                    {store.rules().map((rule) => (
                      <Badge label={rule} />
                    ))}
                  </View>
                </SectionCard>
              ) : null}
            </View>
          </Scroll>

          {/* Fixed save footer */}
          <View
            style={{
              flexShrink: 0,
              padding: 12,
              borderTopWidth: 1,
              borderTopColor: tokenColor("borderSoft"),
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "flex-end",
              gap: 8,
            }}
          >
            <PrimaryButton
              testID="project-save-sync"
              label={t("projects.saveAndSync")}
              disabled={store.saving() || !store.dirty()}
              onPress={() => {
                void store.saveAndSync();
              }}
            />
          </View>
        </View>
      )}
    </View>
  );
}
