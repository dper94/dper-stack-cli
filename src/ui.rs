//! Preguntas, mensajes y resultados. La pantalla principal está en `home`.
//!
//! El menú, las preguntas y los errores van a la salida de error; las listas y los
//! resultados, a la salida estándar.

use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, IsTerminal, Write};
use std::num::NonZeroUsize;

use inquire::list_option::ListOption;
use inquire::ui::{RenderConfig, Styled};
use inquire::validator::Validation;
use inquire::{InquireError, MultiSelect, Select};

use crate::cli::{SkillSelection, UsageError};
use crate::github::GhError;
use crate::install::{Outcome, Report};
use crate::origin::{self, Catalog, OriginError, SkillName, UnknownSkills};
use crate::project::{
    Action, Destination, NotInstalled, Plan, ProjectError, ProjectRoot, SkillTarget, Step, Tool,
    ToolSet,
};
use crate::update::{self, UpdateError, Version};

const USAGE: &str = "\
Uso:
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
";

pub const MOVE_HELP: &str = "↑↓ mover · Enter elegir · Esc cancelar";
const MARK_HELP: &str = "↑↓ mover · Espacio marcar · → todas · ← ninguna · Enter continuar";

/// Señala las skills que todavía no están en el proyecto.
const NEW: &str = " (nueva)";
const MARK_ONE_SKILL: &str = "Marca al menos una skill";

pub enum AppError {
    Usage(UsageError),
    UnknownSkills(UnknownSkills),
    NotInstalled(NotInstalled),
    Origin(OriginError),
    Project(ProjectError),
    Update(UpdateError),
    MenuNeedsTerminal,
    NeedsConfirmation,
    CurrentFolder(io::Error),
    Signals(io::Error),
    Prompt(InquireError),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Operation {
    Install,
    Update,
    Remove,
}

/// Motivo por el que el recorrido termina antes de cambiar nada.
pub enum Stop {
    Cancelled,
    Failed(AppError),
}

impl From<AppError> for Stop {
    fn from(error: AppError) -> Self {
        Stop::Failed(error)
    }
}

impl From<InquireError> for Stop {
    fn from(error: InquireError) -> Self {
        match error {
            InquireError::OperationCanceled | InquireError::OperationInterrupted => Stop::Cancelled,
            other => Stop::Failed(AppError::Prompt(other)),
        }
    }
}

struct ToolOption(Tool);

impl fmt::Display for ToolOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(tool) = self;
        write!(f, "{:<12} {}", tool.id(), tool.destination().folder())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ConflictChoice {
    Replace,
    KeepMine,
}

impl fmt::Display for ConflictChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConflictChoice::Replace => "Reemplazar",
            ConflictChoice::KeepMine => "Conservar las mías",
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Confirmation {
    Proceed(Operation),
    Cancel,
}

impl fmt::Display for Confirmation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Confirmation::Proceed(Operation::Install) => "Instalar",
            Confirmation::Proceed(Operation::Update) => "Actualizar",
            Confirmation::Proceed(Operation::Remove) => "Eliminar",
            Confirmation::Cancel => "Cancelar",
        })
    }
}

pub fn is_interactive() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

pub fn choose_skills(catalog: &Catalog) -> Result<SkillSelection, Stop> {
    let names = catalog.names().collect();
    let chosen = choose_names("¿Qué skills quieres instalar?", names, &[])?;
    Ok(named(chosen))
}

pub fn choose_to_update(plan: &Plan<'_>) -> Result<BTreeSet<SkillName>, Stop> {
    let created: BTreeSet<&SkillName> = plan
        .steps()
        .iter()
        .filter(|step| step.action == Action::Create)
        .map(|step| &step.skill.name)
        .collect();
    let options: Vec<UpdateOption> = plan
        .skills()
        .into_iter()
        .map(|name| UpdateOption {
            name,
            is_new: created.contains(name),
        })
        .collect();
    let all: Vec<usize> = (0..options.len()).collect();
    let chosen = choose_names("¿Qué skills quieres actualizar?", options, &all)?;
    Ok(chosen.iter().map(|option| option.name.clone()).collect())
}

struct UpdateOption<'a> {
    name: &'a SkillName,
    is_new: bool,
}

impl fmt::Display for UpdateOption<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.name, if self.is_new { NEW } else { "" })
    }
}

pub fn choose_to_remove(installed: &[SkillTarget<'_>]) -> Result<SkillSelection, Stop> {
    let names = installed.iter().map(|i| &i.skill.name).collect();
    let chosen = choose_names("¿Qué skills quieres eliminar?", names, &[])?;
    Ok(named(chosen))
}

/// `marked` son las posiciones marcadas de entrada.
fn choose_names<T: fmt::Display>(
    question: &str,
    names: Vec<T>,
    marked: &[usize],
) -> Result<Vec<T>, Stop> {
    let answered = answered(question);
    Ok(MultiSelect::new("", names)
        .without_filtering()
        .with_default(marked)
        .with_page_size(page_size(question))
        .with_help_message(MARK_HELP)
        .with_validator(|marked: &[ListOption<&T>]| Ok(require_some(marked.len(), MARK_ONE_SKILL)))
        .with_render_config(render_config(question, &answered))
        .prompt()?)
}

/// Opciones que caben a la vez. Si la pregunta ocupara más que la terminal, `inquire` perdería la
/// posición al redibujarla y mezclaría las filas.
fn page_size(question: &str) -> usize {
    const MAX: usize = 15;
    let Ok((columns, rows)) = crossterm::terminal::size() else {
        return MAX;
    };
    let lines = |text: &str| (text.chars().count() + 3).div_ceil(usize::from(columns).max(1));
    // También puede aparecer una línea que pide marcar alguna opción.
    let others = lines(question) + lines(MARK_HELP) + lines(MARK_ONE_SKILL);
    usize::from(rows).saturating_sub(others).clamp(1, MAX)
}

fn named(names: Vec<&SkillName>) -> SkillSelection {
    SkillSelection::Named(names.iter().map(|name| name.as_str().to_owned()).collect())
}

pub fn choose_tools() -> Result<ToolSet, Stop> {
    let question = "¿Para qué herramientas?";
    let answered = answered(question);
    let options = Tool::ALL.into_iter().map(ToolOption).collect();
    let chosen = MultiSelect::new("", options)
        .without_filtering()
        .with_page_size(page_size(question))
        .with_help_message(MARK_HELP)
        .with_validator(|marked: &[ListOption<&ToolOption>]| {
            Ok(require_some(marked.len(), "Marca al menos una herramienta"))
        })
        .with_formatter(&|marked| {
            let ids: Vec<&str> = marked.iter().map(|option| option.value.0.id()).collect();
            ids.join(", ")
        })
        .with_render_config(render_config(question, &answered))
        .prompt()?;
    // La validación ya impide una selección vacía.
    ToolSet::new(chosen.into_iter().map(|ToolOption(tool)| tool)).ok_or(Stop::Cancelled)
}

/// `true` para reemplazar las skills en conflicto, `false` para conservarlas.
pub fn confirm_replacement(plan: &Plan<'_>) -> Result<bool, Stop> {
    show_conflicts(plan);
    let options = vec![ConflictChoice::Replace, ConflictChoice::KeepMine];
    let question = "¿Qué hago con ellas?";
    let answered = answered(question);
    let choice = Select::new("", options)
        .without_filtering()
        .with_help_message(MOVE_HELP)
        .with_render_config(render_config(question, &answered))
        .prompt()?;
    Ok(choice == ConflictChoice::Replace)
}

/// Pide permiso para aplicar un plan ya mostrado. Rechazarlo cancela el recorrido.
pub fn confirm(operation: Operation) -> Result<(), Stop> {
    let proceed = Confirmation::Proceed(operation);
    let (question, options) = match operation {
        Operation::Install => ("¿Las instalo?", vec![proceed, Confirmation::Cancel]),
        Operation::Update => ("¿Las actualizo?", vec![proceed, Confirmation::Cancel]),
        // Un Enter de más no debe borrar nada.
        Operation::Remove => ("¿Las elimino?", vec![Confirmation::Cancel, proceed]),
    };
    let answered = answered(question);
    let choice = Select::new("", options)
        .without_filtering()
        .with_help_message(MOVE_HELP)
        .with_render_config(render_config(question, &answered))
        .prompt()?;
    match choice {
        Confirmation::Proceed(_) => Ok(()),
        Confirmation::Cancel => Err(Stop::Cancelled),
    }
}

fn require_some(marked: usize, message: &str) -> Validation {
    if marked == 0 {
        Validation::Invalid(message.into())
    } else {
        Validation::Valid
    }
}

/// `inquire` antepone un símbolo a cada pregunta. Para no mostrar ninguno, la propia pregunta ocupa
/// su lugar y el texto que recibe `inquire` queda vacío.
fn render_config<'a>(question: &'a str, answered: &'a str) -> RenderConfig<'a> {
    let base = if colors_enabled() {
        RenderConfig::default_colored()
    } else {
        RenderConfig::empty()
    };
    base.with_prompt_prefix(Styled::new(question))
        .with_answered_prompt_prefix(Styled::new(answered))
        .with_canceled_prompt_indicator(Styled::new("<cancelado>"))
}

/// Cómo queda una pregunta en la pantalla después de responderla.
fn answered(question: &str) -> String {
    format!("> {question}")
}

/// `false` si el usuario pidió una salida sin color con `NO_COLOR`.
pub fn colors_enabled() -> bool {
    std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
}

/// Los avisos son para personas: sin terminal, ni se consultan ni se muestran.
pub fn can_notify() -> bool {
    io::stderr().is_terminal()
}

pub fn show_version() {
    print(&format!("dper-stack {}\n", Version::installed()));
}

pub fn describe_newer(version: Version) -> String {
    let installed = Version::installed();
    format!("Hay una versión nueva: {version} (tienes la {installed})")
}

pub fn show_update_notice(version: Version) {
    eprintln!("\n{}. Usa «dper-stack update».", describe_newer(version));
}

pub fn show_outdated_notice(count: NonZeroUsize) {
    let skills = if count.get() == 1 {
        "1 skill nueva o distinta".to_owned()
    } else {
        format!("{count} skills nuevas o distintas")
    };
    eprintln!("\nHay {skills}. Usa «dper-stack update --skills».");
}

pub fn show_skills_up_to_date() {
    print("Las skills ya están al día. No se ha cambiado nada.\n");
}

pub fn show_nothing_installed() {
    print("Este proyecto no tiene ninguna skill de dper-stack. No se ha cambiado nada.\n");
}

pub fn show_checking_version() {
    eprintln!("Buscando la última versión de dper-stack...");
}

pub fn show_downloading_version(version: Version) {
    eprintln!("Descargando dper-stack {version}...");
}

pub fn show_up_to_date() {
    let installed = Version::installed();
    print(&format!(
        "No hay ninguna versión más nueva que la tuya ({installed}).\n"
    ));
}

pub fn show_updated(version: Version) {
    let installed = Version::installed();
    print(&format!(
        "dper-stack se ha actualizado de la {installed} a la {version}.\nVuelve a abrirlo para usar la versión nueva.\n"
    ));
}

pub fn show_usage() {
    print(USAGE);
}

pub fn show_names(catalog: &Catalog) {
    let names: String = catalog.names().map(|name| format!("{name}\n")).collect();
    print(&names);
}

pub fn show_downloading() {
    eprintln!("Descargando las skills de {}...", origin::REPOSITORY);
}

pub fn show_project(root: &ProjectRoot) {
    print(&format!("Proyecto: {}\n", root.path().display()));
}

pub fn show_cancelled() {
    eprintln!("Cancelado. No se ha cambiado nada.");
}

pub fn show_conflicts(plan: &Plan<'_>) {
    eprintln!("Estas skills ya existen en el proyecto y son distintas a las del repositorio:");
    for step in plan.conflicts() {
        eprintln!("  {}{}", describe_location(step), describe_loss(step));
    }
}

fn describe_location(step: &Step<'_>) -> String {
    let location = step.destination.location(&step.skill.name);
    location.display().to_string()
}

/// Qué pasa con lo que haya escrito el usuario en el `AGENTS.md` que se reemplaza.
fn describe_loss(step: &Step<'_>) -> &'static str {
    match step.destination {
        Destination::AgentsFile if step.replaces_foreign => {
            " (no viene de dper-stack: se perderá entero)"
        }
        Destination::AgentsFile => " (se conserva la descripción del proyecto)",
        _ => "",
    }
}

/// Lista lo que cambiaría un plan de actualización o eliminación.
pub fn show_affected(plan: &Plan<'_>, operation: Operation) {
    eprintln!(
        "{}",
        match operation {
            Operation::Install => "Se instalarán estas skills:",
            Operation::Update =>
                "Se actualizarán estas skills. Se perderán los cambios que hayas hecho en ellas:",
            Operation::Remove => "Se eliminarán estas skills del proyecto:",
        }
    );
    for step in plan.steps() {
        let warning = match step.action {
            Action::Remove { differs: true } => " (distinta: puede tener cambios tuyos)",
            Action::Create => NEW,
            Action::Replace => describe_loss(step),
            _ => "",
        };
        eprintln!("  {}{warning}", describe_location(step));
    }
}

pub fn show_report(report: &Report, operation: Operation) {
    let (name, replaced, not_attempted) = match operation {
        Operation::Install => ("La instalación", "reemplazada", "no instalada"),
        Operation::Update => ("La actualización", "actualizada", "pendiente"),
        Operation::Remove => ("La eliminación", "reemplazada", "pendiente"),
    };
    let mut text = String::new();
    let mut current = None;
    for result in &report.results {
        let folder = result.destination.folder();
        if current != Some(folder) {
            current = Some(folder);
            let title = if folder.is_empty() {
                "Raíz del proyecto"
            } else {
                folder
            };
            text.push_str(&format!("\n{title}\n"));
        }
        let (label, reason) = match &result.outcome {
            Outcome::Created => ("nueva", None),
            Outcome::Replaced => (replaced, None),
            Outcome::Removed => ("eliminada", None),
            Outcome::Unchanged => ("sin cambios", None),
            Outcome::Skipped => ("omitida", None),
            Outcome::Failed { cause } => ("fallida", Some(describe(cause))),
            Outcome::NotAttempted => (not_attempted, None),
        };
        let reason = reason.map(|r| format!(": {r}")).unwrap_or_default();
        let name = result.destination.entry_name(&result.skill);
        text.push_str(&format!("  {label:<13} {name}{reason}\n"));
    }
    print(&text);

    for path in &report.leftovers {
        eprintln!(
            "Aviso: no se pudo borrar la carpeta temporal {}. Puedes borrarla a mano.",
            path.display()
        );
    }
    if report.is_success() {
        print("\nListo.\n");
    } else {
        eprintln!(
            "\n{name} no se completó. Las skills con «fallida» o «{not_attempted}» siguen como estaban."
        );
    }
}

pub fn show_error(error: &AppError) {
    eprintln!("Error: {}", explain(error));
}

fn explain(error: &AppError) -> String {
    match error {
        AppError::Usage(error) => explain_usage(error),
        AppError::UnknownSkills(UnknownSkills { unknown, available }) => {
            let available: Vec<&str> = available.iter().map(SkillName::as_str).collect();
            format!(
                "no existen estas skills: {}.\nDisponibles: {}.",
                unknown.join(", "),
                available.join(", ")
            )
        }
        AppError::NotInstalled(NotInstalled { names, installed }) => {
            let installed: Vec<&str> = installed.iter().map(SkillName::as_str).collect();
            let installed = if installed.is_empty() {
                "ninguna".to_owned()
            } else {
                installed.join(", ")
            };
            format!(
                "estas skills no son de dper-stack o no están en el proyecto: {}.\nPuedes elegir: {installed}. No se ha cambiado nada.",
                names.join(", ")
            )
        }
        AppError::Origin(error) => explain_origin(error),
        AppError::Project(ProjectError::UnsafePath { path }) => format!(
            "{} debe ser una carpeta normal, pero es un enlace o un archivo. No se ha cambiado nada.",
            path.display()
        ),
        AppError::Project(ProjectError::UnsafeFile { path }) => format!(
            "{} debe ser un archivo normal, pero es un enlace o una carpeta. No se ha cambiado nada.",
            path.display()
        ),
        AppError::Project(ProjectError::Unreadable { path, source }) => format!(
            "no se puede leer {}: {}. No se ha cambiado nada.",
            path.display(),
            describe(source)
        ),
        AppError::Update(error) => explain_update(error),
        AppError::MenuNeedsTerminal => {
            "el menú necesita una terminal interactiva. Usa «dper-stack install».".to_owned()
        }
        AppError::NeedsConfirmation => {
            "no se ha cambiado nada. Usa --yes para continuar sin preguntar.".to_owned()
        }
        AppError::CurrentFolder(source) => {
            format!(
                "no se puede acceder a la carpeta actual: {}.",
                describe(source)
            )
        }
        AppError::Signals(source) => format!(
            "no se puede preparar la cancelación con Ctrl+C: {}.",
            describe(source)
        ),
        AppError::Prompt(source) => format!("no se puede mostrar el menú: {source}."),
    }
}

fn explain_usage(error: &UsageError) -> String {
    let problem = match error {
        UsageError::UnknownCommand(name) => format!("el comando «{name}» no existe."),
        UsageError::UnknownOption(name) => format!("la opción «{name}» no existe."),
        UsageError::UnexpectedArgument(value) => format!("sobra el argumento «{value}»."),
        UsageError::UnexpectedValue(option) => format!("la opción «{option}» no admite un valor."),
        UsageError::MissingSelection => {
            "indica los nombres de las skills, o usa --all para elegirlas todas.".to_owned()
        }
        UsageError::NamesWithAll => {
            "usa --all o nombres de skills, pero no ambos a la vez.".to_owned()
        }
        UsageError::MissingSkillsOption => {
            "falta --skills para actualizar las skills. Sin esa opción, update actualiza el programa."
                .to_owned()
        }
        UsageError::MissingTools => format!(
            "indica al menos una herramienta en --tools. Valores válidos: {}.",
            valid_tools()
        ),
        UsageError::UnknownTools(unknown) => format!(
            "no existen estas herramientas: {}. Valores válidos: {}.",
            unknown.join(", "),
            valid_tools()
        ),
    };
    format!("{problem}\n\n{}", USAGE.trim_end())
}

fn explain_origin(error: &OriginError) -> String {
    let repository = origin::REPOSITORY;
    let problem = format!("no se pudieron descargar las skills de {repository}");
    match error {
        OriginError::Github(error) => explain_github(error, repository, &problem),
        OriginError::DownloadFailed { detail } => explain_connection(&problem, detail),
        OriginError::UnsupportedContent { path } => format!(
            "{repository} contiene un enlace o una ruta que no se puede instalar: {}.",
            path.display()
        ),
        OriginError::NoSkills => format!("no hay ninguna skill en {repository}."),
    }
}

fn explain_update(error: &UpdateError) -> String {
    let repository = update::REPOSITORY;
    let problem = match error {
        UpdateError::Github(error) => {
            let problem = format!("no se pudo obtener la última versión de {repository}");
            explain_github(error, repository, &problem)
        }
        UpdateError::NoReleases => {
            format!("todavía no hay ninguna versión publicada en {repository}.")
        }
        UpdateError::IncompleteRelease { version } => format!(
            "la versión {version} está incompleta en {repository}: falta el programa o su suma de comprobación."
        ),
        UpdateError::UnreadableRelease { detail } => {
            format!("no se reconoce la última versión de {repository}: «{detail}».")
        }
        UpdateError::CorruptDownload => {
            "la descarga no es válida: no coincide con su suma de comprobación. Vuelve a intentarlo."
                .to_owned()
        }
        UpdateError::CannotReplace { path, source } => format!(
            "no se puede reemplazar {}: {}.",
            path.display(),
            describe(source)
        ),
    };
    format!(
        "{problem}\nSigues teniendo la versión {}.",
        Version::installed()
    )
}

fn explain_github(error: &GhError, repository: &str, problem: &str) -> String {
    match error {
        GhError::Missing => {
            "hace falta GitHub CLI (gh). Instálalo desde https://cli.github.com y vuelve a intentarlo."
                .to_owned()
        }
        GhError::NotLoggedIn => {
            "GitHub CLI no tiene una sesión válida. Ejecuta «gh auth login» y vuelve a intentarlo."
                .to_owned()
        }
        GhError::Forbidden { detail } | GhError::NotFound { detail } => format!(
            "tu cuenta de GitHub no puede acceder a {repository}. Revisa con «gh auth status» que sea la cuenta correcta.\nDetalle: {detail}"
        ),
        GhError::Failed { detail } => explain_connection(problem, detail),
    }
}

fn explain_connection(problem: &str, detail: &str) -> String {
    format!("{problem}. Revisa tu conexión y vuelve a intentarlo.\nDetalle: {detail}")
}

fn valid_tools() -> String {
    Tool::ALL.map(Tool::id).join(", ")
}

fn describe(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "permiso denegado".to_owned(),
        io::ErrorKind::StorageFull => "no queda espacio en el disco".to_owned(),
        io::ErrorKind::ReadOnlyFilesystem => "el disco es de solo lectura".to_owned(),
        io::ErrorKind::NotFound => "no existe".to_owned(),
        io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported => {
            "el sistema de archivos no admite el reemplazo seguro".to_owned()
        }
        _ => format!("error del sistema ({error})"),
    }
}

/// Como `print!`, pero sin fallar si quien lee la salida ya la cerró (por ejemplo, `head`).
fn print(text: &str) {
    let mut stdout = io::stdout().lock();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.flush();
}
