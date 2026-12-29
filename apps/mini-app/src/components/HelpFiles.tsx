import { useEffect, useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import { SafeDialog } from "./SafeDialog";

export type HelpFile = { id: string; name: string; mime: string; size: number };
type Draft = HelpFile & { url: string; received: number };
const chunk = 36864;
const mb = 1024 * 1024;
const types = ["image/png", "image/jpeg", "image/webp"];
const human = (n: number) =>
  n >= mb ? (n / mb).toFixed(1) + " MB" : Math.ceil(n / 1024) + " KB";

async function transfer<T>(
  input: Record<string, unknown>,
  signal?: AbortSignal,
) {
  return (
    await callContract<T>(
      "FT.platform.admin.v1",
      { request_id: newRequestId("file"), operation: "platform_help", input },
      { mutation: true, signal },
    )
  ).result;
}
async function preview(file: File) {
  const url = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
  const picture = new Image();
  picture.src = url;
  await picture.decode();
  if (
    !picture.naturalWidth ||
    picture.naturalWidth * picture.naturalHeight > 40000000
  )
    throw Error();
  return url;
}

export function useHelpFiles(ru: boolean, staff: boolean, ticketId?: string) {
  const tr = (a: string, b: string) => (ru ? a : b);
  const [items, setItems] = useState<Draft[]>([]);
  const [error, setError] = useState("");
  const [progress, setProgress] = useState("");
  const [large, setLarge] = useState<Draft>();
  const active = useRef<AbortController | null>(null);
  const current = useRef<Draft[]>([]);
  function replace(next: Draft[]) {
    current.current = next;
    setItems(next);
  }
  function clear() {
    replace([]);
    setError("");
    setProgress("");
    setLarge(undefined);
  }
  useEffect(() => {
    clear();
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, [ticketId, staff]);

  async function select(files: File[]) {
    if (!files.length || active.current) return;
    const prior = current.current;
    if (prior.length + files.length > 3)
      return setError(
        tr("До трёх файлов на сообщение.", "Up to three files per message."),
      );
    if (
      files.some(
        (f) =>
          !types.includes(f.type) ||
          !f.size ||
          f.name.length > 180 ||
          /[\\/\x00-\x1f]/.test(f.name),
      )
    )
      return setError(
        tr(
          "Выберите PNG, JPEG или WEBP с именем до 180 символов.",
          "Choose PNG, JPEG or WEBP with a name up to 180 characters.",
        ),
      );
    if (
      files.some((f) => f.size > 10 * mb) ||
      [...prior, ...files].reduce((n, f) => n + f.size, 0) > 20 * mb
    )
      return setError(
        tr(
          "До 10 МБ на файл и 20 МБ на сообщение.",
          "Up to 10 MB per file and 20 MB per message.",
        ),
      );
    const job = (active.current = new AbortController());
    setProgress(tr("Проверка…", "Checking…"));
    setError("");
    try {
      const next = [...prior];
      for (const f of files) {
        const url = await preview(f);
        if (job.signal.aborted) return;
        next.push({
          id: crypto.randomUUID(),
          name: f.name,
          mime: f.type,
          size: f.size,
          url,
          received: 0,
        });
      }
      replace(next);
    } catch {
      if (!job.signal.aborted)
        setError(
          tr(
            "Не удалось открыть изображение. Проверьте формат и размер до 40 Мп.",
            "Cannot open image. Check the format and 40 MP limit.",
          ),
        );
    } finally {
      if (active.current === job) {
        active.current = null;
        setProgress("");
      }
    }
  }

  async function upload() {
    if (active.current) throw Error("HELP_FILES_BUSY");
    const job = (active.current = new AbortController());
    const drafts = current.current;
    const total = drafts.reduce((n, f) => n + f.size, 0);
    setError("");
    try {
      for (const f of drafts) {
        const start = f.url.indexOf(",") + 1;
        while (f.received < f.size) {
          const sent = drafts.reduce((n, item) => n + item.received, 0);
          setProgress(
            tr("Загрузка", "Uploading") +
              " " +
              Math.floor((sent * 100) / total) +
              "%",
          );
          const from = start + (f.received / 3) * 4;
          const { received } = await transfer<{ received: number }>(
            {
              action: "upload",
              staff,
              file_id: f.id,
              name: f.name,
              size: f.size,
              mime: f.mime,
              offset: f.received,
              data: f.url.slice(from, from + (chunk / 3) * 4),
            },
            job.signal,
          );
          if (
            job.signal.aborted ||
            received !== Math.min(f.size, f.received + chunk)
          )
            throw Error("HELP_FILE_PART");
          f.received = received;
        }
      }
      return drafts.map((f) => f.id);
    } catch (e) {
      if (!job.signal.aborted)
        setError(
          tr(
            "Загрузка прервана. Повторите отправку или выберите файл заново.",
            "Upload interrupted. Retry sending or select the file again.",
          ),
        );
      throw e;
    } finally {
      if (active.current === job) {
        active.current = null;
        setProgress("");
      }
    }
  }
  function remove(f: Draft) {
    replace(items.filter((x) => x !== f));
    setError("");
    if (f.received)
      void transfer({ action: "discard", staff, file_id: f.id }).catch(
        () => {},
      );
  }
  function picker(busy: boolean) {
    const disabled = busy || !!progress;
    const label = tr("Прикрепить изображение", "Attach image");
    return (
      <>
        <label
          className="r7-icon-action"
          style={{
            position: "relative",
            display: "inline-flex",
            width: 36,
            height: 36,
            alignItems: "center",
            justifyContent: "center",
            overflow: "hidden",
          }}
          title={label}
        >
          <svg
            width="20"
            height="20"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            aria-hidden="true"
          >
            <path d="M21 11 12 20a6 6 0 0 1-8-9l9-9a4 4 0 1 1 6 6l-9 9a2 2 0 1 1-3-3l8-8" />
          </svg>
          <input
            type="file"
            aria-label={label}
            multiple
            accept={types.join(",")}
            disabled={disabled}
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              opacity: 0,
              cursor: "pointer",
            }}
            onChange={(e) => {
              const files = Array.from(e.target.files ?? []);
              e.target.value = "";
              void select(files);
            }}
          />
        </label>
        {items.map((f) => (
          <div
            key={f.id}
            style={{ display: "flex", gap: 6, alignItems: "center" }}
          >
            <button type="button" onClick={() => setLarge(f)}>
              <img
                width={44}
                height={44}
                style={{ objectFit: "cover" }}
                alt={f.name}
                src={f.url}
              />
            </button>
            <small style={{ overflowWrap: "anywhere", flex: 1 }}>
              <bdi>{f.name}</bdi> · {human(f.size)}
            </small>
            <button
              type="button"
              className="r7-icon-action"
              disabled={disabled}
              aria-label={tr("Убрать ", "Remove ") + f.name}
              onClick={() => remove(f)}
            >
              ×
            </button>
          </div>
        ))}
        {progress && <small role="status">{progress}</small>}
        {error && <small role="alert">{error}</small>}
        {large && (
          <Viewer
            file={large}
            url={large.url}
            close={() => setLarge(undefined)}
          />
        )}
      </>
    );
  }
  return { picker, upload, clear, busy: !!progress };
}

function Viewer({
  file,
  url,
  close,
}: {
  file: HelpFile;
  url: string;
  close: () => void;
}) {
  return (
    <SafeDialog open title={file.name} onClose={close}>
      <img
        src={url}
        alt={file.name}
        style={{ width: "100%", maxHeight: "72vh", objectFit: "contain" }}
      />
    </SafeDialog>
  );
}

async function download(file: HelpFile, staff: boolean, signal: AbortSignal) {
  if (!types.includes(file.mime) || file.size <= 0 || file.size > 10 * mb)
    throw Error("HELP_FILE_TYPE");
  const parts: string[] = [];
  for (let offset = 0; offset < file.size; offset += chunk) {
    const { data } = await transfer<{ data: string }>(
      { action: "download", file_id: file.id, offset, staff },
      signal,
    );
    if (
      signal.aborted ||
      atob(data).length !== Math.min(chunk, file.size - offset)
    )
      throw Error("HELP_FILE_PART");
    parts.push(data);
  }
  return "data:" + file.mime + ";base64," + parts.join("");
}

function Thumbnail({
  file,
  staff,
  ru,
}: {
  file: HelpFile;
  staff: boolean;
  ru: boolean;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  const [url, setUrl] = useState("");
  const [large, setLarge] = useState("");
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const job = useRef<AbortController | null>(null);
  async function load(open: boolean) {
    if (job.current) return;
    const task = (job.current = new AbortController());
    setFailed(false);
    setBusy(true);
    try {
      // Reauthorize on opening, even if the thumbnail was already loaded.
      const data = await download(file, staff, task.signal);
      if (!task.signal.aborted) {
        setUrl(data);
        if (open) setLarge(data);
      }
    } catch {
      if (!task.signal.aborted) {
        setFailed(true);
        setUrl("");
      }
    } finally {
      if (job.current === task) {
        job.current = null;
        setBusy(false);
      }
    }
  }
  useEffect(() => {
    const observer =
      typeof IntersectionObserver === "undefined"
        ? null
        : new IntersectionObserver((entries) => {
            if (entries.some((entry) => entry.isIntersecting)) {
              observer?.disconnect();
              void load(false);
            }
          });
    if (observer && ref.current) observer.observe(ref.current);
    return () => {
      observer?.disconnect();
      job.current?.abort();
      job.current = null;
    };
  }, [file.id, staff]);
  return (
    <>
      <button
        ref={ref}
        type="button"
        disabled={busy}
        className="r4-secondary"
        onClick={() => void load(true)}
        style={{
          display: "flex",
          alignItems: "center",
          gap: 6,
          overflowWrap: "anywhere",
        }}
      >
        {url && (
          <img
            src={url}
            alt=""
            width={60}
            height={60}
            style={{ objectFit: "cover" }}
            onError={() => {
              setFailed(true);
              setUrl("");
              setLarge("");
            }}
          />
        )}
        <small>
          <bdi>{file.name}</bdi> · {human(file.size)}{" "}
          {busy
            ? "…"
            : failed
              ? ru
                ? "Не удалось открыть. Повторить"
                : "Cannot open. Retry"
              : ""}
        </small>
      </button>
      {large && <Viewer file={file} url={large} close={() => setLarge("")} />}
    </>
  );
}
export function HelpImages({
  files,
  staff,
  ru,
}: {
  files?: HelpFile[];
  staff: boolean;
  ru: boolean;
}) {
  return (
    <>
      {files?.map((file) => (
        <Thumbnail
          key={file.id + String(staff)}
          file={file}
          staff={staff}
          ru={ru}
        />
      ))}
    </>
  );
}
