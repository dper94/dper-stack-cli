mod cli;
mod github;
mod home;
mod install;
mod origin;
mod project;
mod ui;
mod update;

use std::env;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cli::{Command, SkillSelection};
use home::MainChoice;
use origin::Catalog;
use project::{Plan, ProjectRoot, ToolSet};
use ui::{AppError, Stop};
use update::{Check, Replacement, Version};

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
            ui::show_names(&fetch_catalog(&interrupted)?);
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
        Command::Menu => run_menu(&interrupted),
    }
}

/// Ejecuta `work` y, si termina bien, avisa de que hay una versión nueva. La consulta se hace
/// a la vez que `work`.
fn with_update_notice(work: impl FnOnce() -> Result<bool, Stop>) -> Result<bool, Stop> {
    let check = ui::can_notify().then(Check::start);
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
    let choose_skills = match home::main_menu(Check::start())? {
        MainChoice::Exit => return Ok(true),
        MainChoice::Update(_) => return run_update(interrupted),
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
    let current = env::current_dir().map_err(AppError::CurrentFolder)?;
    let root = ProjectRoot::discover(&current);
    ui::show_project(&root);

    let mut plan = Plan::build(&root, &skills, tools).map_err(AppError::Project)?;
    if !replace_without_asking && plan.conflicts().next().is_some() {
        if !ui::is_interactive() {
            ui::show_conflicts(&plan);
            return Err(AppError::ConflictsNeedConfirmation.into());
        }
        if !ui::confirm_replacement(&plan)? {
            plan = plan.reject_conflicts();
        }
    }
    stop_if_interrupted(interrupted)?;

    let report = install::apply(&root, &plan, interrupted);
    ui::show_report(&report);
    Ok(report.is_success())
}

fn stop_if_interrupted(interrupted: &AtomicBool) -> Result<(), Stop> {
    if interrupted.load(Ordering::SeqCst) {
        return Err(Stop::Cancelled);
    }
    Ok(())
}
