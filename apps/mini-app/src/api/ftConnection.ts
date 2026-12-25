import { ftRequest } from "./ftRequest";

export class DeviceError extends Error {}

const unsupported =
  "Устройство не поддерживает Ed25519 или недоступно защищённое хранилище браузера. Откройте проект на поддерживаемом устройстве.";
const mismatch =
  "Не удалось подтвердить устройство. Откройте проект в том же браузере на привязанном устройстве. Ключ не заменён.";

// IndexedDB clones CryptoKey directly. add (never put) also protects against concurrent tabs.
async function storage(id: string, pair?: CryptoKeyPair) {
  const db = await new Promise<IDBDatabase>((resolve, reject) => {
    const open = indexedDB.open("genezis.ft.connection.v1", 1);
    open.onupgradeneeded = () => open.result.createObjectStore("devices");
    open.onerror = open.onblocked = () => reject(new DeviceError(unsupported));
    open.onsuccess = () => resolve(open.result);
  });
  try {
    return await new Promise<CryptoKeyPair | undefined>((resolve, reject) => {
      const tx = db.transaction("devices", pair ? "readwrite" : "readonly");
      const store = tx.objectStore("devices");
      if (pair) store.add(pair, id);
      const read = store.get(id);
      tx.oncomplete = () => resolve(read.result);
      tx.onabort = () =>
        reject(
          new DeviceError(
            tx.error?.name === "ConstraintError" ? mismatch : unsupported,
          ),
        );
    });
  } finally {
    db.close();
  }
}

function hex(bytes: ArrayBuffer) {
  return Array.from(new Uint8Array(bytes), (b) =>
    b.toString(16).padStart(2, "0"),
  ).join("");
}

export async function prepareDevice(subject: string, project: string) {
  const id = JSON.stringify([subject, project]);
  try {
    const saved = await storage(id);
    const pair =
      saved ??
      ((await crypto.subtle.generateKey("Ed25519", false, [
        "sign",
        "verify",
      ])) as CryptoKeyPair);
    if (
      pair.privateKey.extractable ||
      pair.privateKey.algorithm.name !== "Ed25519"
    )
      throw Error();
    const public_key = hex(
      await crypto.subtle.exportKey("raw", pair.publicKey),
    );
    if (public_key.length !== 64) throw Error();
    return { id, pair, public_key, saved: !!saved };
  } catch {
    throw new DeviceError(unsupported);
  }
}
type Device = Awaited<ReturnType<typeof prepareDevice>>;
export async function bindDevice(device: Device) {
  if (!device.saved) await storage(device.id, device.pair);
}

function deadline(seconds: number) {
  if (!Number.isSafeInteger(seconds) || seconds * 1000 <= Date.now())
    throw Error();
  return Math.min(seconds * 1000, Date.now() + 900000);
}

export async function confirmDevice(
  device: Device,
  command_id: string,
  request: object,
) {
  const result = await ftRequest<{
    challenge_id: string;
    expires_at: number;
    enrolling: boolean;
  }>("connection", {
    op: "confirm",
    command_id,
    request,
    public_key: device.public_key,
  }).catch((error) => {
    if (error.message === "403" || error.message === "409")
      throw new DeviceError(
        mismatch + " Проверьте также доступ и версию проекта.",
      );
    throw error;
  });
  if (
    typeof result.enrolling !== "boolean" ||
    typeof result.challenge_id !== "string" ||
    !result.challenge_id.trim()
  )
    throw Error();
  if (!result.enrolling && !device.saved) throw new DeviceError(mismatch);
  return {
    device,
    challenge: result.challenge_id,
    expires: deadline(result.expires_at),
    enrolling: result.enrolling,
  };
}

export async function proveDevice(
  device: Device,
  command_id: string,
  request: object,
  challenge_id: string,
  expires: number,
  live: () => boolean,
) {
  const message = new TextEncoder().encode(
    "GENEZIS-FT-CONNECTION-V1\n" + challenge_id,
  );
  const signature = hex(
    await crypto.subtle.sign("Ed25519", device.pair.privateKey, message),
  );
  if (!live() || Date.now() >= expires || signature.length !== 128)
    throw Error();
  const result = await ftRequest<{ proof_id: string; expires_at: number }>(
    "connection",
    {
      op: "prove",
      command_id,
      request,
      public_key: device.public_key,
      challenge_id,
      signature,
    },
  );
  deadline(result.expires_at);
  if (typeof result.proof_id !== "string" || !result.proof_id.trim())
    throw Error();
  return result.proof_id;
}
