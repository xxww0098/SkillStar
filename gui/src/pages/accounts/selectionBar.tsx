// 批量选择操作条：全选 / 已选计数 / 批量刷新与删除。
// 从 toolbar.tsx 拆出以遵守单文件长度纪律；颜色全部采用 paletteToken()，不在组件体内预读 signal。

import { Text, View, computed, type JSX } from "nsh";
import { IconSpin } from "../../chrome/feedback";
import { Icon, type IconName } from "../../chrome/icons";
import { pressScaleStyle } from "../../chrome/motion";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import type { AccountsState } from "./state";

/** 第二层：全选 + 已选计数 + 右侧批量刷新/删除。 */
export function AccountSelectionBar(props: {
  state: AccountsState;
  visibleIds: string[];
}): JSX.Element {
  const state = props.state;
  const selectedSet = computed(() => new Set(state.selectedIds()));
  const selectedVisible = computed(() =>
    props.visibleIds.filter((id) => selectedSet().has(id)),
  );
  const allSelected = computed(
    () => props.visibleIds.length > 0 && selectedVisible().length === props.visibleIds.length,
  );
  const partial = computed(
    () => selectedVisible().length > 0 && !allSelected(),
  );
  const checkGlyph = (): IconName =>
    allSelected() ? "squareCheck" : partial() ? "squareMinus" : "square";
  const refreshHeld = (): boolean => state.batchRefreshing();
  const deleteHeld = (): boolean => state.batchBusy() !== null;
  const singleHeld = (): boolean => state.busyId() !== null;
  const refreshBlocked = (): boolean => refreshHeld() || deleteHeld() || singleHeld();

  return (
    <View
      testID="acct-selection-bar"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        minHeight: 40,
        paddingHorizontal: 14,
        paddingVertical: 6,
        borderRadius: 12,
        borderWidth: 1,
        ...glassSurface("toolbar"),
        gap: 12,
        width: "100%",
        flexShrink: 0,
      }}
    >
      <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10 }}>
        <View
          testID="acct-select-all"
          role="button"
          accessibilityLabel={t("accountsPage.selectAll")}
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
            paddingVertical: 3,
            paddingHorizontal: 4,
            borderRadius: 6,
            cursor: props.visibleIds.length === 0 ? "default" : "pointer",
            opacity: props.visibleIds.length === 0 ? 0.45 : 1,
          }}
          hoverStyle={
            props.visibleIds.length === 0
              ? undefined
              : glassHover("ghost")
          }
          activeStyle={
            props.visibleIds.length === 0
              ? undefined
              : { ...glassHover("ghost"), ...pressScaleStyle(0.97) }
          }
          focusVisibleStyle={{
            outlineWidth: 2,
            outlineColor: paletteToken("accent"),
            outlineOffset: 1,
          }}
          onPress={
            props.visibleIds.length === 0
              ? undefined
              : () => state.toggleSelectAll(props.visibleIds)
          }
        >
          <Icon
            name={checkGlyph()}
            size={15}
            color={
              allSelected() || partial() ? paletteToken("accent") : paletteToken("fg_muted")
            }
          />
          <Text style={{ fontSize: 11, fontWeight: "500", color: paletteToken("fg_muted") }}>
            {t("accountsPage.selectAll")}
          </Text>
        </View>
        <If when={selectedVisible().length > 0}>
          <Text
            testID="acct-selected-count"
            style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}
          >
            {tf("accountsPage.selectedCount", { count: selectedVisible().length })}
          </Text>
        </If>
      </View>

      <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
        <If when={selectedVisible().length > 0}>
          <>
            <View
              testID="acct-batch-refresh"
              role="button"
              accessibilityLabel={t("accountsPage.batchRefresh")}
              accessibilityState={{
                busy: refreshHeld(),
                disabled: refreshBlocked() && !refreshHeld(),
              }}
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 5,
                height: 28,
                paddingHorizontal: 10,
                borderRadius: 8,
                borderWidth: 1,
                ...glassSurface("well"),
                opacity: 1,
                cursor: refreshBlocked() ? "default" : "pointer",
              }}
              hoverStyle={
                refreshBlocked() ? undefined : glassHover("well")
              }
              activeStyle={
                refreshBlocked()
                  ? undefined
                  : { ...glassHover("well"), ...pressScaleStyle(0.97) }
              }
              focusVisibleStyle={{
                outlineWidth: 2,
                outlineColor: paletteToken("accent"),
                outlineOffset: 1,
              }}
              onPress={refreshBlocked() ? undefined : () => state.refreshAll(selectedVisible())}
            >
              <IconSpin
                name="refresh"
                size={12}
                color={paletteToken("fg_muted")}
                spin={refreshHeld()}
              />
              <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("fg") }}>
                {t("accountsPage.batchRefresh")}
              </Text>
            </View>
            <View
              testID="acct-batch-delete"
              role="button"
              accessibilityLabel={t("accountsPage.batchDelete")}
              accessibilityState={{
                busy: deleteHeld(),
                disabled: deleteHeld() || singleHeld(),
              }}
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 5,
                height: 28,
                paddingHorizontal: 10,
                borderRadius: 8,
                borderWidth: 1,
                borderColor: paletteToken("danger_border"),
                backgroundColor: paletteToken("danger_bg"),
                opacity: deleteHeld() ? 0.45 : 1,
                cursor: deleteHeld() || singleHeld() ? "default" : "pointer",
              }}
              hoverStyle={
                deleteHeld() || singleHeld()
                  ? undefined
                  : {
                      backgroundColor: paletteToken("danger_bg"),
                      borderColor: paletteToken("danger"),
                    }
              }
              activeStyle={
                deleteHeld() || singleHeld()
                  ? undefined
                  : {
                      backgroundColor: paletteToken("danger_bg"),
                      borderColor: paletteToken("danger"),
                      ...pressScaleStyle(0.97),
                    }
              }
              focusVisibleStyle={{
                outlineWidth: 2,
                outlineColor: paletteToken("accent"),
                outlineOffset: 1,
              }}
              onPress={
                deleteHeld() || singleHeld()
                  ? undefined
                  : () => state.requestBatchDelete(selectedVisible())
              }
            >
              <IconSpin
                name="trash"
                size={12}
                color={paletteToken("danger_fg")}
                spin={deleteHeld()}
              />
              <Text
                style={{
                  fontSize: 10,
                  fontWeight: "600",
                  color: paletteToken("danger_fg"),
                }}
              >
                {t("accountsPage.batchDelete")}
              </Text>
            </View>
          </>
        </If>
      </View>
    </View>
  );
}
