import { Text, View, batch, mount, signal, type JSX } from "nsh";
import { Button } from "nsh/base";
import { bindSlow } from "./delayedFlag";
import { IconPulse, IconSpin, IconSweep } from "./feedback";

// chrome/feedback 的无头装置：三枚字形各由一个开关驱动，断言「props 之后
// 变，组件跟着换形」（nsh 组件体只执行一次，换形必须落在 JSX 的 <If> 里；
// 帧动画的走向由真实宿主截图核对，这里只锁结构面的开关语义）。
// 另附回收卡槽装置（entityKey + recycledSpin + bindSlow）锁死换卡立即清惯性。

const sweeping = signal(false);
const spinning = signal(false);
const pulsing = signal(false);
const entityKey = signal("alpha");
const recycledSpin = signal(false);

function RecycledSlotProbe(): JSX.Element {
  const slow = bindSlow(() => recycledSpin(), 120, () => entityKey());
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 6 }}>
      <View style={{ display: "flex", flexDirection: "row", gap: 6 }}>
        <Button testID="host-recycled-spin-on" onPress={() => recycledSpin.set(true)}>
          <Text>recycled-on</Text>
        </Button>
        <Button testID="host-recycled-spin-off" onPress={() => recycledSpin.set(false)}>
          <Text>recycled-off</Text>
        </Button>
        <Button
          testID="host-recycled-switch-only"
          onPress={() => entityKey.set(entityKey() === "alpha" ? "beta" : "alpha")}
        >
          <Text>switch-key</Text>
        </Button>
        <Button
          testID="host-recycled-switch-idle"
          onPress={() =>
            batch(() => {
              entityKey.set(entityKey() === "alpha" ? "beta" : "alpha");
              recycledSpin.set(false);
            })
          }
        >
          <Text>switch-idle</Text>
        </Button>
      </View>
      <Text testID="recycled-slow-state">{`slow:${slow()}|key:${entityKey()}`}</Text>
      <View testID="host-recycled-spin" style={{ display: "flex" }}>
        <IconSpin
          name="refresh"
          size={14}
          color="#57534e"
          spin={recycledSpin()}
          resetKey={entityKey()}
          testID="recycled-spin-frame"
        />
      </View>
    </View>
  );
}

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 8, padding: 12 }}>
      <View style={{ display: "flex", flexDirection: "row", gap: 8 }}>
        <Button testID="host-toggle-sweep" onPress={() => sweeping.set(!sweeping())}>
          <Text>sweep:{sweeping() ? "on" : "off"}</Text>
        </Button>
        <Button testID="host-toggle-spin" onPress={() => spinning.set(!spinning())}>
          <Text>spin:{spinning() ? "on" : "off"}</Text>
        </Button>
        <Button testID="host-toggle-pulse" onPress={() => pulsing.set(!pulsing())}>
          <Text>pulse:{pulsing() ? "on" : "off"}</Text>
        </Button>
      </View>
      <View testID="host-sweep" style={{ display: "flex" }}>
        <IconSweep name="languages" size={14} color="#57534e" sweep={sweeping()} testID="sweep-beam" />
      </View>
      <View testID="host-spin" style={{ display: "flex" }}>
        <IconSpin name="languages" size={14} color="#57534e" spin={spinning()} testID="spin-frame" />
      </View>
      {/* 横向收紧到字形那格：外框的尺寸就是字形的尺寸，呼吸前后可比。 */}
      <View testID="host-pulse" style={{ display: "flex", alignSelf: "flex-start" }}>
        <IconPulse name="share" size={14} color="#57534e" pulse={pulsing()} testID="pulse-frame" />
      </View>
      <RecycledSlotProbe />
    </View>
  );
}

mount(App);
