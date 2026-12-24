//! Qué está haciendo un ayudante de IA, por la herramienta que usa. Casi todo
//! lo hace en la terminal: de una orden se miran solo los programas que
//! lanza, para distinguir leer un archivo de compilar.

use crate::agent::{weight, Act};

/// Lo que se ve con `tool`; `command` es la orden, si es la terminal. `None`:
/// papeleo del ayudante, que no es un paso.
pub fn tool_act(tool: &str, command: &str) -> Option<Act> {
    let words = words_of(tool);
    let name = words.concat();
    let known = match name.as_str() {
        "bash" | "powershell" | "monitor" | "shell" | "execcommand" | "runcommand" | "runinterminal" => shell_act(command),
        "askuserquestion" | "exitplanmode" | "askuser" | "askquestion" | "requestuserinput" => Act::Wait,
        // Un ayudante del ayudante: ya avisará él de sus pasos.
        "agent" | "task" | "workflow" | "skill" | "toolsearch" | "enterplanmode" | "schedulewakeup" => return None,
        "glob" | "grep" | "ls" | "view" => Act::Read,
        "applypatch" => Act::Write,
        _ => return named_act(tool, &words),
    };
    Some(known)
}

/// Una herramienta que no se conoce (las de `mcp__servidor__nombre`): por las
/// palabras de su nombre.
fn named_act(tool: &str, words: &[String]) -> Option<Act> {
    let any = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    if tool.starts_with("mcp__ccd_") || any(&["todo", "todos", "task", "tasks", "plan", "plans", "chapter"]) {
        return None;
    }
    if any(&[
        "web",
        "browser",
        "chrome",
        "playwright",
        "puppeteer",
        "url",
        "http",
        "fetch",
        "navigate",
    ]) {
        return Some(Act::Web);
    }
    // La acción manda y suele ir primero en el nombre: `read_after_write`.
    let own = tool.rsplit("__").next().unwrap_or(tool);
    let act = words_of(own).iter().find_map(|w| match w.as_str() {
        "read" | "get" | "list" | "find" | "search" | "view" | "show" | "query" | "screenshot" | "snapshot" | "describe" | "inspect"
        | "check" | "grep" => Some(Act::Read),
        "write" | "edit" | "create" | "update" | "add" | "set" | "delete" | "remove" | "insert" | "replace" | "rename" | "move"
        | "save" | "patch" | "multi" => Some(Act::Write),
        "download" | "upload" | "send" | "publish" => Some(Act::Web),
        _ => None,
    });
    Some(act.unwrap_or(Act::Run))
}

/// `WebFetch`, `web_fetch` y `mcp__x__web-fetch`, en palabras.
fn words_of(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fresh = true;
    let mut lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            fresh = true;
            continue;
        }
        if fresh || (lower && c.is_uppercase()) {
            out.push(String::new());
        }
        fresh = false;
        lower = c.is_lowercase();
        if let Some(w) = out.last_mut() {
            w.extend(c.to_lowercase());
        }
    }
    out
}

/// Lo que más pesa de lo que hace una orden. Sin nada que reconocer, ejecutar.
fn shell_act(command: &str) -> Act {
    let steps = steps_of(command);
    let acts = steps.iter().flat_map(|s| [program_act(s), s.saves.then_some(Act::Write)]);
    acts.flatten().max_by_key(|a| weight(*a)).unwrap_or(Act::Run)
}

/// Un programa con lo que se le pasa, y si guarda lo que saca en un archivo.
#[derive(Default)]
struct Step {
    words: Vec<String>,
    saves: bool,
}

/// Una orden, en los programas que lanza. Lo que va entre comillas y los
/// textos incrustados (`<<EOF`) no se miran.
fn steps_of(command: &str) -> Vec<Step> {
    let mut out = vec![Step::default()];
    let mut lines = command.lines();
    while let Some(line) = lines.next() {
        let mut end = None;
        read_line(line, &mut out, &mut end);
        if let Some(end) = end {
            // Hasta la línea que lo cierra.
            lines.by_ref().find(|l| l.trim() == end);
        }
        out.push(Step::default());
    }
    out.retain(|s| !s.words.is_empty() || s.saves);
    out
}

fn read_line(line: &str, out: &mut Vec<Step>, end: &mut Option<String>) {
    let mut word = String::new();
    let mut quote = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '#' if word.is_empty() => return,
            ';' | '|' | '(' | ')' | '{' | '}' => {
                flush(&mut word, out);
                out.push(Step::default());
            }
            '&' if chars.peek() == Some(&'&') || word.is_empty() => {
                flush(&mut word, out);
                out.push(Step::default());
            }
            '<' if chars.peek() == Some(&'<') => {
                flush(&mut word, out);
                let rest: String = chars.by_ref().skip(1).collect();
                let name: String = rest
                    .trim_start_matches(['-', ' ', '\'', '"'])
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                // Detrás puede seguir la orden: `cat <<EOF > notas.txt`.
                let after = rest.split_once(&name).map_or("", |(_, r)| r).trim_start_matches(['\'', '"']);
                if !name.is_empty() {
                    read_line(after, out, end);
                    *end = Some(name);
                }
                return;
            }
            '>' => {
                // `2>` y `>&2` son los errores.
                let errors = word == "2" || word == "&";
                if errors {
                    word.clear();
                }
                flush(&mut word, out);
                let rest: String = chars.clone().collect();
                let to = rest.trim_start_matches(['>', ' ']);
                let nowhere = to.starts_with('&') || to.starts_with("/dev/null") || to.starts_with("$null");
                if let Some(step) = out.last_mut() {
                    step.saves |= !errors && !nowhere;
                }
                // A dónde va no es un programa ni un argumento.
                while chars.next_if(|c| matches!(c, '>' | ' ' | '&')).is_some() {}
                while chars.next_if(|c| !matches!(c, ' ' | ';' | '|' | ')' | '&')).is_some() {}
            }
            c if c.is_whitespace() => flush(&mut word, out),
            c => word.push(c),
        }
    }
    flush(&mut word, out);
}

/// La palabra acabó: es del último programa.
fn flush(word: &mut String, out: &mut [Step]) {
    if let Some(step) = out.last_mut().filter(|_| !word.is_empty()) {
        step.words.push(std::mem::take(word));
    }
}

/// `None`: no dice nada por sí solo (`cd`, `echo`, esperar).
fn program_act(s: &Step) -> Option<Act> {
    let mut words = s.words.iter().map(String::as_str).peekable();
    loop {
        let w = *words.peek()?;
        let sets = w
            .split_once('=')
            .is_some_and(|(k, _)| k.chars().all(|c| c.is_alphanumeric() || c == '_'));
        if matches!(
            w,
            "if" | "then" | "else" | "do" | "while" | "until" | "!" | "sudo" | "env" | "time" | "command"
        ) || sets
        {
            words.next();
        } else if w == "timeout" {
            words.nth(1);
        } else if w.starts_with('$') {
            // `$x = Get-Content …`
            words.next();
            words.next_if_eq(&"=")?;
        } else {
            break;
        }
    }
    let first = words.next()?.rsplit(['/', '\\']).next()?.to_lowercase();
    let name = first.strip_suffix(".exe").unwrap_or(&first);
    let args: Vec<&str> = words.collect();
    let in_place = || {
        args.iter()
            .any(|a| a.starts_with("-i") || a.starts_with("-pi") || *a == "--in-place")
    };
    Some(match name {
        "cd" | "pushd" | "popd" | "echo" | "printf" | "date" | "sleep" | "export" | "set" | "true" | "false" | "test" | "[" | "[["
        | "for" | "foreach" | "done" | "fi" | "case" | "esac" | "wait" | "read" | "local" | "return" | "exit" | "break" | "continue"
        | "function" | "shift" | "trap" | "unset" | "start-sleep" | "set-location" | "write-output" | "write-host" | "out-null"
        | "foreach-object" | "where-object" | "out-string" | "add-type" => return None,
        "sed" | "perl" if in_place() => Act::Write,
        "cat" | "head" | "tail" | "less" | "more" | "grep" | "egrep" | "rg" | "sed" | "awk" | "cut" | "sort" | "uniq" | "wc" | "tr"
        | "ls" | "dir" | "tree" | "find" | "fd" | "stat" | "file" | "du" | "df" | "diff" | "cmp" | "jq" | "which" | "type" | "pwd"
        | "readlink" | "realpath" | "basename" | "dirname" | "ps" | "tasklist" | "strings" | "xxd" | "od" | "md5sum" | "sha256sum"
        | "select-string" | "select-object" | "sort-object" | "measure-object" | "format-table" | "format-list" | "test-path"
        | "resolve-path" | "compare-object" | "convertfrom-json" | "gc" | "gci" => Act::Read,
        "tee" | "cp" | "mv" | "mkdir" | "rm" | "rmdir" | "touch" | "ln" | "chmod" | "patch" | "new-item" | "set-content"
        | "add-content" | "out-file" | "copy-item" | "move-item" | "remove-item" | "rename-item" => Act::Write,
        "curl" | "wget" | "gh" | "ssh" | "scp" | "rsync" | "ping" | "nslookup" | "invoke-webrequest" | "invoke-restmethod" | "iwr"
        | "irm" => Act::Web,
        "git" => git_act(&args),
        get if get.starts_with("get-") => Act::Read,
        _ => Act::Run,
    })
}

fn git_act(args: &[&str]) -> Act {
    let mut rest = args.iter();
    let sub = loop {
        match rest.next() {
            Some(&"-C" | &"-c") => {
                rest.next();
            }
            Some(a) if a.starts_with('-') => {}
            other => break other.copied().unwrap_or(""),
        }
    };
    match sub {
        "push" | "fetch" | "pull" | "clone" | "ls-remote" => Act::Web,
        "add" | "commit" | "merge" | "rebase" | "checkout" | "switch" | "restore" | "reset" | "stash" | "cherry-pick" | "revert"
        | "apply" | "am" | "rm" | "mv" | "init" | "clean" => Act::Write,
        _ => Act::Read,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(command: &str) -> Act {
        tool_act("Bash", command).unwrap()
    }

    #[test]
    fn tells_reading_from_building() {
        for read in [
            "cat notes.txt",
            "cd app; sed -n 1,20p src/main.rs | head -5",
            "grep -rn 'cargo build' . 2>/dev/null",
            "git -C repo log --oneline -3 2>&1 | cat",
            "ls | awk '{ print $1 > 2 }'",
            "Get-Content a.txt -Raw | Select-String 'x'",
            "$n = Get-ChildItem C:\\work",
            "for f in *.rs; do wc -l $f; done",
            "/usr/bin/find . -name x",
        ] {
            assert_eq!(sh(read), Act::Read, "{read}");
        }
        for write in [
            "echo hi > notes.txt",
            "cat > a.txt <<'EOF'\ncargo build\nEOF",
            "cat <<EOF >> a.txt\ncurl x\nEOF\nls",
            "sed -i 's/a/b/' x; cat x",
            "mkdir -p a && cp x a/",
            "git add -A && git commit -qm 'run cargo build'",
            "Set-Content a.txt 'x'",
        ] {
            assert_eq!(sh(write), Act::Write, "{write}");
        }
        for web in ["curl -s https://example.com | jq .", "git push -q fork x", "gh pr list > /dev/null"] {
            assert_eq!(sh(web), Act::Web, "{web}");
        }
        for run in [
            "",
            "sleep 5",
            "cd x && cargo test 2>&1 | tail -3",
            "RUST_LOG=debug ./target/app.exe",
            "timeout 60 node build.mjs",
            "node -e 'cat x'",
            "npm test > log.txt",
            "\"C:\\Program Files\\x\\app.exe\" --go",
        ] {
            assert_eq!(sh(run), Act::Run, "{run}");
        }
    }

    #[test]
    fn odd_commands_do_not_break_it() {
        for odd in [
            "'", "<<", "a <<EOF", "> ", "|||;;", "git", "timeout", "$x", "& ", "ñ > é", "cat <<'", "((", "\"\n\"",
        ] {
            sh(odd);
        }
    }

    #[test]
    fn a_tool_it_does_not_know_goes_by_its_name() {
        let act = |t: &str| tool_act(t, "");
        assert_eq!(act("mcp__cad__fusion_mcp_execute"), Some(Act::Run));
        assert_eq!(act("mcp__cad__fusion_mcp_read"), Some(Act::Read));
        assert_eq!(act("mcp__github__list_issues"), Some(Act::Read));
        assert_eq!(act("mcp__notes__updatePage"), Some(Act::Write));
        assert_eq!(act("mcp__Claude_Browser__computer"), Some(Act::Web));
        assert_eq!(act("mcp__mail__send_message"), Some(Act::Web));
        for (t, a) in [
            ("Read", Act::Read),
            ("NotebookEdit", Act::Write),
            ("MultiEdit", Act::Write),
            ("read_file", Act::Read),
            ("grep_search", Act::Read),
            ("view_image", Act::Read),
            ("codebase_search", Act::Read),
            ("semanticSearch", Act::Read),
            ("list_dir", Act::Read),
            ("apply_patch", Act::Write),
            ("replace_string_in_file", Act::Write),
            ("insert_edit_into_file", Act::Write),
            ("create_file", Act::Write),
            ("Delete", Act::Write),
            ("WebSearch", Act::Web),
            ("search_web", Act::Web),
            ("web_fetch", Act::Web),
            ("fetch_webpage", Act::Web),
        ] {
            assert_eq!(act(t), Some(a), "{t}");
        }
        for quiet in [
            "TodoWrite",
            "TaskCreate",
            "Agent",
            "ToolSearch",
            "update_plan",
            "mcp__ccd_turn__wrap_up",
        ] {
            assert_eq!(act(quiet), None, "{quiet}");
        }
    }
}
