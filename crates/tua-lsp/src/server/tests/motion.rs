use super::*;

#[test]
fn motion_inference_distinguishes_limbs_chains_and_springs() {
    let project = TempProject::new("motion-types");
    let source = r#"local follow = Motion.spring2(0, 0)
local x, y = follow:update(0.1)
local arm = IK.twoBone({ upper = 32, lower = 24 })
arm:solve(0, 0, x, y)
local chain = IK.chain({ lengths = { 5, 4 } })
local ax, ay = chain:joint(1)
local rope = Motion.constraints()
local id = rope:add(ax, ay)
local tail = Motion.tail()
tail:pin(1, 2)
local bounce = Motion.bounce()
bounce:update(1 / 60)
local bound = Motion.bob({ y = 1 })
bound:pause()
local grouped = Motion.shake({ group = Motion.group() })
grouped:stop()
follow:setTarget(x, false)
"#;
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send_without_drain(did_open(&uri, source));
    for (id, anchor, expected) in [
        (
            2,
            "follow:",
            &["update", "setTarget", "impulse", "reset"][..],
        ),
        (
            7,
            "Motion.",
            &[
                "spring",
                "spring2",
                "spring3",
                "rope",
                "tail",
                "hair",
                "cloth",
                "constraints",
                "group",
                "shake",
                "bob",
                "damp",
                "decay",
                "squash",
            ][..],
        ),
        (
            8,
            "tail:",
            &["pin", "position", "tip", "release", "update"][..],
        ),
        (
            9,
            "bounce:",
            &["pause", "resume", "reset", "stop", "update"][..],
        ),
        (10, "bound:", &["pause", "resume", "reset", "stop"][..]),
        (11, "grouped:", &["pause", "resume", "reset", "stop"][..]),
        (3, "arm:", &["solve", "joint", "tip"][..]),
        (4, "chain:", &["solve", "joint", "tip"][..]),
        (
            5,
            "rope:",
            &["add", "link", "position", "pin", "release", "step"][..],
        ),
    ] {
        server.send_without_drain(completion_request(id, &uri, source, anchor));
        let response = response_with_id(server.output(), id);
        let items = response["result"]["items"].as_array().unwrap();
        if matches!(anchor, "bound:" | "grouped:") {
            assert!(
                !items.iter().any(|item| item["label"] == "update"),
                "{response}"
            );
        }
        for name in expected {
            assert!(
                items.iter().any(|item| item["label"] == *name),
                "{response}"
            );
        }
    }
    server.send_without_drain(text_document_diagnostic_request(6, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 6);
    assert_eq!(
        diagnostics
            .iter()
            .filter(|item| item["code"] == "TL1100")
            .count(),
        1,
        "{diagnostics:?}"
    );
}
