import "../components/S4R6.css";
import { useEffect, useRef, useState } from "react";
import { newIdempotencyKey, newRequestId } from "../api/client";
import { bindDevice, confirmDevice, prepareDevice, proveDevice } from "../api/ftConnection";
import { previewFormVersion } from "../api/onboarding";
import type { ScopeSelector } from "../api/types";
import type { StepUpReadyPayload } from "../components/StepUpPanel";
import { useI18n } from "../i18n";
import { FtDeviceConfirmation } from "../components/FtDeviceConfirmation";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";

export const publishCommand = "CR-04.form.publish.v1";

async function publication(scope: ScopeSelector, community: string, form: string, version: number) {
  const { result } = await previewFormVersion({ scope, form_id: form, form_version: version });
  if (result.form_id !== form || result.version !== version) throw Error();
  return {
    request_id: newRequestId("form-pub"),
    idempotency_key: newIdempotencyKey("form-pub"),
    expected_version: version,
    scope,
    input: {
      community_id: community,
      form_id: form,
      choices: result.choices.map(({ choice_id, label, kind, label_i18n }) =>
        ({ choice_id, label, kind, label_i18n })),
      rules_text: result.rules_i18n?.ru ?? result.rules_text,
      rules_i18n: result.rules_i18n,
    },
  };
}

type Request = Awaited<ReturnType<typeof publication>>;
export type PublicationProof = StepUpReadyPayload & { request?: Request };
type Challenge = Awaited<ReturnType<typeof confirmDevice>> & { request: Request };

export function FormDeviceConfirmation({ scope, project, community, form, version, ready, disabled, onReady, reset }: {
  scope: ScopeSelector;
  project: string;
  community: string;
  form: string;
  version: number;
  ready: boolean;
  disabled: boolean;
  onReady: (proof: PublicationProof) => void;
  reset: () => void;
}) {
  const { subjectId } = useSession();
  const { activeProject } = useHome();
  const name = activeProject?.project_id === project && activeProject.community_id === community
    ? activeProject.name : undefined;
  const ru = useI18n().locale === "ru";
  const [pending, enroll] = useState<Challenge>();
  const [busy, wait] = useState(false);
  const [failed, fail] = useState(false);
  const live = useRef(false);
  const running = useRef(false);
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);

  async function verify() {
    if (disabled || running.current || !subjectId || ready) return;
    running.current = true;
    wait(true);
    fail(false);
    try {
      let current = pending;
      if (!current) {
        const request = await publication(scope, community, form, version);
        if (!live.current) return;
        const device = await prepareDevice(subjectId, project);
        if (!live.current) return;
        const challenge = await confirmDevice(device, publishCommand, request);
        if (!live.current) return;
        current = { ...challenge, request };
        if (challenge.enrolling) {
          enroll(current);
          return;
        }
      } else {
        if (Date.now() >= current.expires) throw Error();
        await bindDevice(current.device);
        if (!live.current) return;
      }
      const { device, request, challenge, expires } = current;
      const proofId = await proveDevice(device, publishCommand, request, challenge, expires, () => live.current);
      if (!live.current) return;
      if (Date.now() >= expires) throw Error();
      enroll(undefined);
      onReady({ request, proofId, intentId: challenge, expiresAt: new Date(expires).toISOString() });
    } catch {
      if (live.current) {
        enroll(undefined);
        fail(true);
      }
    } finally {
      running.current = false;
      if (live.current) wait(false);
    }
  }

  return (
    <div data-s4r6="" className="stack-sm" data-testid="form-publish-stepup-panel">
      <FtDeviceConfirmation
        operation={ru ? "Публикация анкеты" : "Publish form"}
        target={[name, ru ? `Черновик №${version}` : `Draft #${version}`].filter(Boolean).join(" · ")}
        enrolling={!!pending} ready={ready} busy={busy} disabled={disabled || !subjectId}
        failed={failed} onConfirm={() => void verify()} onCancel={reset}
        confirmTestId="form-publish-stepup-start-btn"
        confirmLabel={ru ? "Подтвердить публикацию" : "Verify publication"}
        nextStep={ru ? "Устройство подтвердило действие. Анкета ещё не опубликована. Чтобы завершить, нажмите кнопку публикации."
          : "Device verified. The form is still a draft. Press the publish button to finish."}
      />
    </div>
  );
}
