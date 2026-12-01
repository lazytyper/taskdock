import type { Block, Inline } from "./types";

export function inlineText(inlines: Inline[]): string {
  return inlines
    .map((node) => {
      switch (node.type) {
        case "text":
        case "code":
          return node.text;
        case "br":
          return " ";
        default:
          return inlineText(node.children);
      }
    })
    .join("");
}

/** Klartext eines Blocks (z. B. als Beschriftung für Checkboxen). */
export function blocksText(blocks: Block[]): string {
  return blocks
    .map((block) => {
      switch (block.type) {
        case "heading":
        case "paragraph":
          return inlineText(block.children);
        case "code":
          return block.text;
        case "quote":
          return blocksText(block.children);
        case "list":
          return block.items.map((item) => blocksText(item.children)).join(" ");
        case "hr":
          return "";
      }
    })
    .join(" ")
    .trim();
}
