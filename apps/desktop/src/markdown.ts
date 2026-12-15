import { createElement as h, Fragment, type ReactNode } from "react";
import { marked, type MarkedToken, type Token, type Tokens } from "marked";

// Allow only known elements. No raw HTML, link navigation, or remote images.
function render(tokens: Token[], depth = 0): ReactNode {
  if (depth > 60) return tokens.map((t) => t.raw).join("");
  const children = (list: Token[]) => render(list, depth + 1);
  const cells = (row: Tokens.TableCell[]) =>
    row.map((cell, i) =>
      h(
        cell.header ? "th" : "td",
        { key: i, className: cell.align ?? undefined },
        children(cell.tokens),
      ),
    );
  return tokens.map((token, key) => {
    const t = token as MarkedToken;
    switch (t.type) {
      case "space":
      case "def":
        return null;
      case "br":
      case "hr":
        return h(t.type, { key });
      case "paragraph":
        return h("p", { key }, children(t.tokens));
      case "heading":
        return h(`h${t.depth}`, { key }, children(t.tokens));
      case "blockquote":
      case "strong":
      case "em":
      case "del":
        return h(t.type, { key }, children(t.tokens));
      case "text":
        return t.tokens ? h(Fragment, { key }, children(t.tokens)) : t.text;
      case "escape":
      case "html":
        return t.text;
      case "code":
        return h("pre", { key }, h("code", null, t.text));
      case "codespan":
        return h("code", { key }, t.text);
      case "image":
        return h(
          "span",
          { key, className: "image-alt" },
          `〔图片：${t.text || "未加载"}〕`,
        );
      case "link":
        return h(
          "span",
          { key, className: "link", title: t.href },
          children(t.tokens),
        );
      case "list":
        return h(
          t.ordered ? "ol" : "ul",
          { key, start: t.start || undefined },
          children(t.items),
        );
      case "list_item":
        return h(
          "li",
          { key },
          t.task &&
            h("input", {
              type: "checkbox",
              checked: !!t.checked,
              disabled: true,
            }),
          children(t.tokens),
        );
      case "table":
        return h(
          "div",
          { key, className: "table-wrap" },
          h(
            "table",
            null,
            h("thead", null, h("tr", null, cells(t.header))),
            h(
              "tbody",
              null,
              t.rows.map((row, i) => h("tr", { key: i }, cells(row))),
            ),
          ),
        );
      default:
        return token.raw;
    }
  });
}
export function preview(markdown: string): ReactNode {
  try {
    return render(marked.lexer(markdown, { gfm: true, breaks: true }));
  } catch {
    return h("pre", null, markdown);
  }
}
