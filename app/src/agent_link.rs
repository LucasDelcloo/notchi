//! Los ayudantes de IA, lo que necesita Windows: `notchi --agent`, que un
//! ayudante lanza en cada paso y pasa el recado a la instancia en marcha, y
//! los hooks de Claude Code en su archivo de ajustes. Lo que se decide está en
//! `notchi_core::agent` y `notchi_core::agent_hooks`.

use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use notchi_core::agent::{NoticeKind, Signal};
use notchi_core::agent_hooks::{linked_exe, rewrite};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_COPYDATA};

use crate::events::{AppEvent, EventSink};
use crate::window::HELPER_CLASS;

/// "AGNT": la etiqueta del `COPYDATASTRUCT` de un ayudante.
const TAG: usize = 0x4147_4E54;
/// Un recado son un nombre, un número y una carpeta.
const MESSAGE_MAX: usize = 1024;
/// Lo que se lee de un hook: puede traer un archivo entero.
const HOOK_MAX: u64 = 32 * 1024 * 1024;

/// `--agent <nombre>`, antes que nada en `main`: sin log, sin ventana y sin
/// escribir nada, porque el ayudante leería lo que se escriba. Siempre sale
/// con 0: un fallo aquí no es asunto suyo.
pub fn run(args: &[String]) -> Option<i32> {
    let who = notchi_core::addon::launch_value(args, "--agent");
    if who.is_none() && !args.iter().any(|a| a == "--agent") {
        return (args.is_empty() && lost_hook()).then_some(0);
    }
    let who = who.unwrap_or("agent");
    let signal = match notchi_core::addon::launch_value(args, "--event") {
        Some(event) => Signal::from_event(who, event),
        None => {
            let mut json = Vec::new();
            let read = std::io::stdin().lock().take(HOOK_MAX).read_to_end(&mut json);
            read.ok().and_then(|_| Signal::from_hook(who, &json))
        }
    };
    if let Some(s) = signal {
        send(&s);
    }
    Some(0)
}

/// Si esto es un hook que perdió sus argumentos: Cursor lanza los de Claude
/// Code sin ellos, y Notchi creería que lo abre el usuario. Se nota en que
/// llega un objeto JSON por la entrada, que al abrirlo de verdad no hay.
fn lost_hook() -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut start = [0u8; 16];
        let n = std::io::stdin().lock().read(&mut start).unwrap_or(0);
        let text = start[..n].strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&start[..n]);
        let _ = tx.send(text.trim_ascii_start().starts_with(b"{"));
    });
    // Una entrada abierta en la que nadie escribe no retrasa el arranque.
    rx.recv_timeout(Duration::from_millis(500)).unwrap_or(false)
}

fn send(s: &Signal) {
    let text = s.encode();
    let data = COPYDATASTRUCT {
        dwData: TAG,
        cbData: text.len() as u32,
        lpData: text.as_ptr() as *mut core::ffi::c_void,
    };
    // SAFETY: `text` y `data` viven hasta que vuelve la llamada, y Windows
    // copia el texto al otro proceso.
    unsafe {
        let Ok(hwnd) = FindWindowW(HELPER_CLASS, PCWSTR::null()) else {
            return;
        };
        let lp = LPARAM(&data as *const COPYDATASTRUCT as isize);
        SendMessageTimeoutW(hwnd, WM_COPYDATA, WPARAM(0), lp, SMTO_ABORTIFHUNG, 1000, None);
    }
}

/// Si un `WM_COPYDATA` es de un ayudante.
pub fn is_ours(lp: LPARAM) -> bool {
    // SAFETY: como en `received`.
    unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }.is_some_and(|d| d.dwData == TAG)
}

/// El recado de un `WM_COPYDATA`, si se entiende.
pub fn received(lp: LPARAM) -> Option<Signal> {
    // SAFETY: WM_COPYDATA trae un COPYDATASTRUCT válido mientras dura el
    // mensaje; el texto se lee antes de volver.
    let bytes = unsafe {
        let data = (lp.0 as *const COPYDATASTRUCT).as_ref()?;
        if data.dwData != TAG || data.lpData.is_null() || data.cbData as usize > MESSAGE_MAX {
            return None;
        }
        std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize)
    };
    Signal::decode(bytes)
}

/// Conecta o desconecta Claude Code (si `set` es Some), mira cómo está y lo
/// manda como `AppEvent::AgentLink`, en un hilo propio.
pub fn report(sink: EventSink, set: Option<bool>) {
    let spawned = std::thread::Builder::new().name("agent-link".into()).spawn(move || {
        crate::services::background_thread();
        let problem = match set {
            Some(on) => change(on).err(),
            None => {
                heal();
                None
            }
        };
        if let Some(p) = problem {
            pwarn!("agents: Claude Code's settings were not changed ({p:?})");
        }
        let on = current().is_some_and(|(_, text)| linked_exe(&text).is_some());
        sink.send(AppEvent::AgentLink { on, problem });
    });
    if let Err(e) = spawned {
        pwarn!("agents: no thread to look at Claude Code on: {e}");
    }
}

/// La carpeta de Claude Code, si está: la de `CLAUDE_CONFIG_DIR` o `~/.claude`.
fn claude_dir() -> Option<PathBuf> {
    let own = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    own.or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".claude")))
        .filter(|d| d.is_dir())
}

/// Su archivo de ajustes y lo que dice (vacío si aún no existe).
fn current() -> Option<(PathBuf, String)> {
    let path = claude_dir()?.join("settings.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => Some((path, text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some((path, String::new())),
        Err(_) => None,
    }
}

fn change(on: bool) -> Result<(), NoticeKind> {
    if claude_dir().is_none() {
        return if on { Err(NoticeKind::NotFound) } else { Ok(()) };
    }
    let (path, text) = current().ok_or(NoticeKind::Unreadable)?;
    if !on && linked_exe(&text).is_none() {
        return Ok(());
    }
    let exe = on.then(|| crate::autostart::wanted_target().display().to_string());
    let new = rewrite(&text, exe.as_deref()).ok_or(NoticeKind::Unreadable)?;
    // Un enlace (ajustes en un repositorio propio) sigue siendo un enlace.
    let real = std::fs::canonicalize(&path).unwrap_or(path);
    if on && !text.is_empty() {
        // Cómo estaba antes de la primera vez, por si acaso.
        let keep = real.with_file_name("settings.before-notchi.json");
        if !keep.exists() {
            let _ = std::fs::write(keep, &text);
        }
    }
    let tmp = real.with_file_name(".settings.notchi.tmp");
    let saved = std::fs::write(&tmp, new).and_then(|_| std::fs::rename(&tmp, &real));
    if saved.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err(NoticeKind::Unreadable);
    }
    pinfo!("agents: Claude Code {}", if on { "connected" } else { "disconnected" });
    Ok(())
}

/// Conectado, pero a un Notchi que ya no está (otra versión, otra carpeta):
/// se apunta a este. Una compilación de desarrollo no se apropia del enlace
/// de otro Notchi que sí existe.
fn heal() {
    let Some(exe) = current().and_then(|(_, text)| linked_exe(&text)) else {
        return;
    };
    if !std::path::Path::new(&exe).is_file() {
        let _ = change(true);
    } else if crate::addon::layout().is_addon() {
        // El lanzador, al día: es el que se lanza en cada paso.
        crate::autostart::wanted_target();
    }
}

/// Al desinstalar: fuera las entradas que apuntan dentro de `root`.
pub fn forget_inside(root: &std::path::Path) -> bool {
    let ours = current().and_then(|(_, text)| linked_exe(&text));
    let inside = ours.is_some_and(|exe| notchi_core::addon::run_value_inside(&format!("\"{exe}\""), root));
    inside && change(false).is_ok()
}
