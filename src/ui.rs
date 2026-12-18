//! Preguntas, mensajes y resultados. La pantalla principal está en `home`.
//!
//! El menú, las preguntas y los errores van a la salida de error; las listas y los
//! resultados, a la salida estándar.

use std::fmt;
use std::io::{self, IsTerminal, Write};

use inquire::list_option::ListOption;
use inquire::ui::{RenderConfig, Styled};
use inquire::validator::Validation;
use inquire::{InquireError, MultiSelect, Select};

use crate::cli::{SkillSelection, UsageError};
use crate::github::GhError;
use crate::install::{Outcome, Report};
use crate::origin::{self, Catalog, OriginError, SkillName, UnknownSkills};
use crate::project::{Plan, ProjectError, ProjectRoot, Tool, ToolSet};
use crate::update::{self, UpdateError, Version};

const USAGE: &str = "\
Uso:
  dper-stack                          Abre el menú
  dper-stack list                     Muestra las skills disponibles
  dper-stack install --all            Instala todas las skills
  dper-stack install <skill>...       Instala solo las skills indicadas
  dper-stack update                   Actualiza dper-stack a la última versión
  dper-stack --version                Muestra la versión instalada

Opciones de install:
  --tools <lista>   Herramientas separadas por comas (por defecto, todas):
                    claude, codex, antigravity, opencode
  --yes             Reemplaza sin preguntar las skills que sean distintas
";

pub const MOVE_HELP: &str = "↑↓ mover · Enter elegir · Esc cancelar";
const MARK_HELP: &str = "↑↓ mover · Espacio marcar · → todas · ← ninguna · Enter continuar";

pub enum AppError {
    Usage(UsageError),
    UnknownSkills(UnknownSkills),
    Origin(OriginError),
    Project(ProjectError),
    Update(UpdateError),
    MenuNeedsTerminal,
    ConflictsNeedConfirmation,
    CurrentFolder(io::Error),
    Signals(io::Error),
    Prompt(InquireError),
}

/// Motivo por el que el recorrido termina antes de copiar nada.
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
        write!(
            f,
            "{:<12} {}",
            tool.id(),
            tool.destination().skills_folder()
        )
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

pub fn is_interactive() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

pub fn choose_skills(catalog: &Catalog) -> Result<SkillSelection, Stop> {
    let names: Vec<&SkillName> = catalog.names().collect();
    let chosen = MultiSelect::new("¿Qué skills quieres instalar?", names)
        .without_filtering()
        .with_page_size(15)
        .with_help_message(MARK_HELP)
        .with_validator(|marked: &[ListOption<&&SkillName>]| {
            Ok(require_some(marked.len(), "Marca al menos una skill"))
        })
        .with_render_config(render_config())
        .prompt()?;
    Ok(SkillSelection::Named(
        chosen.iter().map(|name| name.as_str().to_owned()).collect(),
    ))
}

pub fn choose_tools() -> Result<ToolSet, Stop> {
    let options = Tool::ALL.into_iter().map(ToolOption).collect();
    let chosen = MultiSelect::new("¿Para qué herramientas?", options)
        .without_filtering()
        .with_all_selected_by_default()
        .with_help_message(MARK_HELP)
        .with_validator(|marked: &[ListOption<&ToolOption>]| {
            Ok(require_some(marked.len(), "Marca al menos una herramienta"))
        })
        .with_formatter(&|marked| {
            let ids: Vec<&str> = marked.iter().map(|option| option.value.0.id()).collect();
            ids.join(", ")
        })
        .with_render_config(render_config())
        .prompt()?;
    // La validación ya impide una selección vacía.
    ToolSet::new(chosen.into_iter().map(|ToolOption(tool)| tool)).ok_or(Stop::Cancelled)
}

/// `true` para reemplazar las skills en conflicto, `false` para conservarlas.
pub fn confirm_replacement(plan: &Plan<'_>) -> Result<bool, Stop> {
    show_conflicts(plan);
    let options = vec![ConflictChoice::Replace, ConflictChoice::KeepMine];
    let choice = Select::new("¿Qué hago con ellas?", options)
        .without_filtering()
        .with_help_message(MOVE_HELP)
        .with_render_config(render_config())
        .prompt()?;
    Ok(choice == ConflictChoice::Replace)
}

fn require_some(marked: usize, message: &str) -> Validation {
    if marked == 0 {
        Validation::Invalid(message.into())
    } else {
        Validation::Valid
    }
}

fn render_config() -> RenderConfig<'static> {
    let base = if colors_enabled() {
        RenderConfig::default_colored()
    } else {
        RenderConfig::empty()
    };
    base.with_canceled_prompt_indicator(Styled::new("<cancelado>"))
}

/// `false` si el usuario pidió una salida sin color con `NO_COLOR`.
pub fn colors_enabled() -> bool {
    std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
}

/// El aviso de versión nueva es para personas: sin terminal, ni se consulta ni se muestra.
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
        eprintln!("  {}/{}", step.destination.skills_folder(), step.skill.name);
    }
}

pub fn show_report(report: &Report) {
    let mut text = String::new();
    let mut current = None;
    for result in &report.results {
        if current != Some(result.destination) {
            current = Some(result.destination);
            text.push_str(&format!("\n{}\n", result.destination.skills_folder()));
        }
        let (label, reason) = match &result.outcome {
            Outcome::Created => ("nueva", None),
            Outcome::Replaced => ("reemplazada", None),
            Outcome::Unchanged => ("sin cambios", None),
            Outcome::Skipped => ("omitida", None),
            Outcome::Failed { cause } => ("fallida", Some(describe(cause))),
            Outcome::NotAttempted => ("no instalada", None),
        };
        let reason = reason.map(|r| format!(": {r}")).unwrap_or_default();
        text.push_str(&format!("  {label:<13} {}{reason}\n", result.skill));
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
            "\nLa instalación no se completó. Las skills fallidas o no instaladas siguen como estaban."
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
        AppError::Origin(error) => explain_origin(error),
        AppError::Project(ProjectError::UnsafePath { path }) => format!(
            "{} debe ser una carpeta normal, pero es un enlace o un archivo. No se ha cambiado nada.",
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
        AppError::ConflictsNeedConfirmation => {
            "no se ha cambiado nada. Usa --yes para reemplazarlas sin preguntar.".to_owned()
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
            "indica qué skills quieres instalar, o usa --all para instalarlas todas.".to_owned()
        }
        UsageError::NamesWithAll => {
            "usa --all o nombres de skills, pero no ambos a la vez.".to_owned()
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
