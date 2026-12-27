import type { Scene, ScenePlayer, SceneUndo, UpdateSceneRequest } from "@leiqvtt/client-sdk";
import { createSignal, For, onSettled, Show } from "solid-js";
import { api } from "../api";
import { initialValue } from "../components/initialValue";
import { locale } from "../i18n";
import { m } from "../paraglide/messages.js";
import { sceneErrorText, sceneList } from "../scenes";
import type { Role } from "../session";
import { ariaBool } from "./aria";
import { ChevronIcon } from "./icons";
import { isUndoKey, undoTarget } from "./undoKey";

/** The server's limit (`SCENE_NAME_MAX` in crates/protocol). */
const NAME_MAX = 80;

function undoText(undo: SceneUndo): string {
  const name = undo.scene_name ?? "";
  switch (undo.action) {
    case "created":
      return m.scene_undo_created({ name });
    case "duplicated":
      return m.scene_undo_duplicated({ name });
    case "renamed":
      return m.scene_undo_renamed({ name });
    case "published":
      return m.scene_undo_published({ name });
    case "unpublished":
      return m.scene_undo_unpublished({ name });
    case "reordered":
      return m.scene_undo_reordered();
    case "deleted":
      return m.scene_undo_deleted({ name });
  }
}

/**
 * The scenes, opened from the tools bar (docs/TODO.md §3.4). Everyone opens a scene by
 * clicking it; the GM also manages them and moves players.
 */
export function ScenesPanel(props: {
  id: string;
  open: boolean;
  gameId: string;
  role: Role;
  onClose: () => void;
}) {
  const [expanded, setExpanded] = createSignal<string | undefined>();
  const [error, setError] = createSignal<string | undefined>();
  const [busy, setBusy] = createSignal(false);
  const isGm = () => props.role === "gm";
  const undo = () => sceneList().gm?.undo ?? undefined;

  /** Runs one request at a time; whether it worked. The list updates by the live event. */
  const run = async (action: () => Promise<unknown>): Promise<boolean> => {
    if (busy()) return false;
    setBusy(true);
    setError(undefined);
    try {
      await action();
      return true;
    } catch (e) {
      setError(sceneErrorText(e));
      return false;
    } finally {
      setBusy(false);
    }
  };
  const undoLast = () => run(() => api.undoScenes(props.gameId));
  onSettled(() => {
    const onUndoKey = (event: KeyboardEvent) => {
      if (undoTarget(event) !== "scenes" || !isGm() || !undo()) return;
      event.preventDefault();
      void undoLast();
    };
    window.addEventListener("keydown", onUndoKey);
    return () => window.removeEventListener("keydown", onUndoKey);
  });

  const create = async (form: HTMLFormElement) => {
    const name = String(new FormData(form).get("name") ?? "");
    if (await run(() => api.createScene(props.gameId, { name }))) form.reset();
  };

  /** Moves a scene one place up (-1) or down (1). */
  const shift = (scene: Scene, by: -1 | 1) => {
    const ids = sceneList().scenes.map((each) => each.id);
    const from = ids.indexOf(scene.id);
    ids.splice(from, 1);
    ids.splice(from + by, 0, scene.id);
    return run(() => api.orderScenes(props.gameId, { scene_ids: ids }));
  };

  return (
    <section
      id={props.id}
      class={["dice-panel", "scenes-panel", { "dice-panel--open": props.open }]}
      aria-label={m.tool_scenes()}
      aria-hidden={ariaBool(!props.open)}
      inert={!props.open}
      onKeyDown={(event) => {
        if (event.key === "Escape") props.onClose();
      }}
    >
      <h3 class="dice-panel__title">{m.tool_scenes()}</h3>
      <Show
        when={sceneList().scenes.length > 0}
        fallback={
          <p class="dice-panel__hint">{isGm() ? m.scenes_empty_gm() : m.scenes_empty_player()}</p>
        }
      >
        <ul class="scene-list">
          <For each={sceneList().scenes} keyed={(scene) => scene.id}>
            {(scene, index) => (
              <SceneRow
                scene={scene()}
                isGm={isGm()}
                expanded={expanded() === scene().id}
                first={index() === 0}
                last={index() === sceneList().scenes.length - 1}
                busy={busy()}
                onOpen={() => void run(() => api.viewScene(props.gameId, scene().id))}
                onExpand={() => setExpanded(expanded() === scene().id ? undefined : scene().id)}
                onMove={(userIds) =>
                  void run(() =>
                    api.moveToScene(props.gameId, scene().id, userIds ? { user_ids: userIds } : {}),
                  )
                }
                onUpdate={(change) => run(() => api.updateScene(props.gameId, scene().id, change))}
                onDuplicate={() => void run(() => api.duplicateScene(props.gameId, scene().id))}
                onDelete={() => void run(() => api.deleteScene(props.gameId, scene().id))}
                onShift={(by) => void shift(scene(), by)}
                onUndoGrid={() => void run(() => api.undoSceneEdit(props.gameId, scene().id))}
              />
            )}
          </For>
        </ul>
      </Show>

      <Show when={error()}>
        <p class="form-error" role="alert">
          {error()}
        </p>
      </Show>

      <Show when={isGm()}>
        <form
          class="scenes-panel__create"
          onSubmit={(event) => {
            event.preventDefault();
            void create(event.currentTarget);
          }}
        >
          <input
            name="name"
            class="scenes-panel__name"
            type="text"
            required
            maxlength={NAME_MAX}
            autocomplete="off"
            placeholder={m.scene_new_name()}
            aria-label={m.scene_new_name()}
          />
          <button type="submit" class="btn btn--small btn--primary" disabled={busy()}>
            {m.scene_create()}
          </button>
        </form>
        <Show when={undo()}>
          {(last) => (
            <button
              type="button"
              class="btn btn--small btn--ghost scenes-panel__undo"
              disabled={busy()}
              title={m.undo_shortcut()}
              onClick={() => void undoLast()}
            >
              {undoText(last())}
            </button>
          )}
        </Show>
      </Show>
    </section>
  );
}

function SceneRow(props: {
  scene: Scene;
  isGm: boolean;
  expanded: boolean;
  first: boolean;
  last: boolean;
  busy: boolean;
  onOpen: () => void;
  onExpand: () => void;
  /** Without ids: the whole party. */
  onMove: (userIds?: string[]) => void;
  onUpdate: (change: UpdateSceneRequest) => Promise<boolean>;
  onDuplicate: () => void;
  onDelete: () => void;
  onShift: (by: -1 | 1) => void;
  /** The grid is in the history of the scene itself, with its images. */
  onUndoGrid: () => void;
}) {
  const [renaming, setRenaming] = createSignal(false);
  const actionsId = () => `scene-actions-${props.scene.id}`;
  const current = () => sceneList().current_scene_id === props.scene.id;
  const home = () => sceneList().home_scene_id === props.scene.id;
  const players = (): ScenePlayer[] => sceneList().gm?.players ?? [];
  const elsewhere = () => players().filter((player) => player.scene_id !== props.scene.id);

  const meta = () => {
    const parts: string[] = [];
    if (current()) parts.push(m.scene_you_are_here());
    if (home()) parts.push(props.isGm ? m.scene_party_here() : m.scene_home());
    if (props.isGm) {
      const here = players()
        .filter((player) => player.scene_id === props.scene.id)
        .map((player) => player.display_name);
      if (here.length > 0) parts.push(new Intl.ListFormat(locale()).format(here));
      parts.push(props.scene.public ? m.scene_public() : m.scene_private());
    }
    return parts.join(" · ");
  };

  const rename = async (form: HTMLFormElement) => {
    const name = String(new FormData(form).get("name") ?? "");
    if (await props.onUpdate({ name })) setRenaming(false);
  };

  return (
    <li class={["scene-row", { "scene-row--current": current() }]}>
      <div class="scene-row__main">
        <button
          type="button"
          class="scene-row__open"
          aria-current={current() ? "true" : undefined}
          disabled={props.busy}
          onClick={() => props.onOpen()}
        >
          <span class="scene-row__name">{props.scene.name}</span>
          <span class="scene-row__meta">{meta()}</span>
        </button>
        <Show when={props.isGm}>
          <button
            type="button"
            class="icon-button"
            aria-expanded={ariaBool(props.expanded)}
            aria-controls={actionsId()}
            aria-label={m.scene_actions({ name: props.scene.name })}
            title={m.scene_actions({ name: props.scene.name })}
            onClick={() => props.onExpand()}
          >
            <ChevronIcon direction={props.expanded ? "up" : "down"} />
          </button>
        </Show>
      </div>

      <Show when={props.isGm && props.expanded}>
        <div class="scene-row__actions" id={actionsId()}>
          <button
            type="button"
            class="btn btn--small btn--primary"
            disabled={props.busy}
            title={m.scene_move_all_hint()}
            onClick={() => props.onMove()}
          >
            {m.scene_move_all()}
          </button>
          <For each={elsewhere()} keyed={(player) => player.user_id}>
            {(player) => (
              <button
                type="button"
                class="btn btn--small"
                disabled={props.busy}
                onClick={() => props.onMove([player().user_id])}
              >
                {m.scene_move_one({ name: player().display_name })}
              </button>
            )}
          </For>
          <button
            type="button"
            class="btn btn--small"
            disabled={props.busy}
            title={m.scene_public_hint()}
            onClick={() => void props.onUpdate({ public: !props.scene.public })}
          >
            {props.scene.public ? m.scene_make_private() : m.scene_make_public()}
          </button>
          <button type="button" class="btn btn--small" onClick={() => setRenaming(!renaming())}>
            {m.scene_rename()}
          </button>
          <button
            type="button"
            class="btn btn--small"
            disabled={props.busy}
            onClick={() => props.onDuplicate()}
          >
            {m.scene_duplicate()}
          </button>
          <button
            type="button"
            class="btn btn--small"
            disabled={props.busy || props.first}
            onClick={() => props.onShift(-1)}
          >
            {m.scene_move_up()}
          </button>
          <button
            type="button"
            class="btn btn--small"
            disabled={props.busy || props.last}
            onClick={() => props.onShift(1)}
          >
            {m.scene_move_down()}
          </button>
          {/* No confirmation: the undo button right below brings it back whole. */}
          <button
            type="button"
            class="btn btn--small btn--danger"
            disabled={props.busy}
            onClick={() => props.onDelete()}
          >
            {m.document_delete()}
          </button>
          {/* biome-ignore lint/a11y/noStaticElementInteractions: a shortcut of the fields inside */}
          <div
            class="scene-row__grid"
            onKeyDown={(event) => {
              if (!isUndoKey(event)) return;
              event.preventDefault();
              props.onUndoGrid();
            }}
          >
            <label>
              {m.scene_grid_color()}
              <input
                type="color"
                value={props.scene.grid.color}
                onChange={(event) =>
                  void props.onUpdate({
                    grid: { ...props.scene.grid, color: event.currentTarget.value },
                  })
                }
              />
            </label>
            <label>
              {m.scene_grid_opacity()}
              <input
                type="range"
                min="0"
                max="100"
                step="5"
                value={props.scene.grid.opacity}
                onChange={(event) =>
                  void props.onUpdate({
                    grid: { ...props.scene.grid, opacity: event.currentTarget.valueAsNumber },
                  })
                }
              />
            </label>
          </div>
          <Show when={renaming()}>
            <form
              class="scenes-panel__create"
              onSubmit={(event) => {
                event.preventDefault();
                void rename(event.currentTarget);
              }}
            >
              <input
                name="name"
                class="scenes-panel__name"
                type="text"
                required
                maxlength={NAME_MAX}
                autocomplete="off"
                aria-label={m.scene_name()}
                ref={initialValue(props.scene.name)}
              />
              <button type="submit" class="btn btn--small btn--primary" disabled={props.busy}>
                {m.document_save()}
              </button>
            </form>
          </Show>
        </div>
      </Show>
    </li>
  );
}
