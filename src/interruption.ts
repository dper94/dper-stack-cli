import { setImmediate } from "node:timers/promises";
import { Cancelled } from "./failure.ts";

export type Interruption = { signal: AbortSignal; checkpoint: () => Promise<void> };

export function listenForInterruption(): Interruption {
  const controller = new AbortController();
  process.on("SIGINT", () => {
    controller.abort();
  });
  return {
    signal: controller.signal,
    checkpoint: async () => {
      await setImmediate();
      if (controller.signal.aborted) throw new Cancelled();
    },
  };
}
