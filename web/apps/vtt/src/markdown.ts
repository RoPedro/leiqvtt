// Markdown for documents: CommonMark plus tables (docs/TODO.md §8). Raw HTML is escaped,
// never rendered, and markdown-it refuses `javascript:` and similar links. Images inside
// the text are off: they would load from other sites and leak players' IPs (§8).

import MarkdownIt from "markdown-it";

const md = new MarkdownIt({ html: false, linkify: false, typographer: false });
md.disable("image");

// Links open in a new tab and don't tell the other site where they came from.
const defaultLinkOpen =
  md.renderer.rules.link_open ??
  ((tokens, index, options, _env, self) => self.renderToken(tokens, index, options));
md.renderer.rules.link_open = (tokens, index, options, env, self) => {
  const token = tokens[index];
  token?.attrSet("target", "_blank");
  token?.attrSet("rel", "noopener noreferrer");
  return defaultLinkOpen(tokens, index, options, env, self);
};

/** Safe HTML for `innerHTML`. */
export function renderMarkdown(text: string): string {
  return md.render(text);
}
