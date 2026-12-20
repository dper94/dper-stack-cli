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
/// Para terminales bajas: se coloca a la izquierda del menú.
const SMALL_BRAIN: &str = include_str!("../assets/brain-small.txt");
/// Espacio entre el cerebro pequeño y el menú, y ancho con el que el menú se lee completo.
const GAP: usize = 3;
const MENU_WIDTH: usize = 48;
const TITLE: &str = "DPER STACK";
const QUESTION: &str = "¿Qué quieres hacer?";

/// Magenta, violeta y pink. El degradado pasa por los tres y vuelve al primero.
const PALETTE: [(u8, u8, u8); 3] = [(255, 0, 255), (138, 60, 255), (255, 105, 180)];
/// Ritmo con el que se escribe el título y con el que parpadea después su cursor.
const TYPING: Duration = Duration::from_millis(120);
const BLINK: Duration = Duration::from_millis(500);
const FRAME: Duration = Duration::from_millis(80);
const CYCLE_SECONDS: f32 = 4.0;

#[derive(Clone, Copy, PartialEq)]
pub enum MainChoice {
    Update(Version),
    /// Número de skills nuevas o distintas.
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
    /// `None` si el proyecto no tiene ninguna carpeta de skill ni el `AGENTS.md` de `dper-stack`: tampoco se ofrece eliminar.
    pub outdated: Option<Check<NonZeroUsize>>,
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
    let can_remove = checks.outdated.is_some();
    let mut pending_newer = Some(checks.newer);
    let mut pending_outdated = checks.outdated;
    let mut newer = None;
    let mut outdated = None;
    let mut selected = MainChoice::InstallAll;
    loop {
        receive(&mut pending_newer, &mut newer);
        receive(&mut pending_outdated, &mut outdated);
        let options = options(newer, outdated, can_remove);
        draw(&options, selected, newer, colors, started.elapsed())?;
        // Sin color ni consultas pendientes nada cambia solo: basta con esperar una tecla.
        let may_change =
            colors != Colors::None || pending_newer.is_some() || pending_outdated.is_some();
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
    outdated: Option<NonZeroUsize>,
    can_remove: bool,
) -> Vec<MainChoice> {
    [
        newer.map(MainChoice::Update),
        outdated.map(MainChoice::UpdateSkills),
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

/// Dónde va el cerebro según el espacio disponible.
#[derive(Clone, Copy, PartialEq)]
enum Layout {
    /// El grande, encima del menú.
    Above,
    /// El pequeño, a la izquierda del menú.
    Beside,
    Hidden,
}

impl Layout {
    fn fit(columns: usize, rows: usize, options: usize, has_notice: bool) -> Self {
        // El aviso de versión nueva y su opción ocupan las dos líneas en blanco que rodean el
        // título, para seguir cabiendo en 24 filas.
        let menu_rows = options + if has_notice { 4 } else { 5 };
        if columns >= width(BRAIN) && rows >= BRAIN.lines().count() + menu_rows {
            Layout::Above
        } else if columns >= width(SMALL_BRAIN) + GAP + MENU_WIDTH
            && rows >= SMALL_BRAIN.lines().count()
        {
            Layout::Beside
        } else {
            Layout::Hidden
        }
    }
}

fn width(drawing: &str) -> usize {
    drawing.lines().map(str::len).max().unwrap_or(0)
}

fn draw(
    options: &[MainChoice],
    selected: MainChoice,
    newer: Option<Version>,
    colors: Colors,
    elapsed: Duration,
) -> io::Result<()> {
    let (columns, rows) = terminal::size()?;
    let (columns, rows) = (usize::from(columns), usize::from(rows));
    let layout = Layout::fit(columns, rows, options.len(), newer.is_some());

    // `left` es la columna donde empieza el menú y `top`, la fila.
    let (brain, margin, left, mut top) = match layout {
        Layout::Above => {
            let margin = (columns - width(BRAIN)) / 2;
            (BRAIN, margin, 0, BRAIN.lines().count())
        }
        Layout::Beside => (SMALL_BRAIN, 0, width(SMALL_BRAIN) + GAP, 0),
        Layout::Hidden => ("", 0, 0, 0),
    };
    if layout == Layout::Above && newer.is_none() {
        top += 1;
    }
    let brain: Vec<&str> = brain.lines().collect();
    let area = MenuArea {
        left,
        columns: columns - left,
        rows: rows - top,
        is_centered: layout != Layout::Beside,
    };
    let menu = menu_lines(options, selected, newer, &area, colors, elapsed)?;

    // Cada fotograma se prepara entero y se envía de una vez, sin borrar antes: no parpadea.
    let mut frame = Vec::new();
    queue!(frame, BeginSynchronizedUpdate)?;
    let total = brain.len().max(top + menu.len());
    for y in 0..total {
        queue!(frame, MoveTo(0, y as u16))?;
        let line = brain.get(y).copied().unwrap_or_default();
        if !line.is_empty() {
            write!(frame, "{:margin$}", "")?;
            draw_gradient(&mut frame, line, (0, y), colors, elapsed)?;
        }
        if let Some(text) = y.checked_sub(top).and_then(|index| menu.get(index)) {
            let padding = left.saturating_sub(line.len());
            write!(frame, "{:padding$}", "")?;
            frame.extend_from_slice(text);
        }
        queue!(frame, Clear(ClearType::UntilNewLine))?;
    }
    if total < rows {
        queue!(
            frame,
            MoveTo(0, total as u16),
            Clear(ClearType::FromCursorDown)
        )?;
    }
    queue!(frame, EndSynchronizedUpdate)?;
    let mut terminal = io::stderr().lock();
    terminal.write_all(&frame)?;
    terminal.flush()
}

/// Parte de la pantalla que ocupa el menú.
struct MenuArea {
    left: usize,
    columns: usize,
    rows: usize,
    /// Si el título y el aviso van centrados.
    is_centered: bool,
}

impl MenuArea {
    fn margin(&self, text_width: usize) -> usize {
        if self.is_centered {
            self.columns.saturating_sub(text_width) / 2
        } else {
            0
        }
    }
}

/// Título, aviso, pregunta, opciones y ayuda, cada uno en su línea.
fn menu_lines(
    options: &[MainChoice],
    selected: MainChoice,
    newer: Option<Version>,
    area: &MenuArea,
    colors: Colors,
    elapsed: Duration,
) -> io::Result<Vec<Vec<u8>>> {
    // Sin sitio para todo, las opciones se desplazan. Sin cerebro, antes se oculta el título.
    let title_fits = !area.is_centered || area.rows >= options.len() + 4;
    let visible = area
        .rows
        .saturating_sub(if title_fits { 4 } else { 2 })
        .clamp(1, options.len());
    let position = options.iter().position(|o| *o == selected).unwrap_or(0);
    let first = position
        .saturating_sub(visible / 2)
        .min(options.len() - visible);
    let last = first + visible - 1;

    let mut lines = Vec::new();
    if title_fits {
        let mut line = Vec::new();
        let margin = area.margin(TITLE.len());
        write!(line, "{:margin$}", "")?;
        queue!(line, SetAttribute(Attribute::Bold))?;
        let title = typed_title(colors, elapsed);
        draw_gradient(&mut line, &title, (area.left + margin, 0), colors, elapsed)?;
        queue!(line, SetAttribute(Attribute::Reset))?;
        lines.push(line);

        let mut line = Vec::new();
        if let Some(version) = newer {
            let notice = crop(&describe_newer(version), area.columns);
            let margin = area.margin(notice.chars().count());
            colors.set(&mut line, PALETTE[2])?;
            queue!(line, Print(format!("{:margin$}{notice}", "")), ResetColor)?;
        }
        lines.push(line);
    }
    lines.push(QUESTION.as_bytes().to_vec());
    for (index, option) in options.iter().enumerate().skip(first).take(visible) {
        let mut line = Vec::new();
        if *option == selected {
            colors.set(&mut line, PALETTE[2])?;
            queue!(line, Print(format!("> {option}")), ResetColor)?;
        } else {
            // Los mismos indicadores que usan las listas de skills.
            let more = match index {
                _ if index == first && first > 0 => '^',
                _ if index == last && last + 1 < options.len() => 'v',
                _ => ' ',
            };
            write!(line, "{more} {option}")?;
        }
        lines.push(line);
    }
    lines.push(crop(&format!("[{MOVE_HELP}]"), area.columns).into_bytes());
    Ok(lines)
}

/// Recorta un texto para que no salte a la línea siguiente.
fn crop(text: &str, columns: usize) -> String {
    text.chars().take(columns).collect()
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
        // Cada letra tiene su propio tono. Con grupos del mismo color, las fuentes con ligaduras
        // unirían y separarían letras al avanzar el degradado, y parecería que se mueven.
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
    let position = phase * PALETTE.len() as f32;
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
