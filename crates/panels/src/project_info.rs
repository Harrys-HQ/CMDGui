use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::git::inspect_git_repo;

/// Detected technology stack for a workspace folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectStack {
    Android,
    React,
    Vue,
    Node,
    Rust,
    Python,
    Go,
    DotNet,
    Docker,
    Folder,
}

impl ProjectStack {
    pub fn badge(&self) -> &'static str {
        match self {
            Self::Android => "ANDR",
            Self::React => "REACT",
            Self::Vue => "VUE",
            Self::Node => "NODE",
            Self::Rust => "RUST",
            Self::Python => "PY",
            Self::Go => "GO",
            Self::DotNet => ".NET",
            Self::Docker => "DOCK",
            Self::Folder => "DIR",
        }
    }
}

/// A runnable task or script detected in a workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectTask {
    name: String,
    command: String,
}

impl ProjectTask {
    pub fn new(name: impl Into<String>, command: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            command: command.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn command(&self) -> &str {
        &self.command
    }
}

/// Detected stack, git branch/dirty state, and runnable tasks for a project directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectInfo {
    stack: ProjectStack,
    tasks: Vec<ProjectTask>,
    git_branch: Option<String>,
    git_dirty: bool,
}

impl ProjectInfo {
    pub fn stack(&self) -> ProjectStack {
        self.stack
    }

    pub fn tasks(&self) -> &[ProjectTask] {
        &self.tasks
    }

    pub fn git_branch(&self) -> Option<&str> {
        self.git_branch.as_deref()
    }

    pub fn git_dirty(&self) -> bool {
        self.git_dirty
    }
}

fn script_priority(name: &str) -> u8 {
    match name {
        "build" => 0,
        "dev" => 1,
        "start" => 2,
        "test" => 3,
        "lint" => 4,
        _ => 5,
    }
}

pub fn detect_project_info(root: &Path) -> ProjectInfo {
    if !root.exists() {
        return ProjectInfo {
            stack: ProjectStack::Folder,
            tasks: Vec::new(),
            git_branch: None,
            git_dirty: false,
        };
    }

    let (git_branch, git_dirty) = match inspect_git_repo(root) {
        Ok(snap) => (Some(snap.branch().to_string()), !snap.changes().is_empty()),
        Err(_) => (None, false),
    };

    let (stack, tasks) = detect_stack_and_tasks(root);
    ProjectInfo {
        stack,
        tasks,
        git_branch,
        git_dirty,
    }
}

fn detect_stack_and_tasks(root: &Path) -> (ProjectStack, Vec<ProjectTask>) {
    if root.join("build.gradle.kts").exists()
        || root.join("build.gradle").exists()
        || root.join("settings.gradle.kts").exists()
        || root.join("app").join("build.gradle.kts").exists()
    {
        return (
            ProjectStack::Android,
            vec![
                ProjectTask::new("build", r".\gradlew.bat assembleDevRelease"),
                ProjectTask::new("test", r".\gradlew.bat test"),
            ],
        );
    }

    let pkg_json = root.join("package.json");
    if pkg_json.exists()
        && let Ok(content) = fs::read_to_string(&pkg_json)
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&content)
    {
        let mut stack = ProjectStack::Node;
        let has_dep = |name: &str| -> bool {
            val.get("dependencies")
                .and_then(|d| d.get(name))
                .is_some()
                || val
                    .get("devDependencies")
                    .and_then(|d| d.get(name))
                    .is_some()
        };
        if has_dep("react") || has_dep("next") {
            stack = ProjectStack::React;
        } else if has_dep("vue") || has_dep("nuxt") {
            stack = ProjectStack::Vue;
        }

        let mut tasks = Vec::new();
        if let Some(scripts) = val.get("scripts").and_then(|s| s.as_object()) {
            let mut entries: Vec<(&str, &serde_json::Value)> =
                scripts.iter().map(|(k, v)| (k.as_str(), v)).collect();
            entries.sort_by_key(|(name, _)| (script_priority(name), *name));
            for (name, _) in entries {
                tasks.push(ProjectTask::new(name, format!("npm run {name}")));
            }
        }
        return (stack, tasks);
    }

    if root.join("Cargo.toml").exists() {
        return (
            ProjectStack::Rust,
            vec![
                ProjectTask::new("run", "cargo run"),
                ProjectTask::new("test", "cargo test"),
                ProjectTask::new("build", "cargo build --release"),
            ],
        );
    }

    if root.join("go.mod").exists() {
        return (
            ProjectStack::Go,
            vec![
                ProjectTask::new("run", "go run ."),
                ProjectTask::new("test", "go test ./..."),
            ],
        );
    }

    if root.join("pyproject.toml").exists() || root.join("requirements.txt").exists() {
        return (
            ProjectStack::Python,
            vec![ProjectTask::new("test", "pytest")],
        );
    }

    if let Ok(entries) = fs::read_dir(root) {
        let names: Vec<String> = entries
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(|s| s.to_lowercase()))
            .collect();
        if names.iter().any(|n| n.ends_with(".sln") || n.ends_with(".csproj")) {
            return (
                ProjectStack::DotNet,
                vec![
                    ProjectTask::new("build", "dotnet build"),
                    ProjectTask::new("test", "dotnet test"),
                ],
            );
        }
        if names.iter().any(|n| n == "dockerfile" || n == "docker-compose.yml") {
            return (
                ProjectStack::Docker,
                vec![ProjectTask::new("up", "docker compose up")],
            );
        }
    }

    let _ = BTreeMap::<String, String>::new();
    (ProjectStack::Folder, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_rust_android_and_node_react_projects() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(detect_project_info(dir.path()).stack(), ProjectStack::Folder);

        fs::write(dir.path().join("Cargo.toml"), "[package]\nname=\"demo\"\n").unwrap();
        let rust = detect_project_info(dir.path());
        assert_eq!(rust.stack(), ProjectStack::Rust);
        assert!(rust.tasks().iter().any(|t| t.command() == "cargo test"));

        let android_dir = tempfile::tempdir().expect("android tempdir");
        fs::write(android_dir.path().join("build.gradle.kts"), "").unwrap();
        assert_eq!(
            detect_project_info(android_dir.path()).stack(),
            ProjectStack::Android
        );

        let node_dir = tempfile::tempdir().expect("node tempdir");
        fs::write(
            node_dir.path().join("package.json"),
            r#"{"dependencies":{"react":"19.0.0"},"scripts":{"dev":"vite","build":"vite build","test":"vitest"}}"#,
        )
        .unwrap();
        let react = detect_project_info(node_dir.path());
        assert_eq!(react.stack(), ProjectStack::React);
        assert_eq!(react.tasks().len(), 3);
        assert_eq!(react.tasks()[0].name(), "build");
        assert_eq!(react.tasks()[1].name(), "dev");
        assert_eq!(react.tasks()[2].name(), "test");
    }
}
