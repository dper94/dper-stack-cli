mod cli;
mod home;
mod install;
mod origin;
mod project;
mod ui;

use std::env;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cli::{Command, SkillSelection};
use home::MainChoice;
use origin::Catalog;
use project::{Plan, ProjectRoot, ToolSet};
use ui::{AppError, Stop};

fn main() -> ExitCode {
    // Se devuelve el código, sin `process::exit`, para que se limpien los temporales.
    match run() {
        Ok(code) => code,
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

fn run() -> Result<ExitCode, Stop> {
    let command = cli::parse(env::args_os().skip(1)).map_err(AppError::Usage)?;

    let interrupted = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&interrupted))
        .map_err(AppError::Signals)?;

    match command {
        Command::Help => {
            ui::show_usage();
            Ok(ExitCode::SUCCESS)
        }
        Command::List => {
            ui::show_names(&fetch_catalog(&interrupted)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Install(request) => {
            let catalog = fetch_catalog(&interrupted)?;
            install_skills(
                &catalog,
                &request.skills,
                &request.tools,
                request.replace_without_asking,
                &interrupted,
            )
        }
        Command::Menu => run_menu(&interrupted),
    }
}

fn run_menu(interrupted: &AtomicBool) -> Result<ExitCode, Stop> {
    if !ui::is_interactive() {
        return Err(AppError::MenuNeedsTerminal.into());
    }
    let choice = home::main_menu()?;
    if let MainChoice::Exit = choice {
        return Ok(ExitCode::SUCCESS);
    }
    let catalog = fetch_catalog(interrupted)?;
    let skills = match choice {
        MainChoice::ChooseSkills => ui::choose_skills(&catalog)?,
        MainChoice::InstallAll | MainChoice::Exit => SkillSelection::All,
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
) -> Result<ExitCode, Stop> {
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
    Ok(if report.is_success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn stop_if_interrupted(interrupted: &AtomicBool) -> Result<(), Stop> {
    if interrupted.load(Ordering::SeqCst) {
        return Err(Stop::Cancelled);
    }
    Ok(())
}
