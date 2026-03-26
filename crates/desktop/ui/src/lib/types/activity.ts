export interface EngineActivity {
  id: string;
  focus_id: string;
  kind: string;
  message: string;
  detail: Record<string, unknown>;
  cycle_id: number | null;
  created_at: string; // ISO timestamp
}
