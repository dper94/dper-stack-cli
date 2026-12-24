import { namedSkills, type SkillSelection } from "./cli.ts";
import { Cancelled } from "./failure.ts";
import { NEW_MARK } from "./messages.ts";
import { compareText } from "./ordering.ts";
import { skillNames, type Catalog } from "./origin.ts";
import {
  TOOLS,
  skillsFolder,
  toolDestination,
  type Plan,
  type SkillTarget,
  type ToolSet,
} from "./project.ts";
import { chooseMany, chooseOne, type ListOption } from "./terminal/lists.ts";

const MARK_ONE_SKILL = "Marca al menos una skill";

export async function chooseSkills(catalog: Catalog): Promise<SkillSelection> {
  return await chooseNames("¿Qué skills quieres instalar?", skillNames(catalog));
}

export async function chooseToRemove(installed: readonly SkillTarget[]): Promise<SkillSelection> {
  const names = installed.map(({ skill }) => skill.name);
  return await chooseNames("¿Qué skills quieres eliminar?", names);
}

export async function chooseToUpdate(plan: Plan): Promise<Plan> {
  const names = [...new Set(plan.map(({ skill }) => skill.name))].sort(compareText);
  const created = new Set(
    plan.filter(({ action }) => action.kind === "create").map(({ skill }) => skill.name),
  );
  const chosen = await chooseMany(
    "¿Qué skills quieres actualizar?",
    names.map((name) => ({ value: name, label: created.has(name) ? `${name}${NEW_MARK}` : name })),
    { marked: true, emptyMessage: MARK_ONE_SKILL },
  );
  return plan.filter(({ skill }) => chosen.includes(skill.name));
}

export async function chooseTools(): Promise<ToolSet> {
  const [first, ...rest] = await chooseMany(
    "¿Para qué herramientas?",
    TOOLS.map((tool) => ({
      value: tool,
      label: `${tool.padEnd(12)} ${skillsFolder(toolDestination(tool))}`,
    })),
    {
      marked: false,
      emptyMessage: "Marca al menos una herramienta",
      summary: (tools) => tools.join(", "),
    },
  );
  if (first === undefined) throw new Cancelled();
  return [first, ...rest];
}

export async function confirmReplacement(): Promise<boolean> {
  return await chooseOne("¿Qué hago con ellas?", [
    { value: true, label: "Reemplazar" },
    { value: false, label: "Conservar las mías" },
  ]);
}

export async function confirmOperation(operation: "update" | "remove"): Promise<void> {
  const cancel: ListOption<boolean> = { value: false, label: "Cancelar" };
  const proceeds =
    operation === "update"
      ? await chooseOne("¿Las actualizo?", [{ value: true, label: "Actualizar" }, cancel])
      : await chooseOne("¿Las elimino?", [cancel, { value: true, label: "Eliminar" }]);
  if (!proceeds) throw new Cancelled();
}

async function chooseNames(question: string, names: readonly string[]): Promise<SkillSelection> {
  const options = names.map((name) => ({ value: name, label: name }));
  const settings = { marked: false, emptyMessage: MARK_ONE_SKILL };
  return namedSkills(await chooseMany(question, options, settings));
}
