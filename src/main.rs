mod check;
mod cli;
mod github;
mod home;
mod install;
mod instructions;
mod origin;
mod project;
mod ui;
mod update;

use std::env;
use std::num::NonZeroUsize;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use check::Check;
use cli::{Command, SkillSelection, SkillsRequest};
use home::{Checks, MainChoice};
use origin::Catalog;
use project::{Plan, ProjectRoot, ToolSet};
use ui::{AppError, Operation, Stop};
use update::{Replacement, Version};

/// Espera máxima, al terminar un comando, para saber si hay una versión nueva.
const NOTICE_WAIT: Duration = Duration::from_secs(1);

fn main() -> ExitCode {
    // Se devuelve el código, sin `process::exit`, para que se limpien los temporales.
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(Stop::Cancelled) => {
            ui::show_cancelled();
            ExitCode::SUCCESS
        }
        Err(Stop::Failed(error)) => {
            ui::show_error(&error);
            ExitCode::FAILURE
        }
    }
}

/// Devuelve `false` si la orden se ejecutó pero no se completó del todo.
fn run() -> Result<bool, Stop> {
    let command = cli::parse(env::args_os().skip(1)).map_err(AppError::Usage)?;

    let interrupted = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&interrupted))
        .map_err(AppError::Signals)?;

    match command {
        Command::Help => {
            ui::show_usage();
            Ok(true)
        }
        Command::Version => {
            ui::show_version();
            Ok(true)
        }
        Command::List => with_update_notice(|| {
            let catalog = fetch_catalog(&interrupted)?;
            ui::show_names(&catalog);
            if ui::can_notify()
                && let Ok(root) = current_project()
                && let Some(count) = count_outdated(&root, &catalog)
            {
                ui::show_outdated_notice(count);
            }
            Ok(true)
        }),
        Command::Install(request) => with_update_notice(|| {
            let catalog = fetch_catalog(&interrupted)?;
            install_skills(
                &catalog,
                &request.skills,
                &request.tools,
                request.replace_without_asking,
                &interrupted,
            )
        }),
        Command::Update => run_update(&interrupted),
        Command::UpdateSkills(request) => run_update_skills(Some(&request), &interrupted),
        Command::Remove(request) => run_remove(Some(&request), &interrupted),
        Command::Menu => run_menu(&interrupted),
    }
}

/// Ejecuta `work` y, si termina bien, avisa de que hay una versión nueva. La consulta se hace
/// a la vez que `work`.
fn with_update_notice(work: impl FnOnce() -> Result<bool, Stop>) -> Result<bool, Stop> {
    let check = ui::can_notify().then(|| Check::start(update::find_newer));
    let completed = work()?;
    if completed && let Some(version) = check.and_then(|check| check.wait(NOTICE_WAIT)) {
        ui::show_update_notice(version);
    }
    Ok(completed)
}

fn run_update(interrupted: &AtomicBool) -> Result<bool, Stop> {
    ui::show_checking_version();
    let release = update::latest_release();
    stop_if_interrupted(interrupted)?;
    let release = release.map_err(AppError::Update)?;
    if release.version <= Version::installed() {
        ui::show_up_to_date();
        return Ok(true);
    }
    ui::show_downloading_version(release.version);
    match update::replace_program(&release, interrupted).map_err(AppError::Update)? {
        Replacement::Done => ui::show_updated(release.version),
        Replacement::Interrupted => return Err(Stop::Cancelled),
    }
    Ok(true)
}

fn run_menu(interrupted: &AtomicBool) -> Result<bool, Stop> {
    if !ui::is_interactive() {
        return Err(AppError::MenuNeedsTerminal.into());
    }
    let checks = Checks {
        newer: Check::start(update::find_newer),
        outdated: current_project()
            .ok()
            .filter(ProjectRoot::may_have_skills)
            .map(|root| {
                Check::start(move || count_outdated(&root, &origin::fetch_catalog().ok()?))
            }),
    };
    let choose_skills = match home::main_menu(checks)? {
        MainChoice::Exit => return Ok(true),
        MainChoice::Update(_) => return run_update(interrupted),
        MainChoice::UpdateSkills(_) => return run_update_skills(None, interrupted),
        MainChoice::RemoveSkills => return run_remove(None, interrupted),
        MainChoice::InstallAll => false,
        MainChoice::ChooseSkills => true,
    };
    let catalog = fetch_catalog(interrupted)?;
    let skills = if choose_skills {
        ui::choose_skills(&catalog)?
    } else {
        SkillSelection::All
    };
    let tools = ui::choose_tools()?;
    install_skills(&catalog, &skills, &tools, false, interrupted)
}

/// Instala las skills que faltan y actualiza las distintas. Sin `request`, el usuario las elige en el menú.
fn run_update_skills(
    request: Option<&SkillsRequest>,
    interrupted: &AtomicBool,
) -> Result<bool, Stop> {
    let catalog = fetch_catalog(interrupted)?;
    let root = current_project()?;
    ui::show_project(&root);

    let selection = request.map_or(&SkillSelection::All, |request| &request.skills);
    let installed = project::find_installed(&root, &catalog).map_err(AppError::Project)?;
    if installed.is_empty() && matches!(selection, SkillSelection::All) {
        ui::show_nothing_installed();
        return Ok(true);
    }
    let targets = project::add_missing(&root, installed, &catalog);
    let targets = project::select_installed(targets, selection).map_err(AppError::NotInstalled)?;
    let mut plan = Plan::update(&root, &targets).map_err(AppError::Project)?;
    if plan.is_empty() {
        ui::show_skills_up_to_date();
        return Ok(true);
    }
    if request.is_none() {
        let chosen = ui::choose_to_update(&plan)?;
        plan = plan.keep_only(&chosen);
    }
    let without_asking = request.is_some_and(|request| request.without_asking);
    carry_out(&root, &plan, Operation::Update, without_asking, interrupted)
}

/// Elimina skills del proyecto. Sin `request`, el usuario las elige en el menú.
fn run_remove(request: Option<&SkillsRequest>, interrupted: &AtomicBool) -> Result<bool, Stop> {
    let catalog = fetch_catalog(interrupted)?;
    let root = current_project()?;
    ui::show_project(&root);

    let installed = project::find_installed(&root, &catalog).map_err(AppError::Project)?;
    let names_given =
        request.is_some_and(|request| matches!(request.skills, SkillSelection::Named(_)));
    if installed.is_empty() && !names_given {
        ui::show_nothing_installed();
        return Ok(true);
    }
    let installed = match request {
        Some(request) => project::select_installed(installed, &request.skills),
        None => {
            let chosen = ui::choose_to_remove(&installed)?;
            project::select_installed(installed, &chosen)
        }
    };
    let installed = installed.map_err(AppError::NotInstalled)?;
    let plan = Plan::remove(&root, &installed).map_err(AppError::Project)?;
    let without_asking = request.is_some_and(|request| request.without_asking);
    carry_out(&root, &plan, Operation::Remove, without_asking, interrupted)
}

/// Muestra lo que va a cambiar, pide confirmación y aplica el plan.
fn carry_out(
    root: &ProjectRoot,
    plan: &Plan<'_>,
    operation: Operation,
    without_asking: bool,
    interrupted: &AtomicBool,
) -> Result<bool, Stop> {
    if !without_asking {
        ui::show_affected(plan, operation);
        if !ui::is_interactive() {
            return Err(AppError::NeedsConfirmation.into());
        }
        ui::confirm(operation)?;
    }
    stop_if_interrupted(interrupted)?;

    let report = install::apply(root, plan, interrupted);
    ui::show_report(&report, operation);
    Ok(report.is_success())
}

fn current_project() -> Result<ProjectRoot, AppError> {
    let current = env::current_dir().map_err(AppError::CurrentFolder)?;
    Ok(ProjectRoot::discover(&current))
}

/// Skills del origen que faltan en el proyecto o son distintas. Un fallo equivale a que no haya ninguna.
fn count_outdated(root: &ProjectRoot, catalog: &Catalog) -> Option<NonZeroUsize> {
    let installed = project::find_installed(root, catalog).ok()?;
    let targets = project::add_missing(root, installed, catalog);
    let plan = Plan::update(root, &targets).ok()?;
    NonZeroUsize::new(plan.skills().len())
}

fn fetch_catalog(interrupted: &AtomicBool) -> Result<Catalog, Stop> {
    ui::show_downloading();
    let catalog = origin::fetch_catalog();
    // Ctrl+C también detiene a `gh`: su fallo no debe mostrarse como un error de descarga.
    stop_if_interrupted(interrupted)?;
    Ok(catalog.map_err(AppError::Origin)?)
}

fn install_skills(
    catalog: &Catalog,
    selection: &SkillSelection,
    tools: &ToolSet,
    replace_without_asking: bool,
    interrupted: &AtomicBool,
) -> Result<bool, Stop> {
    let skills = catalog.select(selection).map_err(AppError::UnknownSkills)?;
    let root = current_project()?;
    ui::show_project(&root);

    let mut plan = Plan::build(&root, &skills, tools).map_err(AppError::Project)?;
    if !replace_without_asking && plan.conflicts().next().is_some() {
        if !ui::is_interactive() {
            ui::show_conflicts(&plan);
            return Err(AppError::NeedsConfirmation.into());
        }
        if !ui::confirm_replacement(&plan)? {
            plan = plan.reject_conflicts();
        }
    }
    stop_if_interrupted(interrupted)?;

    let report = install::apply(&root, &plan, interrupted);
    ui::show_report(&report, Operation::Install);
    Ok(report.is_success())
}

fn stop_if_interrupted(interrupted: &AtomicBool) -> Result<(), Stop> {
    if interrupted.load(Ordering::SeqCst) {
        return Err(Stop::Cancelled);
    }
    Ok(())
}
