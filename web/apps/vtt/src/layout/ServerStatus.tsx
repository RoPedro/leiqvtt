import { ApiClient } from "@leiqvtt/client-sdk";
import { createMemo, Errored, Loading } from "solid-js";
import { m } from "../paraglide/messages.js";

const api = new ApiClient();

/** Compact server connection indicator (details in the tooltip). */
export function ServerStatus() {
  const health = createMemo(() => api.health());

  return (
    <div class="server-status" aria-live="polite">
      <Errored
        fallback={(_error, retry) => (
          <span class="server-status__line server-status__line--offline">
            <span class="server-status__dot" />
            {m.server_status_offline()}
            <button type="button" class="link-button" onClick={() => retry()}>
              {m.server_status_retry()}
            </button>
          </span>
        )}
      >
        <Loading
          fallback={
            <span class="server-status__line">
              <span class="server-status__dot server-status__dot--pending" />
              {m.server_status_checking()}
            </span>
          }
        >
          <span
            class="server-status__line server-status__line--online"
            title={m.server_status_details({
              server_version: health().server_version,
              protocol_version: health().protocol_version,
              sqlite_version: health().sqlite_version,
            })}
          >
            <span class="server-status__dot" />
            {m.server_status_online()}
          </span>
        </Loading>
      </Errored>
    </div>
  );
}
