// The realtime connection (`GET /api/v1/ws`, crates/protocol/src/chat.rs). It sends the
// `hello` frame, hands every server frame to `onFrame`, and reconnects with backoff when
// the connection drops. Refusals (bad session, no access) don't reconnect.

import type { ServerFrame } from "./generated/ServerFrame";

export type RealtimeStatus = "connecting" | "open" | "closed";

export interface RealtimeOptions {
  url: string;
  token: string;
  campaignId: string;
  onFrame: (frame: ServerFrame) => void;
  onStatus?: (status: RealtimeStatus) => void;
}

/** Error codes after which reconnecting can't help. */
const FATAL = new Set(["unauthenticated", "forbidden", "campaign_not_found"]);
const MAX_DELAY_MS = 15_000;

export class RealtimeClient {
  private socket: WebSocket | undefined;
  private retries = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private stopped = false;

  constructor(private readonly options: RealtimeOptions) {
    this.connect();
  }

  /** Closes the connection for good. Safe to call from a cleanup: it reports nothing synchronously. */
  close(): void {
    this.stopped = true;
    clearTimeout(this.timer);
    this.socket?.close(); // its close event reports "closed"
  }

  private connect(): void {
    if (this.stopped) return;
    this.options.onStatus?.("connecting");
    const socket = new WebSocket(this.options.url);
    this.socket = socket;
    socket.addEventListener("open", () => {
      socket.send(
        JSON.stringify({
          type: "hello",
          data: { token: this.options.token, campaign_id: this.options.campaignId },
        }),
      );
    });
    socket.addEventListener("message", (event) => {
      let frame: ServerFrame;
      try {
        frame = JSON.parse(String(event.data)) as ServerFrame;
      } catch {
        return; // not ours: ignore
      }
      if (frame.type === "welcome") {
        this.retries = 0;
        this.options.onStatus?.("open");
      }
      if (frame.type === "error" && FATAL.has(frame.data.code)) this.stopped = true;
      this.options.onFrame(frame);
    });
    socket.addEventListener("close", () => {
      if (this.stopped) {
        this.options.onStatus?.("closed");
        return;
      }
      this.options.onStatus?.("connecting");
      const delay = Math.min(MAX_DELAY_MS, 500 * 2 ** this.retries++);
      this.timer = setTimeout(() => this.connect(), delay);
    });
  }
}
