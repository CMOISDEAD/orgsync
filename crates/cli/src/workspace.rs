use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct LocalFile {
    pub path: String,
    pub text: String,
}

pub fn scan(root: &Path, warnings: &mut Vec<String>) -> Result<Vec<LocalFile>> {
    fs::create_dir_all(root).with_context(|| format!("creating {}", root.display()))?;
    let mut files = Vec::new();
    visit(root, root, &mut files, warnings)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn visit(
    root: &Path,
    dir: &Path,
    files: &mut Vec<LocalFile>,
    warnings: &mut Vec<String>,
) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            visit(root, &path, files, warnings)?;
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "org") {
            let relative = relative_path(root, &path);
            match fs::read_to_string(&path) {
                Ok(text) => files.push(LocalFile {
                    path: relative,
                    text,
                }),
                Err(error) => warnings.push(format!("skipped {relative}: {error}")),
            }
        }
    }
    Ok(())
}

pub fn read(root: &Path, relative: &str) -> Result<Option<String>> {
    match fs::read_to_string(root.join(relative)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("reading {relative}")),
    }
}

pub fn write(root: &Path, relative: &str, text: &str) -> Result<()> {
    let target = root.join(relative);
    let parent = target.parent().unwrap_or(root);
    fs::create_dir_all(parent)?;
    let file_name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = parent.join(format!(".{file_name}.orgsync-tmp"));
    fs::write(&temporary, text)?;
    fs::rename(&temporary, &target).with_context(|| format!("writing {relative}"))?;
    Ok(())
}

pub fn remove(root: &Path, relative: &str) -> Result<()> {
    match fs::remove_file(root.join(relative)) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("removing {relative}"))
        }
        _ => Ok(()),
    }
}

fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
