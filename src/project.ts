export const TOOLS = ["claude", "codex", "antigravity", "opencode"] as const;

export type Tool = (typeof TOOLS)[number];

export type ToolSet = readonly [Tool, ...Tool[]];

export function isTool(id: string): id is Tool {
  return TOOLS.some((tool) => tool === id);
}
