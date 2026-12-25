import { Text, View } from "nsh";
import { Input } from "nsh/base";
import { DangerButton, PrimaryButton, SecondaryButton } from "../../chrome/Controls";
import { Modal } from "../../chrome/Modal";
import { t } from "../../services/i18n";
import { tokenColor } from "../../services/theme";
import type { ProjectsStore } from "./state";

/** Register, Change Path, Remove Project, and Forget Copy dialogs. */
export function ProjectsDialogs(props: { store: ProjectsStore }) {
  const { store } = props;
  const dlg = () => store.dialog();
  const isPathDialog = () => dlg()?.kind === "register" || dlg()?.kind === "changePath";
  const title = () => {
    const kind = dlg()?.kind;
    if (kind === "register") return t("projects.registerTitle");
    if (kind === "changePath") return t("projects.changePathTitle");
    if (kind === "remove") return t("projects.removeConfirmTitle");
    if (kind === "forgetCopy") return t("projects.forgetConfirmTitle");
    return "";
  };

  return (
    <Modal
      open={dlg() !== null}
      onClose={() => store.closeDialog()}
      width={420}
      title={title()}
      testID="projects-dialog"
      footer={
        <View style={{ display: "flex", flexDirection: "row", gap: 8 }}>
          <SecondaryButton
            testID="projects-dialog-cancel"
            label={t("common.cancel")}
            minWidth={88}
            height={28}
            disabled={Boolean(dlg()?.busy)}
            onPress={() => store.closeDialog()}
          />
          {dlg()?.kind === "remove" || dlg()?.kind === "forgetCopy" ? (
            <DangerButton
              testID="projects-dialog-confirm"
              label={t("common.confirm")}
              minWidth={88}
              height={28}
              disabled={Boolean(dlg()?.busy)}
              onPress={() => {
                void store.submitDialog();
              }}
            />
          ) : (
            <PrimaryButton
              testID="projects-dialog-submit"
              label={t("common.save")}
              minWidth={88}
              height={28}
              disabled={Boolean(dlg()?.busy)}
              onPress={() => {
                void store.submitDialog();
              }}
            />
          )}
        </View>
      }
    >
      <View style={{ gap: 10 }}>
        {isPathDialog() ? (
          <View style={{ display: "flex", flexDirection: "row", gap: 8, alignItems: "center" }}>
            <View
              style={{
                flex: 1,
                minWidth: 0,
                height: 32,
                paddingLeft: 8,
                paddingRight: 8,
                borderRadius: 8,
                borderWidth: 1,
                borderColor: tokenColor("border"),
                backgroundColor: tokenColor("input"),
                justifyContent: "center",
              }}
            >
              <Input
                testID="projects-dialog-path-input"
                value={store.dialogPath()}
                placeholder={t("projects.pathPlaceholder")}
                autoCorrect={false}
                autoCapitalize="none"
                onChange={(e) => {
                  store.dialogPath.set(e.value);
                }}
                style={{ fontSize: 12, color: tokenColor("fg"), height: 28 }}
              />
            </View>
            <SecondaryButton
              testID="projects-dialog-pick"
              label={t("projects.pickFolder")}
              onPress={() => {
                void store.pickFolderForDialog(title());
              }}
            />
          </View>
        ) : dlg()?.kind === "remove" ? (
          <Text style={{ fontSize: 11, lineHeight: 18, color: tokenColor("fgMuted") }}>
            {t("projects.removeConfirmBody")} ({dlg()?.projectName ?? ""})
          </Text>
        ) : dlg()?.kind === "forgetCopy" ? (
          <Text style={{ fontSize: 11, lineHeight: 18, color: tokenColor("fgMuted") }}>
            {t("projects.forgetConfirmBody")} ({dlg()?.skill ?? ""})
          </Text>
        ) : null}

        {dlg()?.error ? (
          <Text style={{ fontSize: 11, color: tokenColor("dangerFg") }}>
            {dlg()?.error ?? ""}
          </Text>
        ) : null}
      </View>
    </Modal>
  );
}
