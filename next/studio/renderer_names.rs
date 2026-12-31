//! The Studio files form one classic script, where redeclaring a function
//! silently replaces the earlier implementation. Top-level declarations in
//! this tree start at column zero. Indented helpers have their own scope.
use std::collections::BTreeMap;

#[derive(Default)]
pub struct RendererNames(BTreeMap<String, String>);

impl RendererNames {
    pub fn add(&mut self, source: &str, script: &str) -> Result<(), String> {
        for (n, line) in script.lines().enumerate() {
            let line = line.strip_prefix("async ").unwrap_or(line);
            let Some(rest) = line.strip_prefix("function ") else {
                continue;
            };
            let Some((name, _)) = rest.trim_start().split_once('(') else {
                continue;
            };
            let name = name.trim();
            if !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_$".contains(&b))
            {
                let loc = format!("{source}:{}", n + 1);
                if let Some(prev) = self.0.insert(name.to_owned(), loc.clone()) {
                    return Err(format!("Renderer function {name} in {loc} hides {prev}"));
                }
            }
        }
        Ok(())
    }
}

pub fn check_sources() -> Result<(), Box<dyn std::error::Error>> {
    let mut paths = std::fs::read_dir("src")?
        .map(|entry| entry.map(|f| f.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    let mut names = RendererNames::default();
    for path in paths {
        if path.extension().is_some_and(|ext| ext == "js") || path.ends_with("index.html") {
            println!("cargo:rerun-if-changed={}", path.display());
            names.add(&path.to_string_lossy(), &std::fs::read_to_string(&path)?)?;
        }
    }
    Ok(())
}
