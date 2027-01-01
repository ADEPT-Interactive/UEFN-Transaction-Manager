//! Public command discovery. Do not advertise the private installer entry point.
use super::{json, Result, Value};

type Command = (&'static str, &'static str, &'static str, &'static str);
const GENERATE: &str =
    "FILE [--target NAME.verse] [--storefront-binding | --no-storefront-binding]";
#[cfg(windows)]
const COMPILE: &str =
    "[discover | status | compile] --project PROJECT.uefnproject [--process-id PID] [--json]";
#[cfg(not(windows))]
const COMPILE:&str="[discover | status | compile] --project PROJECT.uefnproject --wine-prefix PREFIX --process-id PID --log FILE [--json]";

// The final field describes the whole command family, including its most privileged variant.
const COMMANDS:&[Command]=&[
    ("help","[COMMAND] [--json]","List public commands or inspect one command and its effects.","read"),
    ("version","","Print the product version.","read"),
    ("doctor","[FILE]","Check the runtime and optional catalog without probing an editor.","read"),
    ("discover","ROOT [--target NAME.verse]","Find project descriptors and managed files under a selected root.","read"),
    ("inspect","FILE","Summarize a managed file or JSON catalog.","read"),
    ("export","FILE","Print the original catalog as JSON.","read"),
    ("validate","FILE","Read issues and warnings. Check the valid field in the response.","read"),
    ("templates","","List the five offer templates and their starting values.","read"),
    ("template-preview","FILE REQUEST.json","Preview one starter offer with its proposed changes and validation.","preview"),
    ("lab","audit | preview | simulate | matrix | record | record_matrix | check  FILE [SCENARIO_OR_SUITE.json] [--patch OPERATIONS.json] [--fail-on-change]","Audit an economy, simulate a scenario or record a local test. record_matrix captures selected passing cases as a suite. Check compares a saved suite. With --patch it tests proposed operations in memory. Use --fail-on-change with check for exit 1 on changed or unavailable tests. No player or payment access.","preview"),
    ("diff","BEFORE AFTER","Compare catalog fields and generated Verse.","preview"),
    ("batch","FILE REQUEST.json","Preview an explicit batch of price changes.","preview"),
    ("patch","FILE OPS.json","Check proposed native operations and return the resulting draft.","preview"),
    ("rename","FILE ID NAME","Preview a new display name while preserving the published key.","preview"),
    ("repair-preview","FILE FIX.json","Check a targeted repair to an invalid listing.","preview"),
    ("generate",GENERATE,"Return complete managed Verse in the response. No compilation.","preview"),
    ("integration",GENERATE,"Describe generated API names, bindings and device wiring.","preview"),
    ("verse-preview","FILE","Inspect the generator inputs and selected Verse excerpts.","preview"),
    ("migration-parity","REQUEST.json","Check identity and behavior evidence without authorizing a migration.","preview"),
    ("migration-preview","FILE REQUEST.json","Review an existing-project adoption request against the selected source.","preview"),
    ("mcp","FILE [--export NEW.json]","Serve local stdio. Only the optional, preselected new file can be written after proposal review.","optional-export"),
    ("sync","plan|apply|rollback MANAGED.verse OPS.json BACKUP.utmbak","Plan first. Apply and rollback operate on the selected source and recovery file.","project"),
    ("undo-initial","MANAGED.verse RECOVERY","Return a verified first managed save to its prior absent state. Keep the recovery copy.","project"),
    ("migrate","plan|apply|rollback FILE SNAPSHOT [PREFS]","Plan first. Apply creates the snapshot and rollback removes only an exact match.","local-files"),
    #[cfg(feature="packages")]
    ("skill","inspect CLIENT | read DOCUMENT | install|update|restore|remove CLIENT --review PIN","Manage local guides for codex, claude or cursor. Review each change before committing it.","local-files"),
    #[cfg(feature="packages")]
    ("update","inspect FOLDER PIN | stage FOLDER PIN --confirm | status | select|rollback PIN HEAD --confirm","Inspect a local package. Staging and selection require explicit confirmation. No download.","local-files"),
    #[cfg(feature="handoff")]
    ("handoff","prepare|verify ROOT SOURCE PREFS LEGACY [--saved-binding GENERATION for verify only] | status|rollback ROOT | recover ROOT NEW_DIRECTORY","Protect original files during an explicit 4.x transition. Use only with a dedicated recovery directory.","local-files"),
    ("editor-log","LOG","Read the latest editor lifecycle hint from one log.","read"),
    ("compile-report","STREAM","Decode a saved Workflow response.","read"),
    ("preflight","LOCAL REPORTED [PREFIX]","Compare two Content paths. A match grants no editor permission.","read"),
    ("wine-path","PREFIX WINDOWS_PATH","Resolve a path using a selected Wine prefix.","read"),
    ("verse-compile",COMPILE,"Diagnose the selected project. Only compile requests a build in a verified editor.","editor"),
    #[cfg(windows)]
    ("workflow","status|compile PROJECT.uefnproject","Check Windows Workflow or request a build in the verified editor.","editor"),
    #[cfg(windows)]
    ("verify-texture","PROJECT.uefnproject FOLDER.NAME","Check a texture against the selected Windows editor.","editor"),
    #[cfg(target_os="linux")]
    ("wine-workflow","status|compile PROJECT.uefnproject PREFIX PID LOG","Experimental. Check the selected Wine-hosted editor or request a build.","editor"),
    #[cfg(target_os="linux")]
    ("wine-verify-texture","PROJECT.uefnproject PREFIX PID LOG FOLDER.NAME","Experimental. Verify a texture through the selected Wine-hosted editor.","editor"),
];

fn entry(row: &Command) -> Value {
    let (name, arguments, description, effect) = row;
    json!({"name":name,"arguments":arguments,"description":description,"effect":effect})
}
fn render(key: Option<&str>, as_json: bool) -> Result<String> {
    let selected: Vec<_> = COMMANDS
        .iter()
        .filter(|c| key.is_none_or(|k| k == c.0))
        .collect();
    if selected.is_empty() {
        return Err("Unknown public command. Run utm help for a list.".into());
    }
    if as_json {
        return Ok(json!({"format":"utm.commands.1","version":env!("CARGO_PKG_VERSION"),"platform":std::env::consts::OS,
            "commands":selected.into_iter().map(entry).collect::<Vec<_>>()}).to_string());
    }
    if let Some(name) = key {
        let (_, usage, summary, effect) = selected[0];
        return Ok(format!(
            "{}\n\n{summary}\nEffect   {effect}",
            format!("utm {name} {usage}").trim_end()
        ));
    }
    let mut out=format!("UEFN Transaction Manager {}\n\nutm COMMAND [ARGUMENTS]\nUse utm help COMMAND for syntax or utm help --json for machine-readable discovery.\n",env!("CARGO_PKG_VERSION"));
    for (category, title) in [
        ("read", "Explore"),
        ("preview", "Preview changes and run local tests"),
        ("optional-export", "Connect an agent"),
        ("project", "Change a project"),
        ("local-files", "Manage local files"),
        ("editor", "Contact a verified editor"),
    ] {
        out.push_str(&format!("\n{title}\n"));
        for (name, _, summary, _) in selected.iter().filter(|c| c.3 == category) {
            out.push_str(&format!("  {name:19} {summary}\n"));
        }
    }
    Ok(out.trim_end().to_owned())
}
pub fn run(args: &[String]) -> Result<()> {
    let (args, as_json) = if args.last().is_some_and(|s| s == "--json") {
        (&args[..args.len() - 1], true)
    } else {
        (args, false)
    };
    let key = match args {
        [] => None,
        [cmd] if cmd == "help" || cmd == "--help" || cmd == "-h" => None,
        [cmd, topic] if cmd == "help" => Some(topic.as_str()),
        [cmd, flag] if flag == "--help" => Some(cmd.as_str()),
        _ => return Err("Use utm help [COMMAND] [--json].".into()),
    };
    println!("{}", render(key, as_json)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_formats_list_public_commands_once() -> Result<()> {
        let text = render(None, false)?;
        let all: Value = serde_json::from_str(&render(None, true)?)?;
        let mut seen = std::collections::HashSet::new();
        for (name, _, description, _) in COMMANDS {
            assert!(seen.insert(name));
            assert!(text.contains(name) && text.contains(description));
            assert!(render(Some(name), false)?.contains(description));
        }
        assert_eq!(seen.len(), all["commands"].as_array().unwrap().len());
        assert!(!text.contains("private-setup"));
        assert!(render(Some("unknown"), true).is_err());
        Ok(())
    }
}
