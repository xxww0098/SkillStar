import { Text, View, batch, mount, signal, type JSX } from "nsh";
import { Button } from "nsh/base";
import {
  AccountsProviderMenu,
  railAgents,
  railCounts,
  railSelected,
} from "./rail";
import type { AgentRow } from "./types";

const SEED_AGENTS: AgentRow[] = [
  { id: "codex", displayName: "Codex", supportsOauth: true, localSource: "~/.codex/auth.json" },
  {
    id: "claude-code",
    displayName: "Claude Code",
    supportsOauth: true,
    localSource: "~/.claude/.credentials.json",
  },
  { id: "cursor", displayName: "Cursor", supportsOauth: true, localSource: "Cursor" },
  { id: "kiro", displayName: "Kiro", supportsOauth: true, localSource: "Kiro" },
];

const menuCollapsed = signal(false);

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 8, padding: 12, width: 260 }}>
      <View style={{ display: "flex", flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
        <Button
          testID="rail-host-seed"
          onPress={() =>
            batch(() => {
              railAgents.set(SEED_AGENTS);
              railCounts.set({ codex: 2, "claude-code": 0, cursor: 1, kiro: 3 });
              railSelected.set("cursor");
            })
          }
        >
          <Text>seed-cursor</Text>
        </Button>
        <Button testID="rail-host-clear" onPress={() => railSelected.set(null)}>
          <Text>clear</Text>
        </Button>
        <Button testID="rail-host-select-claude" onPress={() => railSelected.set("claude-code")}>
          <Text>select-claude</Text>
        </Button>
        <Button
          testID="rail-host-toggle-collapse"
          onPress={() => menuCollapsed.update((prev) => !prev)}
        >
          <Text>collapse</Text>
        </Button>
      </View>
      <Text testID="rail-order" style={{ fontSize: 10 }}>
        {railAgents()
          .map((agent) => agent.id)
          .join(",")}
      </Text>
      <View style={{ width: menuCollapsed() ? 44 : 200 }}>
        <AccountsProviderMenu collapsed={menuCollapsed()} />
      </View>
    </View>
  );
}

mount(App);
