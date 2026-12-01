export interface DragState {
  enabled: boolean;
  over: "before" | "after" | null;
  dragging: boolean;
  onstart: (event: DragEvent) => void;
  onover: (event: DragEvent) => void;
  ondrop: (event: DragEvent) => void;
  onend: () => void;
  onmove: (direction: -1 | 1) => void;
}
