/**
 * ARIA states need the strings "true"/"false": in Solid 2 an attribute set to `false`
 * is removed entirely, which for `aria-expanded` etc. means "unknown", not "false".
 */
export function ariaBool(value: boolean): "true" | "false" {
  return value ? "true" : "false";
}
