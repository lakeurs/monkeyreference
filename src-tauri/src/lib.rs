use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use rand::Rng;
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Idle,
    Countdown,
    Typing,
    Paused,
}

struct TyperState {
    status: Status,
    chars: Vec<char>,
    current_index: usize,
    min_wpm: u32,
    max_wpm: u32,
    mistype_chance: f64,
    should_stop: bool,
    generation: u64,
}

impl Default for TyperState {
    fn default() -> Self {
        Self {
            status: Status::Idle,
            chars: Vec::new(),
            current_index: 0,
            min_wpm: 50,
            max_wpm: 80,
            mistype_chance: 0.10,
            should_stop: false,
            generation: 0,
        }
    }
}

type Shared = Arc<Mutex<TyperState>>;

// ---------------------------------------------------------------------------
// QWERTY neighbour map for realistic mistypes
// ---------------------------------------------------------------------------

fn neighbors(ch: char) -> Vec<char> {
    let lower = ch.to_ascii_lowercase();
    let nbrs: &[char] = match lower {
        'a' => &['q', 'w', 's', 'z'],
        'b' => &['v', 'g', 'h', 'n'],
        'c' => &['x', 'd', 'f', 'v'],
        'd' => &['s', 'e', 'r', 'f', 'c', 'x'],
        'e' => &['w', 's', 'd', 'r'],
        'f' => &['d', 'r', 't', 'g', 'v', 'c'],
        'g' => &['f', 't', 'y', 'h', 'b', 'v'],
        'h' => &['g', 'y', 'u', 'j', 'n', 'b'],
        'i' => &['u', 'j', 'k', 'o'],
        'j' => &['h', 'u', 'i', 'k', 'm', 'n'],
        'k' => &['j', 'i', 'o', 'l', 'm'],
        'l' => &['k', 'o', 'p'],
        'm' => &['n', 'j', 'k'],
        'n' => &['b', 'h', 'j', 'm'],
        'o' => &['i', 'k', 'l', 'p'],
        'p' => &['o', 'l'],
        'q' => &['w', 'a'],
        'r' => &['e', 'd', 'f', 't'],
        's' => &['a', 'w', 'e', 'd', 'x', 'z'],
        't' => &['r', 'f', 'g', 'y'],
        'u' => &['y', 'h', 'j', 'i'],
        'v' => &['c', 'f', 'g', 'b'],
        'w' => &['q', 'a', 's', 'e'],
        'x' => &['z', 's', 'd', 'c'],
        'y' => &['t', 'g', 'h', 'u'],
        'z' => &['a', 's', 'x'],
        _ => &[],
    };
    if ch.is_uppercase() {
        nbrs.iter().map(|c| c.to_ascii_uppercase()).collect()
    } else {
        nbrs.to_vec()
    }
}

// ---------------------------------------------------------------------------
// Command payload
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TypingConfig {
    text: String,
    #[serde(default)]
    start_index: usize,
    min_wpm: u32,
    max_wpm: u32,
    mistype_chance: f64,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn start_typing(
    state: tauri::State<'_, Shared>,
    app: AppHandle,
    config: TypingConfig,
) -> Result<(), String> {
    let gen;
    {
        let mut s = state.lock().map_err(|e| e.to_string())?;
        if s.status != Status::Idle {
            return Err("Already running".into());
        }
        s.chars = config.text.chars().collect();
        s.current_index = config.start_index.min(s.chars.len());
        s.min_wpm = config.min_wpm;
        s.max_wpm = config.max_wpm.max(config.min_wpm);
        s.mistype_chance = config.mistype_chance;
        s.should_stop = false;
        s.generation += 1;
        s.status = Status::Countdown;
        gen = s.generation;
    }

    let shared = state.inner().clone();

    thread::spawn(move || {
        let alive = |s: &TyperState| !s.should_stop && s.generation == gen;

        // 3-2-1 countdown
        for i in (1..=3).rev() {
            {
                let s = shared.lock().unwrap();
                if !alive(&s) {
                    return;
                }
            }
            let _ = app.emit("typer-status", format!("Starting in {}...", i));
            thread::sleep(Duration::from_secs(1));
        }

        {
            let mut s = shared.lock().unwrap();
            if !alive(&s) {
                return;
            }
            s.status = Status::Typing;
        }
        let _ = app.emit("typer-status", "Typing...");

        let mut enigo = Enigo::new(&Settings::default()).unwrap();
        let mut rng = rand::thread_rng();

        loop {
            let (ch, min_wpm, max_wpm, mistype, total) = {
                let s = shared.lock().unwrap();
                if !alive(&s) || s.current_index >= s.chars.len() {
                    break;
                }
                if s.status == Status::Paused {
                    drop(s);
                    thread::sleep(Duration::from_millis(50));
                    continue;
                }
                (
                    s.chars[s.current_index],
                    s.min_wpm,
                    s.max_wpm,
                    s.mistype_chance,
                    s.chars.len(),
                )
            };

            // Realistic mistype: hit a neighbouring key, pause, backspace
            if ch.is_alphabetic() && rng.gen::<f64>() < mistype {
                let nbrs = neighbors(ch);
                let wrong = if !nbrs.is_empty() {
                    nbrs[rng.gen_range(0..nbrs.len())]
                } else {
                    (b'a' + rng.gen_range(0..26u8)) as char
                };
                let _ = enigo.text(&wrong.to_string());
                thread::sleep(Duration::from_millis(rng.gen_range(150..600)));
                let _ = enigo.key(Key::Backspace, Direction::Click);
                thread::sleep(Duration::from_millis(rng.gen_range(50..150)));
            }

            // Type the correct character
            match ch {
                '\n' => { let _ = enigo.key(Key::Return, Direction::Click); }
                '\t' => { let _ = enigo.key(Key::Tab, Direction::Click); }
                _ => { let _ = enigo.text(&ch.to_string()); }
            }

            // Advance
            let new_idx = {
                let mut s = shared.lock().unwrap();
                s.current_index += 1;
                s.current_index
            };

            let _ = app.emit("typer-progress", [new_idx, total]);

            // Skip all delays if we just typed the last character
            if new_idx >= total {
                break;
            }

            // WPM-based delay between keystrokes
            let wpm = if min_wpm >= max_wpm {
                min_wpm
            } else {
                rng.gen_range(min_wpm..=max_wpm)
            };
            let delay = (60_000.0 / (wpm as f64 * 5.0)) as u64;
            thread::sleep(Duration::from_millis(delay));

            // Natural pause at sentence endings
            if matches!(ch, '.' | '!' | '?') {
                thread::sleep(Duration::from_millis(rng.gen_range(3000..7000)));
            }
        }

        // Cleanup — only touch state if this generation is still current
        {
            let mut s = shared.lock().unwrap();
            if s.generation == gen {
                s.status = Status::Idle;
                let _ = app.emit("typer-status", "Done!");
                let _ = app.emit("typer-finished", ());
            }
        }
    });

    Ok(())
}

#[tauri::command]
fn pause_typing(state: tauri::State<'_, Shared>, app: AppHandle) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    if s.status == Status::Typing {
        s.status = Status::Paused;
        let _ = app.emit("typer-status", "Paused");
    }
    Ok(())
}

#[tauri::command]
fn resume_typing(
    state: tauri::State<'_, Shared>,
    app: AppHandle,
    text: Option<String>,
    start_index: Option<usize>,
) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    if s.status == Status::Paused {
        if let Some(t) = text {
            s.chars = t.chars().collect();
        }
        if let Some(idx) = start_index {
            s.current_index = idx.min(s.chars.len());
        }
        s.status = Status::Typing;
        let _ = app.emit("typer-status", "Typing...");
    }
    Ok(())
}

#[tauri::command]
fn stop_typing(state: tauri::State<'_, Shared>, app: AppHandle) -> Result<(), String> {
    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.should_stop = true;
    s.status = Status::Idle;
    let _ = app.emit("typer-status", "Stopped");
    let _ = app.emit("typer-finished", ());
    Ok(())
}

// ---------------------------------------------------------------------------
// Accessibility check (macOS)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[tauri::command]
fn check_accessibility() -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe { AXIsProcessTrusted() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

#[tauri::command]
fn open_accessibility_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn();
    }
}

// ---------------------------------------------------------------------------
// Entry
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state: Shared = Arc::new(Mutex::new(TyperState::default()));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            start_typing,
            pause_typing,
            resume_typing,
            stop_typing,
            check_accessibility,
            open_accessibility_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
