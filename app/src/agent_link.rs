//! Los ayudantes de IA, lo que necesita Windows: `notchi --agent`, que un
//! ayudante lanza en cada paso y pasa el recado a la instancia en marcha, y
//! los hooks de cada uno en su archivo. Lo que se decide está en
//! `notchi_core::agent` y `notchi_core::agent_hooks`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use notchi_core::agent::{NoticeKind, Signal};
use notchi_core::agent_hooks::{is_blank, linked_exe, outdated, rewrite, Helper, Links};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{FILETIME, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{GetLongPathNameW, GetShortPathNameW};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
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
/// contar nada de vuelta, porque el ayudante leería lo que se escriba. Siempre sale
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
        send(&Signal { at: started_ms(), ..s });
    }
    if who == Helper::Antigravity.id() {
        // Quiere un objeto de vuelta; vacío es "sigue como ibas".
        let _ = std::io::stdout().write_all(b"{}");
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

/// Cuándo lanzó el ayudante este proceso (ms): el orden de los pasos, aunque
/// uno llegue antes que el anterior.
fn started_ms() -> u64 {
    let [mut born, mut a, mut b, mut c] = [FILETIME::default(); 4];
    // SAFETY: las cuatro viven durante la llamada, y el proceso es este.
    if unsafe { GetProcessTimes(GetCurrentProcess(), &mut born, &mut a, &mut b, &mut c) }.is_err() {
        return 0;
    }
    (((born.dwHighDateTime as u64) << 32) | born.dwLowDateTime as u64) / 10_000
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

/// Los ayudantes que hay en este PC, como se vieron la última vez.
static FOUND: Mutex<Option<Links>> = Mutex::new(None);

/// Los que se enseñan en los ajustes: los que están en este PC.
pub fn found() -> Links {
    FOUND.lock().ok().and_then(|f| *f).unwrap_or_default()
}

/// Conecta o desconecta un ayudante (si `set` es Some), mira cómo está y lo
/// manda como `AppEvent::AgentLinks`, en un hilo propio. Sin `set`, los mira
/// todos.
pub fn report(sink: EventSink, set: Option<(Helper, bool)>) {
    let spawned = std::thread::Builder::new().name("agent-link".into()).spawn(move || {
        crate::services::background_thread();
        let is_on = |h| (h, current(h).is_some_and(|(_, text)| linked_exe(h, &text).is_some()));
        let mut problem = None;
        let on = match set {
            Some((h, on)) => {
                if let Err(p) = change(h, on) {
                    pwarn!("agents: {}'s settings were not changed ({p:?})", h.name());
                    problem = Some(p);
                }
                vec![is_on(h)]
            }
            None => {
                let mut here = Links::default();
                for h in Helper::ALL {
                    *here.at(h) = folder(h).is_some();
                    heal(h);
                }
                if let Ok(mut f) = FOUND.lock() {
                    *f = Some(here);
                }
                Helper::ALL.map(is_on).to_vec()
            }
        };
        sink.send(AppEvent::AgentLinks { on, problem });
    });
    if let Err(e) = spawned {
        pwarn!("agents: no thread to look at the AI helpers on: {e}");
    }
}

/// La carpeta de un ayudante, si está en este PC.
fn folder(h: Helper) -> Option<PathBuf> {
    let (var, usual) = h.folder();
    let own = var.and_then(std::env::var_os).filter(|d| !d.is_empty()).map(PathBuf::from);
    own.or_else(|| std::env::var_os("USERPROFILE").map(|home| Path::new(&home).join(usual)))
        .filter(|d| d.is_dir())
}

/// Su archivo de hooks y lo que dice (vacío si aún no existe).
fn current(h: Helper) -> Option<(PathBuf, String)> {
    let path = folder(h)?.join(h.file());
    match std::fs::read_to_string(&path) {
        Ok(text) => Some((path, text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some((path, String::new())),
        Err(_) => None,
    }
}

fn change(h: Helper, on: bool) -> Result<(), NoticeKind> {
    if folder(h).is_none() {
        return if on { Err(NoticeKind::NotFound) } else { Ok(()) };
    }
    let (path, text) = current(h).ok_or(NoticeKind::Unreadable)?;
    let linked = linked_exe(h, &text).is_some();
    if !on && !linked {
        return Ok(());
    }
    let mut exe = on.then(|| crate::autostart::wanted_target().display().to_string());
    if h == Helper::Antigravity {
        // Lo lanza con `cmd` y no se sabe qué hace con las comillas: mejor un
        // camino que no las necesite.
        exe = exe.map(|e| if e.contains(' ') { other_name(&e, GetShortPathNameW) } else { e });
    }
    let new = rewrite(h, &text, exe.as_deref()).ok_or(NoticeKind::Unreadable)?;
    // Un enlace (ajustes en un repositorio propio) sigue siendo un enlace.
    let real = std::fs::canonicalize(&path).unwrap_or(path);
    let name = real.file_stem().unwrap_or_default().to_string_lossy();
    // Cómo estaba antes de la primera vez, por si acaso. En la carpeta de
    // hooks de Copilot no: leería también la copia.
    let keep = real.with_file_name(format!("{name}.before-notchi.json"));
    if on && !linked && !is_blank(&text) && h != Helper::Copilot && !keep.exists() {
        let _ = std::fs::write(&keep, &text);
    }
    let saved = if !on && h != Helper::Claude && is_blank(&new) {
        // Solo tenía lo de Notchi.
        std::fs::remove_file(&real)
    } else {
        let tmp = real.with_file_name(format!(".{name}.notchi.tmp"));
        let dir = real.parent().map_or(Ok(()), std::fs::create_dir_all);
        let saved = dir
            .and_then(|_| std::fs::write(&tmp, new))
            .and_then(|_| std::fs::rename(&tmp, &real));
        saved.inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    };
    saved.map_err(|_| NoticeKind::Unreadable)?;
    pinfo!("agents: {} {}", h.name(), if on { "connected" } else { "disconnected" });
    Ok(())
}

/// `path` con sus nombres cortos (8.3) o largos, o tal cual si no tiene.
fn other_name(path: &str, get: unsafe fn(PCWSTR, Option<&mut [u16]>) -> u32) -> String {
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let mut out = [0u16; 1024];
    // SAFETY: `wide` acaba en cero y vive durante la llamada; `out` lleva su
    // largo.
    let n = unsafe { get(PCWSTR(wide.as_ptr()), Some(&mut out)) } as usize;
    if n == 0 || n >= out.len() {
        return path.into();
    }
    String::from_utf16_lossy(&out[..n])
}

/// Conectado, pero a un Notchi que ya no está (otra versión, otra carpeta):
/// se apunta a este. Una compilación de desarrollo no se apropia del enlace
/// de otro Notchi que sí existe. Y si lo conectó una versión que miraba menos
/// momentos, se ponen los que faltan.
fn heal(h: Helper) {
    let Some((_, text)) = current(h) else { return };
    let Some(exe) = linked_exe(h, &text) else { return };
    if !Path::new(&exe).is_file() {
        let _ = change(h, true);
    } else if crate::addon::layout().is_addon() {
        // El lanzador, al día: es el que se lanza en cada paso.
        crate::autostart::wanted_target();
        if outdated(h, &text) {
            let _ = change(h, true);
        }
    }
}

/// Al desinstalar: fuera las entradas que apuntan dentro de `root`.
pub fn forget_inside(root: &Path) {
    for h in Helper::ALL {
        let ours = current(h).and_then(|(_, text)| linked_exe(h, &text));
        let ours = ours.map(|exe| other_name(&exe, GetLongPathNameW));
        if ours.is_some_and(|exe| notchi_core::addon::run_value_inside(&format!("\"{exe}\""), root)) {
            let _ = change(h, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_name_goes_back_to_the_long_one() {
        let dir = std::env::temp_dir().join(format!("notchi short {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let long = other_name(&dir.display().to_string(), GetLongPathNameW);
        let short = other_name(&long, GetShortPathNameW);
        assert_eq!(other_name(&short, GetLongPathNameW), long);
        assert_eq!(other_name(r"C:\no such\file.exe", GetShortPathNameW), r"C:\no such\file.exe");
        std::fs::remove_dir(&dir).unwrap();
    }
}
