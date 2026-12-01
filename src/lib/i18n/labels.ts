import type { ItemType, TokenKind } from "../bindings";
import { m } from "./paraglide/messages.js";

export function itemTypeLabel(type: ItemType): string {
  switch (type) {
    case "task":
      return m.item_type_task();
    case "event":
      return m.item_type_event();
    case "note":
      return m.item_type_note();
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
