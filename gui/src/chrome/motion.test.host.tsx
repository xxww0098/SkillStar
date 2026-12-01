import {
  Text,
  View,
  cleanup,
  effect,
  mount,
  signal,
  untracked,
  type JSX,
  type LayoutAnimationAnimation,
  type ViewRef,
} from "nsh";
import { Button } from "nsh/base";
import { RotatingChevron } from "./feedback";
import {
  createFloatMotion,
  createModalMotion,
  createPopoverMotion,
  createSheetMotion,
  createVeilMotion,
  glideLayout,
} from "./motion";
import { BackToTopButton } from "./scrollTop";
import { SliderSegmented } from "./segmented";
import { BarViewToggle } from "./toolbar";

const showModal = signal(false);
const showPopover = signal(false);
const showSheet = signal(false);
const showFloat = signal(false);
const listMode = signal(false);
const chevronOpen = signal(false);
const backClicks = signal(0);
const lastHasTransform = signal("none");
const segIndex = signal(0);
const glideNarrow = signal(false);
const glideCalls = signal(0);
const lastGlideSummary = signal("none");

function ModalProbe(): JSX.Element {
  const veil = createVeilMotion();
  const card = createModalMotion();
  lastHasTransform.set(Array.isArray(card.style.transform) ? `transform:${card.style.transform.length}` : "opacity-only");
  cleanup(() => {
    veil.stop();
    card.stop();
  });
  return (
    <View testID="probe-modal-root" style={{ position: "relative" }}>
      <View testID="probe-veil" style={{ opacity: veil.opacity }} />
      <View testID="probe-modal-card" style={{ ...card.style }}>
        <Text>modal-open</Text>
      </View>
    </View>
  );
}

function PopoverProbe(): JSX.Element {
  const pop = createPopoverMotion("down");
  lastHasTransform.set(Array.isArray(pop.style.transform) ? `transform:${pop.style.transform.length}` : "opacity-only");
  cleanup(() => pop.stop());
  return (
    <View testID="probe-popover" style={{ ...pop.style }}>
      <Text>popover-open</Text>
    </View>
  );
}

function SheetProbe(): JSX.Element {
  const sheet = createSheetMotion();
  lastHasTransform.set(Array.isArray(sheet.style.transform) ? `transform:${sheet.style.transform.length}` : "opacity-only");
  cleanup(() => sheet.stop());
  return (
    <View testID="probe-sheet" style={{ ...sheet.style }}>
      <Text>sheet-open</Text>
    </View>
  );
}

function FloatProbe(): JSX.Element {
  const fl = createFloatMotion("right");
  lastHasTransform.set(Array.isArray(fl.style.transform) ? `transform:${fl.style.transform.length}` : "opacity-only");
  cleanup(() => fl.stop());
  return (
    <View testID="probe-float" style={{ ...fl.style }}>
      <Text>float-open</Text>
    </View>
  );
}

function App(): JSX.Element {
  let glideLaneRef: ViewRef | null = null;
  let prevNarrow = untracked(glideNarrow);
  effect(() => {
    const next = glideNarrow();
    if (next === prevNarrow) return;
    prevNarrow = next;
    const target = glideLaneRef;
    if (!target) return;
    const spy: Pick<ViewRef, "animateLayout"> = {
      animateLayout(cfg?: LayoutAnimationAnimation) {
        glideCalls.update((n) => n + 1);
        lastGlideSummary.set(cfg ? `${cfg.type}:${cfg.duration ?? 0}` : "default");
        target.animateLayout(cfg);
      },
    };
    glideLayout([spy]);
  });
  return (
    <View style={{ position: "relative", width: "100%", height: "100%", padding: 12, gap: 8 }}>
      <View style={{ display: "flex", flexDirection: "row", gap: 6 }}>
        <Button testID="toggle-modal" onPress={() => showModal.set(!showModal())}>
          <Text>modal</Text>
        </Button>
        <Button testID="toggle-popover" onPress={() => showPopover.set(!showPopover())}>
          <Text>popover</Text>
        </Button>
        <Button testID="toggle-sheet" onPress={() => showSheet.set(!showSheet())}>
          <Text>sheet</Text>
        </Button>
        <Button testID="toggle-float" onPress={() => showFloat.set(!showFloat())}>
          <Text>float</Text>
        </Button>
        <Button testID="toggle-chevron" onPress={() => chevronOpen.set(!chevronOpen())}>
          <RotatingChevron open={chevronOpen()} base="right" size={14} />
        </Button>
        <Button testID="toggle-glide" onPress={() => glideNarrow.set(!glideNarrow())}>
          <Text>glide</Text>
        </Button>
      </View>
      <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10 }}>
        <BarViewToggle
          testID="probe-view-toggle"
          gridTestID="probe-view-grid"
          listTestID="probe-view-list"
          listMode={listMode()}
          onSelect={(next) => listMode.set(next)}
        />
        <SliderSegmented
          motionId="probe-seg"
          geo={{ slotW: 64, slotH: 28, pad: 2, iconSize: 14 }}
          options={[
            { id: "probe-seg-a", label: "Alpha" },
            { id: "probe-seg-b", label: "Beta" },
          ]}
          selected={() => segIndex()}
          onClick={(idx) => segIndex.set(idx)}
        />
      </View>
      <View
        testID="probe-glide-lane"
        ref={(node) => {
          glideLaneRef = node;
        }}
        style={{ width: glideNarrow() ? 56 : 220, height: 24 }}
      />
      <Text testID="probe-motion-shape">{lastHasTransform()}</Text>
      <Text testID="probe-back-clicks">{`clicks:${backClicks()}`}</Text>
      <Text testID="probe-mode-state">{`list:${listMode()}`}</Text>
      <Text testID="probe-glide-state">{`glide:${glideCalls()}:${lastGlideSummary()}`}</Text>
      <If when={showModal()}>{() => <ModalProbe />}</If>
      <If when={showPopover()}>{() => <PopoverProbe />}</If>
      <If when={showSheet()}>{() => <SheetProbe />}</If>
      <If when={showFloat()}>
        {() => (
          <>
            <FloatProbe />
            <BackToTopButton
              label="Top"
              onClick={() => backClicks.update((n) => n + 1)}
            />
          </>
        )}
      </If>
    </View>
  );
}

mount(App);
