//! Workspace path confinement (`PI-6`).
//!
//! Every path a tool receives is resolved through [`Workspace::resolve`], which
//! returns a canonical absolute path inside the workspace root or refuses:
//!
//! * each existing component is canonicalized by the OS as the walk proceeds,
//!   which resolves symlinks, Windows junctions, 8.3 short names, and letter
//!   case, and makes `..` mean the real parent;
//! * the rest of the path (parts that do not exist yet, for new files) may not
//!   contain `..`, alternate data streams (`:`), Windows device names, or names
//!   ending in a dot or space (Windows silently strips those);
//! * UNC paths (`\\server\share`), device paths (`\\.\`), and drive-relative
//!   paths (`C:foo`) are refused before touching the file system, so resolving a
//!   path never contacts a network share;
//! * the result must be the root or below it, compared component by component.
//!
//! Any resolution error fails closed. Protected-path approval (`.git/**`,
//! `.env*`, ...) is the policy engine's job (PB-016), not this module's.

use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Why a path was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfineError {
    /// The path is empty or contains a NUL byte.
    Invalid(String),
    /// The path resolves outside the workspace root, or is a form that is
    /// never allowed (UNC, device, drive-relative).
    OutsideWorkspace(String),
    /// The file system could not resolve the path.
    Io(String),
}

impl fmt::Display for ConfineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfineError::Invalid(p) => write!(f, "invalid path: {p}"),
            ConfineError::OutsideWorkspace(p) => {
                write!(f, "path is outside the workspace: {p}")
            }
            ConfineError::Io(e) => write!(f, "could not resolve path: {e}"),
        }
    }
}

impl std::error::Error for ConfineError {}

/// A workspace root that paths are confined to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// A workspace rooted at `root`, which must exist and be a directory.
    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = std::fs::canonicalize(root.as_ref())?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("workspace root is not a directory: {}", root.display()),
            ));
        }
        Ok(Self { root })
    }

    /// The canonical root (on Windows, in `\\?\` form).
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The root without the Windows `\\?\` prefix, for child processes and
    /// display; programs such as PowerShell do not accept verbatim paths as a
    /// working directory.
    pub fn display_root(&self) -> PathBuf {
        strip_verbatim(&self.root)
    }

    /// `path` relative to the root with `/` separators (`.` for the root), for
    /// tool output. Paths outside the root are shown in full.
    pub fn relative(&self, path: &Path) -> String {
        match path.strip_prefix(&self.root) {
            Ok(rel) if rel.as_os_str().is_empty() => ".".to_string(),
            Ok(rel) => rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/"),
            Err(_) => strip_verbatim(path).display().to_string(),
        }
    }

    /// Resolve `input` (relative to the root, or absolute) to a canonical path
    /// inside the workspace. See the module documentation for the rules.
    pub fn resolve(&self, input: &str) -> Result<PathBuf, ConfineError> {
        if input.trim().is_empty() || input.contains('\0') {
            return Err(ConfineError::Invalid(input.to_string()));
        }
        let outside = || ConfineError::OutsideWorkspace(input.to_string());
        if input.starts_with("\\\\") || input.starts_with("//") {
            return Err(outside());
        }
        let given = Path::new(input);
        if let Some(Component::Prefix(_)) = given.components().next() {
            // A prefix without a root separator (`C:foo`) is relative to that
            // drive's current directory: never allowed.
            if !given.has_root() {
                return Err(outside());
            }
        }
        // Walk the components, canonicalizing after each existing one so links,
        // junctions, short names, and case are resolved as the OS sees them and
        // `..` always means the real parent. Once a component does not exist,
        // the rest are new names and are only checked lexically.
        let mut current = if given.has_root() {
            let anchor: PathBuf = given
                .components()
                .take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
                .collect();
            std::fs::canonicalize(&anchor).map_err(|e| ConfineError::Io(e.to_string()))?
        } else {
            self.root.clone()
        };
        let mut missing = false;
        for component in given.components() {
            match component {
                Component::Prefix(_) | Component::RootDir | Component::CurDir => {}
                Component::ParentDir => {
                    if missing || !current.pop() {
                        return Err(outside());
                    }
                }
                Component::Normal(name) => {
                    let text = name.to_string_lossy();
                    let next = current.join(name);
                    if !missing && std::fs::symlink_metadata(&next).is_ok() {
                        current = std::fs::canonicalize(&next)
                            .map_err(|e| ConfineError::Io(e.to_string()))?;
                    } else if is_plain_new_name(&text) {
                        missing = true;
                        current = next;
                    } else {
                        return Err(ConfineError::Invalid(input.to_string()));
                    }
                }
            }
        }
        if current.starts_with(&self.root) {
            Ok(current)
        } else {
            Err(outside())
        }
    }
}

/// Whether `name` may be created as a new path component.
fn is_plain_new_name(name: &str) -> bool {
    if name.is_empty() || name == ".." || name.contains(':') {
        return false;
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.len() == 4
        && stem.as_bytes()[3].is_ascii_digit());
    !device
}

/// Remove a Windows `\\?\` prefix from a drive path (`\\?\C:\x` → `C:\x`).
fn strip_verbatim(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    //! A temporary directory removed on drop, for tests.

    use std::path::{Path, PathBuf};

    pub struct TempDir(PathBuf);

    impl TempDir {
        pub fn new(name: &str) -> Self {
            use rand::RngCore;
            let path = std::env::temp_dir().join(format!(
                "catalysta-{name}-{:016x}",
                rand::thread_rng().next_u64()
            ));
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        pub fn path(&self) -> &Path {
            &self.0
        }

        pub fn write(&self, rel: &str, content: &str) -> PathBuf {
            let path = self.0.join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create parent");
            }
            std::fs::write(&path, content).expect("write file");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            // Junctions are removed as directories without following them.
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::TempDir;
    use super::*;

    fn setup() -> (TempDir, TempDir, Workspace) {
        let root = TempDir::new("ws");
        root.write("src/lib.rs", "fn main() {}");
        root.write("README.md", "hi");
        let outside = TempDir::new("outside");
        outside.write("secret.txt", "secret");
        let ws = Workspace::new(root.path()).unwrap();
        (root, outside, ws)
    }

    fn is_outside(result: Result<PathBuf, ConfineError>) -> bool {
        matches!(result, Err(ConfineError::OutsideWorkspace(_)))
    }

    #[test]
    fn resolves_existing_and_new_paths_inside() {
        let (_root, _out, ws) = setup();
        let lib = ws.resolve("src/lib.rs").unwrap();
        assert!(lib.starts_with(ws.root()));
        assert_eq!(ws.relative(&lib), "src/lib.rs");
        let new = ws.resolve("src/new/dir/file.rs").unwrap();
        assert_eq!(ws.relative(&new), "src/new/dir/file.rs");
        assert_eq!(ws.relative(&ws.resolve(".").unwrap()), ".");
        assert_eq!(
            ws.relative(&ws.resolve("./src/./lib.rs").unwrap()),
            "src/lib.rs"
        );
    }

    #[test]
    fn dot_dot_inside_the_root_is_allowed_and_escapes_are_refused() {
        let (_root, _out, ws) = setup();
        assert_eq!(
            ws.relative(&ws.resolve("src/../README.md").unwrap()),
            "README.md"
        );
        assert!(is_outside(ws.resolve("..")));
        assert!(is_outside(ws.resolve("../secret.txt")));
        assert!(is_outside(ws.resolve("src/../../x")));
        assert!(is_outside(ws.resolve("missing/../../x")));
        assert!(is_outside(ws.resolve("new/../../../x")));
    }

    #[test]
    fn absolute_paths_are_allowed_only_inside() {
        let (_root, out, ws) = setup();
        let inside = ws.display_root().join("README.md");
        assert!(ws.resolve(&inside.to_string_lossy()).is_ok());
        let secret = out.path().join("secret.txt");
        assert!(is_outside(ws.resolve(&secret.to_string_lossy())));
        let verbatim = std::fs::canonicalize(&secret).unwrap();
        assert!(is_outside(ws.resolve(&verbatim.to_string_lossy())));
    }

    #[test]
    fn unc_device_and_drive_relative_forms_are_refused() {
        let (_root, _out, ws) = setup();
        for p in [
            r"\\server\share\file",
            "//server/share/file",
            r"\\.\PhysicalDrive0",
            r"\\?\UNC\server\share",
        ] {
            assert!(is_outside(ws.resolve(p)), "{p}");
        }
        if cfg!(windows) {
            assert!(is_outside(ws.resolve("C:foo")));
        }
    }

    #[test]
    fn unsafe_new_names_are_refused() {
        let (_root, _out, ws) = setup();
        for p in [
            "src/file.txt:stream",
            "src/CON",
            "src/nul.txt",
            "src/COM1",
            "src/trailing.",
            "src/trailing ",
        ] {
            assert!(
                matches!(ws.resolve(p), Err(ConfineError::Invalid(_))),
                "{p}"
            );
        }
        assert!(matches!(ws.resolve(""), Err(ConfineError::Invalid(_))));
        assert!(matches!(ws.resolve("a\0b"), Err(ConfineError::Invalid(_))));
        assert!(ws.resolve("src/console.rs").is_ok());
        assert!(ws.resolve("src/COM10.txt").is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn letter_case_is_resolved_on_windows() {
        let (_root, _out, ws) = setup();
        assert_eq!(
            ws.relative(&ws.resolve("SRC/LIB.RS").unwrap()),
            "src/lib.rs"
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_junction_to_outside_is_refused() {
        let (root, out, ws) = setup();
        let link = root.path().join("escape");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(out.path())
            .output()
            .expect("run mklink");
        assert!(status.status.success(), "mklink /J failed: {status:?}");
        assert!(is_outside(ws.resolve("escape/secret.txt")));
        assert!(is_outside(ws.resolve("escape/new.txt")));
        assert!(is_outside(ws.resolve("escape")));
        // Remove the junction itself before the temp dirs are dropped.
        std::fs::remove_dir(&link).unwrap();
    }

    /// Skip a test this machine cannot run, unless
    /// `CATALYSTA_REQUIRE_CONFINEMENT_TESTS` is set (CI sets it, so a
    /// runner that cannot create symlinks or 8.3 names fails instead of
    /// passing without testing anything; K-025).
    fn skip(reason: &str) {
        if std::env::var_os("CATALYSTA_REQUIRE_CONFINEMENT_TESTS").is_some() {
            panic!("required test cannot run here: {reason}");
        }
        eprintln!("skipped: {reason}");
    }

    #[test]
    fn a_symlink_to_outside_is_refused() {
        let (root, out, ws) = setup();
        let link = root.path().join("link.txt");
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(out.path().join("secret.txt"), &link);
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(out.path().join("secret.txt"), &link);
        if made.is_err() {
            // Creating symlinks on Windows needs Developer Mode or admin rights.
            skip(&format!("cannot create symlinks here ({made:?})"));
            return;
        }
        assert!(is_outside(ws.resolve("link.txt")));
    }

    #[cfg(windows)]
    #[test]
    fn short_names_resolve_to_their_long_form() {
        let (root, out, ws) = setup();
        root.write("a long directory name/file.txt", "x");
        std::fs::create_dir_all(out.path().join("another long name")).unwrap();
        let short = |p: &Path| -> Option<String> {
            // `raw_arg`: `arg` would escape the inner quotes as `\"`, which
            // cmd does not understand, so the path never resolved and the
            // test always reported 8.3 names as disabled (K-025).
            use std::os::windows::process::CommandExt;
            let output = std::process::Command::new("cmd")
                .raw_arg(format!("/C for %I in (\"{}\") do @echo %~sI", p.display()))
                .output()
                .ok()?;
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            (text.contains('~')).then_some(text)
        };
        let inside = ws.display_root().join("a long directory name");
        let Some(inside_short) = short(&inside) else {
            skip("8.3 names are disabled on this volume");
            return;
        };
        let resolved = ws.resolve(&format!("{inside_short}\\file.txt")).unwrap();
        assert_eq!(ws.relative(&resolved), "a long directory name/file.txt");
        if let Some(outside_short) = short(&out.path().join("another long name")) {
            assert!(is_outside(ws.resolve(&outside_short)));
        }
    }

    #[test]
    fn a_missing_root_is_an_error() {
        assert!(Workspace::new(std::env::temp_dir().join("catalysta-no-such-root-x")).is_err());
    }
}
