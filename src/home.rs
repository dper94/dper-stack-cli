//! Pantalla principal: el cerebro animado y sus opciones.

use std::fmt;
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor};
use crossterm::terminal::{
    self, BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate, EnterAlternateScreen,
    LeaveAlternateScreen,
};
use crossterm::{execute, queue};
use inquire::InquireError;

use crate::check::{Check, CheckStatus};
use crate::ui::{MOVE_HELP, Stop, colors_enabled, describe_newer};
use crate::update::Version;

const BRAIN: &str = include_str!("../assets/brain.txt");
const TITLE: &str = "DPER STACK";
const QUESTION: &str = "¿Qué quieres hacer?";

/// Magenta, violeta y pink. El degradado pasa por los tres y vuelve al primero.
const PALETTE: [(u8, u8, u8); 3] = [(255, 0, 255), (138, 60, 255), (255, 105, 180)];
/// Ritmo con el que se escribe el título y con el que parpadea después su cursor.
const TYPING: Duration = Duration::from_millis(120);
const BLINK: Duration = Duration::from_millis(500);
const FRAME: Duration = Duration::from_millis(80);
const CYCLE_SECONDS: f32 = 4.0;
/// Tonos del degradado. Un número fijo agrupa letras vecinas y reduce lo que se envía.
const SHADES: f32 = 48.0;

#[derive(Clone, Copy, PartialEq)]
pub enum MainChoice {
    Update(Version),
    /// Número de skills distintas.
    UpdateSkills(NonZeroUsize),
    InstallAll,
    ChooseSkills,
    RemoveSkills,
    Exit,
}

impl fmt::Display for MainChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MainChoice::Update(version) => write!(f, "Actualizar a {version}"),
            MainChoice::UpdateSkills(count) => write!(f, "Actualizar skills ({count})"),
            MainChoice::InstallAll => f.write_str("Instalar todas"),
            MainChoice::ChooseSkills => f.write_str("Elegir skills"),
            MainChoice::RemoveSkills => f.write_str("Eliminar skills"),
            MainChoice::Exit => f.write_str("Salir"),
        }
    }
}

/// Consultas en curso mientras se muestra la pantalla principal.
pub struct Checks {
    pub newer: Check<Version>,
    /// `None` si el proyecto no tiene ninguna carpeta de skill: tampoco se ofrece eliminar.
    pub different: Option<Check<NonZeroUsize>>,
}

/// Muestra la pantalla principal hasta que el usuario elige una opción o cancela. Ofrece lo que
/// encuentren las consultas según llega.
pub fn main_menu(checks: Checks) -> Result<MainChoice, Stop> {
    let colors = Colors::detect();
    let choice = {
        let _screen = FullScreen::enter().map_err(InquireError::IO)?;
        choose(colors, checks).map_err(InquireError::IO)?
    };
    let choice = choice.ok_or(Stop::Cancelled)?;
    // La pantalla principal desaparece al salir: se deja constancia de lo elegido.
    eprintln!("> {QUESTION} {choice}");
    Ok(choice)
}

fn choose(colors: Colors, checks: Checks) -> io::Result<Option<MainChoice>> {
    let started = Instant::now();
    let can_remove = checks.different.is_some();
    let mut pending_newer = Some(checks.newer);
    let mut pending_different = checks.different;
    let mut newer = None;
    let mut different = None;
    let mut selected = MainChoice::InstallAll;
    loop {
        receive(&mut pending_newer, &mut newer);
        receive(&mut pending_different, &mut different);
        let options = options(newer, different, can_remove);
        draw(&options, selected, newer, colors, started.elapsed())?;
        // Sin color ni consultas pendientes nada cambia solo: basta con esperar una tecla.
        let may_change =
            colors != Colors::None || pending_newer.is_some() || pending_different.is_some();
        if may_change && !event::poll(FRAME)? {
            continue;
        }
        // Otros eventos, como un cambio de tamaño, solo necesitan volver a dibujar.
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let position = options.iter().position(|o| *o == selected).unwrap_or(0);
        match key.code {
            KeyCode::Up => selected = options[(position + options.len() - 1) % options.len()],
            KeyCode::Down => selected = options[(position + 1) % options.len()],
            KeyCode::Enter => return Ok(Some(selected)),
            _ if is_cancel(&key) => return Ok(None),
            _ => {}
        }
    }
}

/// Guarda el resultado de una consulta cuando termina y deja de esperarla.
fn receive<T: Send + 'static>(pending: &mut Option<Check<T>>, found: &mut Option<T>) {
    if let Some(CheckStatus::Finished(result)) = pending.as_mut().map(Check::poll) {
        *pending = None;
        *found = result;
    }
}

fn options(
    newer: Option<Version>,
    different: Option<NonZeroUsize>,
    can_remove: bool,
) -> Vec<MainChoice> {
    [
        newer.map(MainChoice::Update),
        different.map(MainChoice::UpdateSkills),
        Some(MainChoice::InstallAll),
        Some(MainChoice::ChooseSkills),
        can_remove.then_some(MainChoice::RemoveSkills),
        Some(MainChoice::Exit),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn is_cancel(key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc
        || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
}

fn draw(
    options: &[MainChoice],
    selected: MainChoice,
    newer: Option<Version>,
    colors: Colors,
    elapsed: Duration,
) -> io::Result<()> {
    let (columns, rows) = terminal::size()?;
    let width = BRAIN.lines().map(str::len).max().unwrap_or(0);
    // Título, pregunta, opciones y ayuda. El aviso de versión nueva y su opción ocupan las dos
    // líneas en blanco que rodean el título, para seguir cabiendo en 24 filas.
    let menu_rows = options.len() + if newer.is_some() { 4 } else { 5 };
    let brain_fits =
        usize::from(columns) >= width && usize::from(rows) >= BRAIN.lines().count() + menu_rows;

    // Sin sitio para todo, las opciones importan más que el título, y se desplazan si hace falta.
    let (columns_count, rows_count) = (usize::from(columns), usize::from(rows));
    let title_fits = rows_count >= options.len() + 4;
    let visible = rows_count
        .saturating_sub(if title_fits { 4 } else { 2 })
        .clamp(1, options.len());
    let position = options.iter().position(|o| *o == selected).unwrap_or(0);
    let first = position
        .saturating_sub(visible / 2)
        .min(options.len() - visible);

    // Cada fotograma se prepara entero y se envía de una vez, sin borrar antes: no parpadea.
    let mut frame = Vec::new();
    queue!(frame, BeginSynchronizedUpdate)?;
    let mut row = 0;
    if brain_fits {
        let margin = (usize::from(columns) - width) / 2;
        for (y, line) in BRAIN.lines().enumerate() {
            start_line(&mut frame, &mut row)?;
            write!(frame, "{:margin$}", "")?;
            draw_gradient(&mut frame, line, (0, y), colors, elapsed)?;
        }
        if newer.is_none() {
            start_line(&mut frame, &mut row)?;
        }
    }
    if title_fits {
        start_line(&mut frame, &mut row)?;
        let margin = columns_count.saturating_sub(TITLE.len()) / 2;
        write!(frame, "{:margin$}", "")?;
        queue!(frame, SetAttribute(Attribute::Bold))?;
        let title = typed_title(colors, elapsed);
        draw_gradient(&mut frame, &title, (margin, 0), colors, elapsed)?;
        queue!(frame, SetAttribute(Attribute::Reset))?;
        start_line(&mut frame, &mut row)?;
        if let Some(version) = newer {
            let notice = crop(&describe_newer(version), columns_count);
            let margin = (columns_count - notice.chars().count()) / 2;
            colors.set(&mut frame, PALETTE[2])?;
            queue!(frame, Print(format!("{:margin$}{notice}", "")), ResetColor)?;
        }
    }
    start_line(&mut frame, &mut row)?;
    write!(frame, "? {QUESTION}")?;
    let last = first + visible - 1;
    for (index, option) in options.iter().enumerate().skip(first).take(visible) {
        start_line(&mut frame, &mut row)?;
        if *option == selected {
            colors.set(&mut frame, PALETTE[2])?;
            queue!(frame, Print(format!("> {option}")), ResetColor)?;
        } else {
            // Los mismos indicadores que usan las listas de skills.
            let more = match index {
                _ if index == first && first > 0 => '^',
                _ if index == last && last + 1 < options.len() => 'v',
                _ => ' ',
            };
            write!(frame, "{more} {option}")?;
        }
    }
    start_line(&mut frame, &mut row)?;
    write!(frame, "{}", crop(&format!("[{MOVE_HELP}]"), columns_count))?;
    queue!(
        frame,
        Clear(ClearType::UntilNewLine),
        Clear(ClearType::FromCursorDown),
        EndSynchronizedUpdate
    )?;
    let mut terminal = io::stderr().lock();
    terminal.write_all(&frame)?;
    terminal.flush()
}

/// Recorta un texto para que no salte a la línea siguiente.
fn crop(text: &str, columns: usize) -> String {
    text.chars().take(columns).collect()
}

/// Limpia el resto de la línea anterior y pasa a la siguiente.
fn start_line(frame: &mut Vec<u8>, row: &mut u16) -> io::Result<()> {
    if *row > 0 {
        queue!(frame, Clear(ClearType::UntilNewLine))?;
    }
    queue!(frame, MoveTo(0, *row))?;
    *row += 1;
    Ok(())
}

/// Parte del título ya escrita, con su cursor. Sin animación aparece completo.
fn typed_title(colors: Colors, elapsed: Duration) -> String {
    if colors == Colors::None {
        return TITLE.to_owned();
    }
    let letters = (elapsed.as_millis() / TYPING.as_millis()) as usize;
    let typing = letters < TITLE.len();
    let blink_on = (elapsed.as_millis() / BLINK.as_millis()).is_multiple_of(2);
    let cursor = if typing || blink_on { "_" } else { "" };
    let written: String = TITLE.chars().take(letters).collect();
    format!("{written}{cursor}")
}

/// Escribe un texto que empieza en la posición `(x, y)` del degradado.
fn draw_gradient(
    frame: &mut Vec<u8>,
    text: &str,
    (left, y): (usize, usize),
    colors: Colors,
    elapsed: Duration,
) -> io::Result<()> {
    let mut current = None;
    for (x, letter) in text.chars().enumerate() {
        let color = gradient(left + x, y, elapsed);
        if letter != ' ' && current != Some(color) {
            colors.set(frame, color)?;
            current = Some(color);
        }
        queue!(frame, Print(letter))?;
    }
    if colors != Colors::None {
        queue!(frame, ResetColor)?;
    }
    Ok(())
}

/// Color de una letra: un degradado diagonal que avanza y ondula con el tiempo.
fn gradient(x: usize, y: usize, elapsed: Duration) -> (u8, u8, u8) {
    let time = elapsed.as_secs_f32() / CYCLE_SECONDS;
    let (x, y) = (x as f32, y as f32);
    let wave = 0.08 * (y * 0.7 + time * std::f32::consts::TAU).sin();
    let phase = (x / 60.0 + y / 30.0 + wave - time).rem_euclid(1.0);
    let position = (phase * SHADES).floor() / SHADES * PALETTE.len() as f32;
    let index = position as usize % PALETTE.len();
    let (from, to) = (PALETTE[index], PALETTE[(index + 1) % PALETTE.len()]);
    let mix = |a: u8, b: u8| {
        let (a, b) = (f32::from(a), f32::from(b));
        (a + (b - a) * position.fract()).round() as u8
    };
    (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
}

#[derive(Clone, Copy, PartialEq)]
enum Colors {
    /// El usuario pidió una salida sin color con `NO_COLOR`.
    None,
    Indexed,
    True,
}

impl Colors {
    fn detect() -> Self {
        let true_color = std::env::var("COLORTERM")
            .is_ok_and(|value| matches!(value.as_str(), "truecolor" | "24bit"));
        match (colors_enabled(), true_color) {
            (false, _) => Colors::None,
            (true, true) => Colors::True,
            (true, false) => Colors::Indexed,
        }
    }

    fn set(self, frame: &mut Vec<u8>, (r, g, b): (u8, u8, u8)) -> io::Result<()> {
        let color = match self {
            Colors::None => return Ok(()),
            Colors::True => Color::Rgb { r, g, b },
            Colors::Indexed => {
                // Cubo de 6 × 6 × 6 de la paleta de 256 colores.
                let level = |value: u8| match value {
                    0..=47 => 0,
                    48..=114 => 1,
                    _ => (value - 35) / 40,
                };
                Color::AnsiValue(16 + 36 * level(r) + 6 * level(g) + level(b))
            }
        };
        queue!(frame, SetForegroundColor(color))
    }
}

/// Pantalla alternativa, sin cursor y con teclas directas. Al soltarla, la terminal vuelve a
/// quedar como estaba.
struct FullScreen;

impl FullScreen {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let screen = Self;
        execute!(io::stderr(), EnterAlternateScreen, Hide)?;
        Ok(screen)
    }
}

impl Drop for FullScreen {
    fn drop(&mut self) {
        let _ = execute!(io::stderr(), ResetColor, Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
