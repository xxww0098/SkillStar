import { Image, Scroll, Text, View } from "nsh";
import { BrandAssets } from "skillstar-native";
import { EmptyState } from "../../chrome/Controls";
import { t } from "../../services/i18n";
import { tokenColor } from "../../services/theme";
import type { ProjectsStore } from "./state";

/** Left project registry rail (288pt wide, searchable, single-line rows). */
export function ProjectsRail(props: { store: ProjectsStore }) {
  const { store } = props;
  const rows = () => store.filteredProjects();

  return (
    <View
      testID="projects-rail"
      style={{
        width: 288,
        flexShrink: 0,
        display: "flex",
        flexDirection: "column",
        borderRightWidth: 1,
        borderRightColor: tokenColor("borderSoft"),
        minHeight: 0,
      }}
    >
      {store.loading() && store.projects().length === 0 ? (
        <View style={{ padding: 12, gap: 6 }}>
          {[0, 1, 2, 3, 4, 5].map(() => (
            <View
              style={{
                height: 38,
                borderRadius: 10,
                backgroundColor: tokenColor("well"),
              }}
            />
          ))}
        </View>
      ) : rows().length === 0 ? (
        <EmptyState testID="projects-no-match" icon="search" title={t("projects.noMatch")} />
      ) : (
        <Scroll style={{ flex: 1, minHeight: 0, padding: 8 }}>
          <View style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            {rows().map((entry) => {
              const selected = () => store.selectedName() === entry.name;
              return (
                <View
                  testID={`project-row-${entry.name}`}
                  role="button"
                  accessibilityLabel={entry.name}
                  accessibilityState={{ selected: selected() }}
                  onPress={() => {
                    void store.selectProject(entry.name);
                  }}
                  style={{
                    height: 38,
                    paddingLeft: 10,
                    paddingRight: 10,
                    borderRadius: 10,
                    borderWidth: 1,
                    borderColor: selected() ? tokenColor("accentSoftEdge") : "transparent",
                    backgroundColor: selected() ? tokenColor("accentSoft") : "transparent",
                    display: "flex",
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 8,
                    cursor: "pointer",
                  }}
                >
                  <Image
                    src={BrandAssets.uiIconUri(
                      selected() ? "folderOpen" : "folder",
                      selected() ? tokenColor("accentFg") : tokenColor("fgMuted"),
                    )}
                    style={{ width: 15, height: 15, flexShrink: 0 }}
                  />
                  <View
                    style={{
                      flex: 1,
                      minWidth: 0,
                      display: "flex",
                      flexDirection: "row",
                      alignItems: "center",
                      gap: 6,
                    }}
                  >
                    <Text
                      style={{
                        fontSize: 12,
                        fontWeight: selected() ? "600" : "500",
                        color: tokenColor("fg"),
                        numberOfLines: 1,
                        flexShrink: 0,
                      }}
                    >
                      {entry.name}
                    </Text>
                    <Text
                      style={{
                        fontSize: 11,
                        color: tokenColor("fgFaint"),
                        numberOfLines: 1,
                        flex: 1,
                        minWidth: 0,
                      }}
                    >
                      {entry.path}
                    </Text>
                  </View>
                </View>
              );
            })}
          </View>
        </Scroll>
      )}
    </View>
  );
}
