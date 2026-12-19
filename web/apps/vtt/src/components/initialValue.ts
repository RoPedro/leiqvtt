/**
 * Sets a form field's starting text once, for fields the user edits freely (read back
 * with FormData on submit).
 *
 * Don't use `value={...}` for these: Solid 2 groups a field's `value` with the other
 * bindings of the same template and re-applies it whenever any of them updates (a
 * `busy` flag, say), which overwrites what the user typed with the starting text.
 */
export function initialValue(
  value: string,
): (field: HTMLInputElement | HTMLTextAreaElement) => void {
  return (field) => {
    field.value = value;
  };
}
