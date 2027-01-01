import { JSBChannel, JSBError, type JSBInvokeResponse } from "jsb";
import { v4 as uuid } from "uuid";
import type { JsbMethod } from "./jsb-methods";

const chunkSize = 256 * 1024;

async function withFileChannel<T>(
  signal: AbortSignal,
  run: (channel: JSBChannel) => Promise<T>,
) {
  signal.throwIfAborted();
  const channel = new JSBChannel();
  const close = () => channel.close();
  signal.addEventListener("abort", close, { once: true });
  try {
    await channel.waitUntilOpen();
    signal.throwIfAborted();
    return await run(channel);
  } finally {
    signal.removeEventListener("abort", close);
    close();
  }
}

function exchange(
  channel: JSBChannel,
  message: string | ArrayBuffer,
): Promise<string | ArrayBuffer> {
  return new Promise((resolve, reject) => {
    const cleanup = () => {
      clearTimeout(timer);
      channel.off("message", receive);
      channel.off("error", fail);
      channel.off("close", close);
    };
    const fail = (error: unknown) => {
      cleanup();
      reject(error);
    };
    const close = () => fail(new Error("The file transfer channel closed."));
    const receive = (response: string | ArrayBuffer) => {
      cleanup();
      resolve(response);
    };
    const timer = setTimeout(
      () => fail(new Error("The file transfer channel timed out.")),
      120_000,
    );
    channel.on("message", receive);
    channel.on("error", fail);
    channel.on("close", close);
    try {
      channel.postMessage(message);
    } catch (error) {
      fail(error);
    }
  });
}

function fileRequest(channel: JSBChannel, method: JsbMethod, data?: object) {
  const id = uuid();
  return exchange(
    channel,
    JSON.stringify({ type: "invoke.request", id, method, data }),
  ).then((message) => {
    if (typeof message !== "string") {
      throw new Error("Invalid response from the file transfer channel.");
    }
    const response = JSON.parse(message) as JSBInvokeResponse;
    if (response.type !== "invoke.response" || response.id !== id) {
      throw new Error("Invalid response from the file transfer channel.");
    }
    if ("error" in response) {
      const { code, message, details } = response.error;
      throw new JSBError(
        code ?? "JSB_NATIVE_ERROR",
        message ?? "The file request failed.",
        details,
      );
    }
    return response.data;
  });
}

export function readPickedFile(path: string, signal: AbortSignal) {
  return withFileChannel(signal, async (channel) => {
    const { name, size } = (await fileRequest(channel, "fs.openRead", {
      path,
    })) as { name?: string; size: number };
    if (!Number.isSafeInteger(size) || size < 0) {
      throw new Error("Invalid file size from the native bridge.");
    }
    const bytes = new Uint8Array(size);
    let offset = 0;
    while (offset < size) {
      signal.throwIfAborted();
      const chunk = await exchange(channel, new Uint8Array(1).buffer);
      if (
        !(chunk instanceof ArrayBuffer) ||
        chunk.byteLength === 0 ||
        chunk.byteLength > size - offset
      ) {
        throw new Error("Invalid file data from the native bridge.");
      }
      bytes.set(new Uint8Array(chunk), offset);
      offset += chunk.byteLength;
    }
    signal.throwIfAborted();
    const encodedName = path.split("/").pop() ?? "";
    const fallbackName = path.includes("://")
      ? decodeURIComponent(encodedName).split("/").pop()
      : encodedName;
    return { name: name || fallbackName || "file", bytes };
  });
}

export function writePickedFile(
  path: string,
  bytes: Uint8Array,
  signal: AbortSignal,
) {
  return withFileChannel(signal, async (channel) => {
    await fileRequest(channel, "fs.openWrite");
    for (let offset = 0; offset < bytes.length; offset += chunkSize) {
      signal.throwIfAborted();
      const chunk = new Uint8Array(bytes.subarray(offset, offset + chunkSize));
      const ack = await exchange(channel, chunk.buffer);
      if (
        !(ack instanceof ArrayBuffer) ||
        ack.byteLength !== 1 ||
        new Uint8Array(ack)[0] !== 0
      ) {
        throw new Error(
          "Invalid file write acknowledgement from the native bridge.",
        );
      }
    }
    signal.throwIfAborted();
    await fileRequest(channel, "fs.finishWrite", { path });
  });
}
