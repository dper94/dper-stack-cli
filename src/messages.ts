import type { UsageProblem } from "./cli.ts";
import type { OriginProblem, Problem, ProjectProblem, UpdateProblem } from "./failure.ts";
import type { GithubProblem } from "./github.ts";
import type { Outcome, Report } from "./install.ts";
import { SKILLS_REPOSITORY } from "./origin.ts";
import { TOOLS, conflicts, skillsFolder, stepLocation, type Plan, type Step } from "./project.ts";
import { CLI_REPOSITORY, formatVersion, installedVersion, type Version } from "./update.ts";

export const USAGE = `Uso:
  dper-stack                          Abre el menú
  dper-stack list                     Muestra las skills disponibles
  dper-stack install --all            Instala todas las skills
  dper-stack install <skill>...       Instala solo las skills indicadas
  dper-stack update --skills          Añade las skills nuevas y actualiza las distintas
  dper-stack update --skills <skill>...
                                      Actualiza solo las skills indicadas
  dper-stack remove --all             Elimina del proyecto todas las skills de dper-stack
  dper-stack remove <skill>...        Elimina solo las skills indicadas
  dper-stack update                   Actualiza dper-stack a la última versión
  dper-stack --version                Muestra la versión instalada

Opciones de install:
  --tools <lista>   Herramientas separadas por comas (por defecto, todas):
                    claude, codex, antigravity, opencode
  --yes             Reemplaza sin preguntar las skills que sean distintas

Opciones de update --skills y remove:
  --yes             No pide confirmación
`;

export const VERSION = `dper-stack ${formatVersion(installedVersion)}\n`;

export const DOWNLOADING_SKILLS = `Descargando las skills de ${SKILLS_REPOSITORY}...\n`;

export const CHECKING_VERSION = "Buscando la última versión de dper-stack...\n";

export const UP_TO_DATE = `No hay ninguna versión más nueva que la tuya (${formatVersion(installedVersion)}).\n`;

export function describeNewer(version: Version): string {
  return `Hay una versión nueva: ${formatVersion(version)} (tienes la ${formatVersion(installedVersion)})`;
}

export function describeUpdateNotice(version: Version): string {
  return `\n${describeNewer(version)}. Usa «dper-stack update».\n`;
}

export function describeOutdatedNotice(count: number): string {
  const skills =
    count === 1 ? "1 skill nueva o distinta" : `${String(count)} skills nuevas o distintas`;
  return `\nHay ${skills}. Usa «dper-stack update --skills».\n`;
}

export function describeDownload(version: Version): string {
  return `Descargando dper-stack ${formatVersion(version)}...\n`;
}

export function describeUpdated(version: Version): string {
  return `dper-stack se ha actualizado de la ${formatVersion(installedVersion)} a la ${formatVersion(version)}.\nVuelve a abrirlo para usar la versión nueva.\n`;
}

export const CANCELLED = "Cancelado. No se ha cambiado nada.\n";

export const MOVE_HELP = "↑↓ mover · Enter elegir · Esc cancelar";

export const MARK_HELP = "↑↓ mover · Espacio marcar · → todas · ← ninguna · Enter continuar";

export const NEW_MARK = " (nueva)";

export const NOTHING_INSTALLED =
  "Este proyecto no tiene ninguna skill de dper-stack. No se ha cambiado nada.\n";

export const SKILLS_UP_TO_DATE = "Las skills ya están al día. No se ha cambiado nada.\n";

export type Operation = "install" | "update" | "remove";

export function describeProject(root: string): string {
  return `Proyecto: ${root}\n`;
}

export function describeConflicts(plan: Plan): string {
  const lines = conflicts(plan).map((step) => `  ${stepLocation(step)}${describeLoss(step)}\n`);
  return `Estas skills ya existen en el proyecto y son distintas a las del repositorio:\n${lines.join("")}`;
}

const AFFECTED_TITLES = {
  install: "Se instalarán estas skills:",
  update: "Se actualizarán estas skills. Se perderán los cambios que hayas hecho en ellas:",
  remove: "Se eliminarán estas skills del proyecto:",
} as const;

export function describeAffected(plan: Plan, operation: Operation): string {
  const lines = plan.map((step) => `  ${stepLocation(step)}${describeEffect(step)}\n`);
  return `${AFFECTED_TITLES[operation]}\n${lines.join("")}`;
}

function describeEffect(step: Step): string {
  switch (step.action.kind) {
    case "create":
      return NEW_MARK;
    case "replace":
      return describeLoss(step);
    case "remove":
      return step.action.differs ? " (distinta: puede tener cambios tuyos)" : "";
    case "keep":
    case "skip":
      return "";
  }
}

function describeLoss({ destination, action }: Step): string {
  if (destination !== "agentsFile" || action.kind !== "replace") return "";
  return action.foreign
    ? " (no viene de dper-stack: se perderá entero)"
    : " (se conserva la descripción del proyecto)";
}

const REPORT_WORDS = {
  install: { name: "La instalación", replaced: "reemplazada", notAttempted: "no instalada" },
  update: { name: "La actualización", replaced: "actualizada", notAttempted: "pendiente" },
  remove: { name: "La eliminación", replaced: "reemplazada", notAttempted: "pendiente" },
} as const;

export function describeResults({ results }: Report, operation: Operation): string {
  let text = "";
  let current: string | undefined;
  for (const { destination, name, outcome } of results) {
    const folder = skillsFolder(destination);
    if (folder !== current) {
      current = folder;
      text += `\n${folder === "" ? "Raíz del proyecto" : folder}\n`;
    }
    const reason = outcome.kind === "failed" ? `: ${describeCause(outcome.cause)}` : "";
    text += `  ${outcomeLabel(outcome, operation).padEnd(13)} ${name}${reason}\n`;
  }
  return text;
}

export function describeLeftovers({ leftovers }: Report): string {
  return leftovers
    .map(
      (path) => `Aviso: no se pudo borrar la carpeta temporal ${path}. Puedes borrarla a mano.\n`,
    )
    .join("");
}

export const DONE = "\nListo.\n";

export function describeIncomplete(operation: Operation): string {
  const { name, notAttempted } = REPORT_WORDS[operation];
  return `\n${name} no se completó. Las skills con «fallida» o «${notAttempted}» siguen como estaban.\n`;
}

function outcomeLabel(outcome: Outcome, operation: Operation): string {
  switch (outcome.kind) {
    case "created":
      return "nueva";
    case "replaced":
      return REPORT_WORDS[operation].replaced;
    case "removed":
      return "eliminada";
    case "unchanged":
      return "sin cambios";
    case "skipped":
      return "omitida";
    case "failed":
      return "fallida";
    case "notAttempted":
      return REPORT_WORDS[operation].notAttempted;
  }
}

export function explain(problem: Problem): string {
  switch (problem.kind) {
    case "usage":
      return `${explainUsage(problem.problem)}\n\n${USAGE.trimEnd()}`;
    case "unknownSkills":
      return `no existen estas skills: ${problem.unknown.join(", ")}.\nDisponibles: ${problem.available.join(", ")}.`;
    case "notInstalled": {
      const installed = problem.installed.length === 0 ? "ninguna" : problem.installed.join(", ");
      return `estas skills no son de dper-stack o no están en el proyecto: ${problem.names.join(", ")}.\nPuedes elegir: ${installed}. No se ha cambiado nada.`;
    }
    case "origin":
      return explainOrigin(problem.problem);
    case "project":
      return `${explainProject(problem.problem)} No se ha cambiado nada.`;
    case "update":
      return `${explainUpdate(problem.problem)}\nSigues teniendo la versión ${formatVersion(installedVersion)}.`;
    case "menuNeedsTerminal":
      return "el menú necesita una terminal interactiva. Usa «dper-stack install».";
    case "needsConfirmation":
      return "no se ha cambiado nada. Usa --yes para continuar sin preguntar.";
    case "currentFolder":
      return `no se puede acceder a la carpeta actual: ${describeCause(problem.cause)}.`;
    case "terminalClosed":
      return "no se puede mostrar el menú: la terminal se ha cerrado.";
  }
}

export function explainUnexpected(error: unknown): string {
  const detail = error instanceof Error ? error.message : String(error);
  return `ha ocurrido un fallo inesperado.\nDetalle: ${detail}`;
}

export function describeCause(cause: unknown): string {
  const code = cause instanceof Error && "code" in cause ? cause.code : undefined;
  switch (code) {
    case "EACCES":
    case "EPERM":
      return "permiso denegado";
    case "ENOSPC":
      return "no queda espacio en el disco";
    case "EROFS":
      return "el disco es de solo lectura";
    case "ENOENT":
      return "no existe";
    case "EINVAL":
    case "ENOSYS":
    case "EOPNOTSUPP":
      return "el sistema de archivos no admite el reemplazo seguro";
    default:
      return `error del sistema (${cause instanceof Error ? cause.message : String(cause)})`;
  }
}

function explainUsage(problem: UsageProblem): string {
  const validTools = TOOLS.join(", ");
  switch (problem.kind) {
    case "unknownCommand":
      return `el comando «${problem.name}» no existe.`;
    case "unknownOption":
      return `la opción «${problem.option}» no existe.`;
    case "unexpectedArgument":
      return `sobra el argumento «${problem.value}».`;
    case "unexpectedValue":
      return `la opción «${problem.option}» no admite un valor.`;
    case "missingSelection":
      return "indica los nombres de las skills, o usa --all para elegirlas todas.";
    case "namesWithAll":
      return "usa --all o nombres de skills, pero no ambos a la vez.";
    case "missingSkillsOption":
      return "falta --skills para actualizar las skills. Sin esa opción, update actualiza el programa.";
    case "missingTools":
      return `indica al menos una herramienta en --tools. Valores válidos: ${validTools}.`;
    case "unknownTools":
      return `no existen estas herramientas: ${problem.ids.join(", ")}. Valores válidos: ${validTools}.`;
  }
}

function explainOrigin(problem: OriginProblem): string {
  const failed = `no se pudieron descargar las skills de ${SKILLS_REPOSITORY}`;
  switch (problem.kind) {
    case "github":
      return explainGithub(problem.problem, failed);
    case "damaged":
      return explainConnection(failed, problem.detail);
    case "unsupportedContent":
      return `${SKILLS_REPOSITORY} contiene un enlace o una ruta que no se puede instalar: ${problem.path}.`;
    case "noSkills":
      return `no hay ninguna skill en ${SKILLS_REPOSITORY}.`;
  }
}

function explainProject(problem: ProjectProblem): string {
  switch (problem.kind) {
    case "unsafeFolder":
      return `${problem.path} debe ser una carpeta normal, pero es un enlace o un archivo.`;
    case "unsafeFile":
      return `${problem.path} debe ser un archivo normal, pero es un enlace o una carpeta.`;
    case "unreadable":
      return `no se puede leer ${problem.path}: ${describeCause(problem.cause)}.`;
  }
}

function explainUpdate(problem: UpdateProblem): string {
  switch (problem.kind) {
    case "github":
      return explainGithub(
        problem.problem,
        `no se pudo obtener la última versión de ${CLI_REPOSITORY}`,
      );
    case "noReleases":
      return `todavía no hay ninguna versión publicada en ${CLI_REPOSITORY}.`;
    case "incompleteRelease":
      return `la versión ${formatVersion(problem.version)} está incompleta en ${CLI_REPOSITORY}: falta el programa o su suma de comprobación.`;
    case "unreadableRelease":
      return `no se reconoce la última versión de ${CLI_REPOSITORY}: «${problem.tag}».`;
    case "corruptDownload":
      return "la descarga no es válida: no coincide con su suma de comprobación. Vuelve a intentarlo.";
    case "cannotReplace":
      return `no se puede reemplazar ${problem.path}: ${describeCause(problem.cause)}.`;
  }
}

function explainGithub(problem: GithubProblem, failed: string): string {
  switch (problem.kind) {
    case "unreachable":
      return explainConnection(`${failed}: no se pudo conectar con GitHub`, problem.detail);
    case "rejected":
      return `${failed}: GitHub respondió con el código ${String(problem.status)}.`;
  }
}

function explainConnection(failed: string, detail: string): string {
  return `${failed}. Revisa tu conexión y vuelve a intentarlo.\nDetalle: ${detail}`;
}
