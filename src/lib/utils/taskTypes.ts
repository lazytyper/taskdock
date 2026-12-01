import type {
  RecurrenceDto_Serialize,
  RecurrenceInput_Deserialize,
  TaskReminderDto_Serialize,
  SubtaskDto_Serialize,
  TaskDetail_Serialize,
  TaskSummary_Serialize,
  UndoState_Serialize,
  UpsertTaskInput_Deserialize,
} from "../bindings";

// tauri-specta erzeugt je Struct eine Serialize- (Backend → UI) und eine Deserialize-Variante
// (UI → Backend, Option-Felder optional). Diese Aliase wählen die jeweils passende Richtung.
export type TaskSummary = TaskSummary_Serialize;
export type TaskDetail = TaskDetail_Serialize;
export type SubtaskDto = SubtaskDto_Serialize;
export type ReminderDto = TaskReminderDto_Serialize;
export type RecurrenceDto = RecurrenceDto_Serialize;
export type UndoState = UndoState_Serialize;
export type UpsertTaskInput = UpsertTaskInput_Deserialize;
export type RecurrenceInput = RecurrenceInput_Deserialize;
