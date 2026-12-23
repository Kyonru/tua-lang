use super::*;

#[test]
fn no_args_prints_help() {
    assert_eq!(parse_args(Vec::<String>::new()), Ok(CliAction::Help));
}

#[test]
fn help_flag_prints_help() {
    assert_eq!(parse_args(["--help"]), Ok(CliAction::Help));
    assert!(HELP.contains("Commands:"));
}

#[test]
fn command_help_is_contextual() {
    assert_eq!(
        parse_args(["init", "--help"]),
        Ok(CliAction::CommandHelp(CommandName::Init))
    );
    assert!(command_help(CommandName::Init).contains("tua init"));
    assert!(!command_help(CommandName::Init).contains("--strict"));
}

#[test]
fn actions_requires_the_init_subcommand() {
    assert_eq!(
        parse_args(["actions", "init"]),
        Ok(CliAction::Command {
            name: CommandName::Actions,
            options: CommandOptions::default(),
        })
    );
    assert!(parse_args(["actions"]).is_err());
    assert!(parse_args(["actions", "download"]).is_err());
    assert!(parse_args(["actions", "init", "--force"]).is_err());
    assert!(command_help(CommandName::Actions).contains("tua actions init"));
}

#[test]
fn level_new_takes_one_name_and_an_optional_terrain_flag() {
    for (args, terrain) in [
        (&["level", "new", "island"][..], false),
        (&["level", "new", "--terrain", "island"][..], true),
        (&["level", "new", "island", "--terrain"][..], true),
    ] {
        let Ok(CliAction::Command { name, options }) = parse_args(args) else {
            panic!("{args:?}");
        };
        assert_eq!(name, CommandName::Level);
        assert_eq!(options.level.name, "island");
        assert_eq!(options.level.terrain, terrain);
    }
    for args in [
        &["level"][..],
        &["level", "island"],
        &["level", "new"],
        &["level", "new", "--terrain"],
        &["level", "new", "a", "b"],
        &["level", "new", "a", "--force"],
    ] {
        assert!(parse_args(args).is_err(), "{args:?}");
    }
    assert!(command_help(CommandName::Level).contains("tua level new NAME [--terrain]"));
}

#[test]
fn version_flag_prints_version() {
    assert_eq!(parse_args(["--version"]), Ok(CliAction::Version));
    assert!(version_text().starts_with("tua "));
}

#[test]
fn parses_known_commands() {
    let cases = [
        ("init", CommandName::Init),
        ("check", CommandName::Check),
        ("fmt", CommandName::Fmt),
        ("lint", CommandName::Lint),
        ("build", CommandName::Build),
        ("traceback", CommandName::Traceback),
        ("watch", CommandName::Watch),
        ("dev", CommandName::Dev),
        ("lsp", CommandName::Lsp),
        ("api", CommandName::Api),
        ("mcp", CommandName::Mcp),
    ];

    for (raw, expected) in cases {
        assert_eq!(
            parse_args([raw]),
            Ok(CliAction::Command {
                name: expected,
                options: CommandOptions::default(),
            })
        );
    }
}

#[test]
fn api_and_mcp_accept_workspace_and_stdio() {
    for command in ["api", "mcp"] {
        assert_eq!(
            parse_args([command, "--stdio", "--workspace", "example"]),
            Ok(CliAction::Command {
                name: if command == "api" {
                    CommandName::Api
                } else {
                    CommandName::Mcp
                },
                options: CommandOptions {
                    workspace: Some("example".into()),
                    ..CommandOptions::default()
                },
            })
        );
    }
}

#[test]
fn build_accepts_emit_on_error() {
    assert_eq!(
        parse_args(["build", "--emit-on-error"]),
        Ok(CliAction::Command {
            name: CommandName::Build,
            options: CommandOptions {
                emit_on_error: true,
                ..CommandOptions::default()
            },
        })
    );
}

#[test]
fn traceback_accepts_maps_and_input_file() {
    assert_eq!(
        parse_args(["traceback", "--maps", "build", "sentry.txt"]),
        Ok(CliAction::Command {
            name: CommandName::Traceback,
            options: CommandOptions {
                traceback_maps: Some("build".into()),
                traceback_input: Some("sentry.txt".into()),
                ..CommandOptions::default()
            },
        })
    );
}

#[test]
fn traceback_accepts_maps_equals() {
    assert_eq!(
        parse_args(["traceback", "--maps=build"]),
        Ok(CliAction::Command {
            name: CommandName::Traceback,
            options: CommandOptions {
                traceback_maps: Some("build".into()),
                ..CommandOptions::default()
            },
        })
    );
}

#[test]
fn fmt_accepts_check() {
    assert_eq!(
        parse_args(["fmt", "--check"]),
        Ok(CliAction::Command {
            name: CommandName::Fmt,
            options: CommandOptions {
                fmt_check: true,
                ..CommandOptions::default()
            },
        })
    );
}

#[test]
fn lint_accepts_strict() {
    assert_eq!(
        parse_args(["lint", "--strict"]),
        Ok(CliAction::Command {
            name: CommandName::Lint,
            options: CommandOptions {
                lint_strict: true,
                ..CommandOptions::default()
            },
        })
    );
}

#[test]
fn check_accepts_deny_warnings() {
    assert_eq!(
        parse_args(["check", "--deny-warnings"]),
        Ok(CliAction::Command {
            name: CommandName::Check,
            options: CommandOptions {
                deny_warnings: true,
                ..CommandOptions::default()
            },
        })
    );
}

#[test]
fn lsp_accepts_stdio_for_editor_client_compatibility() {
    assert_eq!(
        parse_args(["lsp", "--stdio"]),
        Ok(CliAction::Command {
            name: CommandName::Lsp,
            options: CommandOptions::default(),
        })
    );
}

#[test]
fn other_commands_reject_emit_on_error() {
    let error = parse_args(["check", "--emit-on-error"]).unwrap_err();

    assert!(error.message.contains("only valid"));
}

#[test]
fn other_commands_reject_check() {
    let error = parse_args(["check", "--check"]).unwrap_err();

    assert!(error.message.contains("only valid"));
}

#[test]
fn other_commands_reject_strict() {
    let error = parse_args(["check", "--strict"]).unwrap_err();

    assert!(error.message.contains("only valid"));
}

#[test]
fn other_commands_reject_deny_warnings() {
    let error = parse_args(["lint", "--deny-warnings"]).unwrap_err();

    assert!(error.message.contains("only valid"));
}

#[test]
fn other_commands_reject_maps() {
    let error = parse_args(["build", "--maps", "build"]).unwrap_err();

    assert!(error.message.contains("only valid"));
}

#[test]
fn traceback_rejects_multiple_input_files() {
    let error = parse_args(["traceback", "one.txt", "two.txt"]).unwrap_err();

    assert!(error.message.contains("at most one"));
}

#[test]
fn rejects_unknown_commands() {
    let error = parse_args(["compile"]).unwrap_err();

    assert!(error.message.contains("unknown command"));
}

#[test]
fn rejects_unknown_options() {
    let error = parse_args(["build", "--fast"]).unwrap_err();

    assert!(error.message.contains("unknown option"));
    assert!(error.message.contains("--fast"));
}

#[test]
fn package_accepts_a_target_runtime_name_and_identifier() {
    assert_eq!(
        parse_args([
            "package",
            "--target",
            "macos",
            "--love",
            "/Applications/love.app",
            "--name",
            "Star Dust",
            "--identifier",
            "io.example.stardust",
        ]),
        Ok(CliAction::Command {
            name: CommandName::Package,
            options: CommandOptions {
                package: Box::new(crate::package::PackageOptions {
                    target: crate::package::PackageTarget::Macos,
                    list_targets: false,
                    love: Some("/Applications/love.app".into()),
                    web_player: None,
                    name: Some("Star Dust".to_owned()),
                    identifier: Some("io.example.stardust".to_owned()),
                }),
                ..CommandOptions::default()
            },
        })
    );
    assert!(parse_args(["package", "--target", "linux"]).is_err());
    assert!(parse_args(["package", "--love"]).is_err());
    assert!(parse_args(["build", "--target", "love"]).is_err());
    let web = parse_args(["package", "--target", "web", "--web-player", "/tmp/love.js"])
        .expect("web target and player are accepted");
    let CliAction::Command { options, .. } = web else {
        panic!("expected package command")
    };
    assert_eq!(options.package.target, crate::package::PackageTarget::Web);
    assert_eq!(options.package.web_player, Some("/tmp/love.js".into()));
    let custom = parse_args(["package", "--target", "custom:switch"]).unwrap();
    let CliAction::Command { options, .. } = custom else {
        panic!("expected package command")
    };
    assert_eq!(
        options.package.target,
        crate::package::PackageTarget::Custom("switch".to_owned())
    );
    assert!(parse_args(["package", "--target", "custom:"]).is_err());
    let listed = parse_args(["package", "--list-targets"]).unwrap();
    let CliAction::Command { options, .. } = listed else {
        panic!("expected package command")
    };
    assert!(options.package.list_targets);
}

#[test]
fn dev_can_prepare_hot_reload_without_launching_a_game() {
    let action = parse_args(["dev", "--no-launch"]).unwrap();
    match action {
        CliAction::Command { name, options } => {
            assert_eq!(name, CommandName::Dev);
            assert!(options.dev_no_launch);
        }
        other => panic!("unexpected action: {other:?}"),
    }
    assert!(parse_args(["build", "--no-launch"]).is_err());
}

#[test]
fn test_command_accepts_selection_and_backend_options() {
    let CliAction::Command { name, options } = parse_args([
        "test",
        "spec/math_spec.tua",
        "--busted",
        "tools/busted",
        "--filter",
        "adds",
        "--tags",
        "unit",
        "--lua",
        "luajit",
    ])
    .unwrap() else {
        panic!("expected test command")
    };
    assert_eq!(name, CommandName::Test);
    assert_eq!(options.test.path, Some(PathBuf::from("spec/math_spec.tua")));
    assert_eq!(options.test.busted, Some(PathBuf::from("tools/busted")));
    assert_eq!(options.test.filter.as_deref(), Some("adds"));
    assert_eq!(options.test.tags.as_deref(), Some("unit"));
    assert_eq!(options.test.lua, Some(PathBuf::from("luajit")));
    assert!(parse_args(["test", "--busted"]).is_err());
    assert!(parse_args(["test", "one", "two"]).is_err());
    assert!(parse_args(["build", "--filter", "x"]).is_err());
}

#[test]
fn parses_test_discovery_and_report_options() {
    let CliAction::Command { options, .. } = parse_args(["test", "--list"]).unwrap() else {
        panic!()
    };
    assert!(options.test.list);
    let CliAction::Command { options, .. } =
        parse_args(["test", "--report", "results.json"]).unwrap()
    else {
        panic!()
    };
    assert_eq!(options.test.report, Some(PathBuf::from("results.json")));
    assert!(parse_args(["test", "--report"]).is_err());
    assert!(parse_args(["build", "--list"]).is_err());
}

#[test]
fn parses_test_coverage_destination() {
    let CliAction::Command { options, .. } =
        parse_args(["test", "--coverage", "coverage.json"]).unwrap()
    else {
        panic!("expected test command")
    };
    assert_eq!(options.test.coverage, Some(PathBuf::from("coverage.json")));
    assert!(parse_args(["test", "--coverage"]).is_err());
    assert!(parse_args(["build", "--coverage", "coverage.json"]).is_err());
}

#[test]
fn build_accepts_no_cache_without_changing_other_commands() {
    assert_eq!(
        parse_args(["build", "--no-cache"]),
        Ok(CliAction::Command {
            name: CommandName::Build,
            options: CommandOptions {
                no_cache: true,
                ..CommandOptions::default()
            },
        })
    );
    assert!(parse_args(["check", "--no-cache"]).is_err());
}

#[test]
fn build_report_is_opt_in_and_build_only() {
    let parsed = parse_args(["build", "--build-report", "--no-cache"]).unwrap();
    assert!(
        matches!(parsed, CliAction::Command { name: CommandName::Build, options } if options.build_report && options.no_cache)
    );
    assert!(parse_args(["check", "--build-report"]).is_err());
}

#[test]
fn structured_version_is_explicit_and_rejects_extra_arguments() {
    assert_eq!(
        parse_args(["--version", "--json"]).unwrap(),
        CliAction::VersionJson
    );
    assert_eq!(
        parse_args(["-V", "--json"]).unwrap(),
        CliAction::VersionJson
    );
    assert!(parse_args(["build", "--version", "--json"]).is_err());
    assert!(parse_args(["--version", "--json", "extra"]).is_err());
}

#[test]
fn fmt_accepts_paths_or_stdin_but_not_both() {
    assert!(
        matches!(parse_args(["fmt", "--check", "scripts/smoke.lua", "src/main.tua"]),
        Ok(CliAction::Command { options, .. }) if options.fmt_check && options.fmt_paths.len() == 2)
    );
    assert!(
        matches!(parse_args(["fmt", "--stdin-filepath", "scripts/smoke.lua"]),
        Ok(CliAction::Command { options, .. }) if options.fmt_stdin_filepath == Some("scripts/smoke.lua".into()))
    );
    for args in [
        vec!["fmt", "--stdin-filepath"],
        vec!["fmt", "--stdin-filepath", "a.lua", "b.lua"],
        vec![
            "fmt",
            "--stdin-filepath",
            "a.lua",
            "--stdin-filepath",
            "b.lua",
        ],
        vec!["check", "--stdin-filepath", "a.lua"],
    ] {
        assert!(parse_args(args).is_err());
    }
    assert!(
        matches!(parse_args(["fmt", "--", "-named.lua"]), Ok(CliAction::Command { options, .. }) if options.fmt_paths == vec![std::path::PathBuf::from("-named.lua")])
    );
}
