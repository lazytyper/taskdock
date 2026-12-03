import type { ItemType, LinkCategory, TokenKind } from "../bindings";
import { m } from "./paraglide/messages.js";

export function itemTypeLabel(type: ItemType): string {
  switch (type) {
    case "task":
      return m.item_type_task();
    case "event":
      return m.item_type_event();
    case "note":
      return m.item_type_note();
    case "link":
      return m.item_type_link();
  }
}

export function linkCategoryLabel(category: LinkCategory): string {
  switch (category) {
    case "youtube_video":
      return m.links_cat_youtube_video();
    case "social_post":
      return m.links_cat_social_post();
    case "song":
      return m.links_cat_song();
    case "webpage":
      return m.links_cat_webpage();
    case "article":
      return m.links_cat_article();
    case "other":
      return m.links_cat_other();
  }
}

export function tokenKindLabel(kind: TokenKind): string {
  switch (kind) {
    case "mode_prefix":
      return m.token_mode_prefix();
    case "tag":
      return m.token_tag();
    case "category":
      return m.token_category();
    case "priority":
      return m.token_priority();
    case "reminder":
      return m.token_reminder();
    case "date":
      return m.token_date();
    case "time":
      return m.token_time();
    case "time_range":
      return m.token_time_range();
    case "recurrence":
      return m.token_recurrence();
    case "url":
      return m.token_url();
  }
}

export function priorityLabel(priority: number): string {
  switch (priority) {
    case 1:
      return m.priority_low();
    case 2:
      return m.priority_medium();
    case 3:
      return m.priority_high();
    default:
      return m.priority_none();
  }
}
