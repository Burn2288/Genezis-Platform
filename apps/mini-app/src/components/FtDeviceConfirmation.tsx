import { useI18n } from "../i18n";

type Props = {
  operation: string;
  target: string;
  enrolling: boolean;
  ready: boolean;
  busy: boolean;
  disabled: boolean;
  failed: boolean;
  confirmLabel: string;
  confirmTestId?: string;
  nextStep: string;
  onConfirm: () => void;
  onCancel: () => void;
};

// Presentation only. The caller owns the challenge and the exact request being signed.
export function FtDeviceConfirmation(props: Props) {
  const ru = useI18n().locale === "ru";
  const { enrolling, ready, busy, disabled } = props;
  return (
    <div className="stack-sm" style={{ overflowWrap: "anywhere" }}>
      <strong>{props.operation} · {props.target}</strong>
      {ready ? (
        <p role="status">{props.nextStep}</p>
      ) : (
        <>
          <p role="status">
            {busy ? (ru ? "Проверяем устройство…" : "Checking device…")
              : enrolling
                ? (ru ? "Привяжите этот браузер к проекту только на своём устройстве. При следующем подтверждении используйте тот же браузер."
                  : "Link this browser to the project only on your own device. Use the same browser next time.")
                : (ru ? "Если устройство уже привязано, подтвердите действие в том же браузере."
                  : "If your device is already linked, confirm in the same browser.")}
          </p>
          <button className="btn btn-primary touch-target" type="button" disabled={busy || disabled}
            data-testid={props.confirmTestId} onClick={props.onConfirm}>
            {enrolling ? (ru ? "Привязать устройство и подтвердить" : "Link device and verify")
              : props.confirmLabel}
          </button>
        </>
      )}
      {props.failed && <p role="alert">{ru
        ? "Не удалось подтвердить действие. Проверьте доступ к проекту и откройте его в браузере привязанного устройства."
        : "Verification failed. Check project access and open it in the browser on your linked device."}</p>}
      {(enrolling || ready) && <button className="btn btn-ghost" type="button"
        onClick={props.onCancel} disabled={busy || disabled}>
        {ru ? "Отменить подтверждение" : "Cancel verification"}
      </button>}
    </div>
  );
}
