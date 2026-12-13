use super::*;
use crate::{DiagnosticCode, LuaLineProvenance, SourceSpan};

#[test]
fn snapshot_type_aliases_emit_no_runtime_code() {
    let emitted = emit_tua_source(
        "src/types.tua",
        r#"
type Vec2 = {
  x: number,
  y: number,
}
type MaybeNumber = number | nil
"#,
    )
    .expect("type-only source should emit");

    assert_eq!(emitted, "");
}

#[test]
fn snapshot_type_only_modules_emit_no_runtime_imports_or_exports() {
    let emitted = emit_tua_source(
        "src/rooms.tua",
        r#"import type Shared from "./shared"
export type Room = { owner: Shared.Player }
"#,
    )
    .expect("type module should emit");

    assert_eq!(emitted, "");
}

#[test]
fn protocols_erase_to_ordinary_classes_and_keep_virtual_colon_dispatch() {
    let emitted = emit_tua_source(
        "src/protocol_dispatch.tua",
        r#"import type { Tickable } from "./contracts"

final class Particle implements Tickable {
  ticks: number = 0

  tick(dt: number): nil {
    self.ticks += dt
  }
}

local function update(value: Tickable, dt: number): nil
  value:tick(dt)
end

local particle = Particle.new()
update(particle, 0.5)
return particle
"#,
    )
    .expect("protocol-based code should lower to ordinary Lua classes and calls");

    assert!(!emitted.contains("import type"));
    assert!(!emitted.contains("Tickable"));
    assert!(!emitted.contains("implements"));
    assert!(emitted.contains("local Particle = {}"));
    assert!(emitted.contains("Particle.__index = Particle"));
    assert!(emitted.contains("local function Particle_tick(self, dt)"));
    assert!(emitted.contains("value:tick(dt)"));
    assert!(emitted.contains("local function update(value, dt)"));
}

#[test]
fn snapshot_enums_emit_no_runtime_code() {
    let emitted = emit_tua_source(
        "src/enums.tua",
        r#"
enum FilterMode
  "linear"
  "nearest"
end
"#,
    )
    .expect("enum-only source should emit");

    assert_eq!(emitted, "");
}

#[test]
fn snapshot_erases_annotations_on_locals_without_values() {
    // The erased annotation's line break and comment stay after the name;
    // dropping them fused the name with the next statement.
    let emitted = emit_tua_source(
        "src/locals.tua",
        "local shader: any\nlocal count: number -- set in load\nlocal a, b: string\ndo local inner: any end\nprint(shader, count, a, b)\n",
    )
    .expect("annotated locals without values should emit");

    assert_eq!(
        emitted,
        "local shader\nlocal count -- set in load\nlocal a, b\ndo local inner end\nprint(shader, count, a, b)\n"
    );
}

#[test]
fn snapshot_erases_local_annotations() {
    let emitted = emit_tua_source(
        "src/locals.tua",
        r#"
type Player = {
  hp: number,
}

local score: number = 0
local title: string = "Arena"
local current: Player | nil = nil

return score
"#,
    )
    .expect("annotated locals should emit");

    assert_eq!(
        emitted,
        r#"local score = 0
local title = "Arena"
local current = nil

return score
"#
    );
}

#[test]
fn function_header_comments_survive_annotation_erasure() {
    for (source, expected) in [
        (
            "local function f(x: number) -- hello\n return x\nend\n",
            "local function f(x) -- hello\n return x\nend\n",
        ),
        (
            "function f(x: number) -- tua-ignore-line TL5006\r\n return x\r\nend\r\n",
            "function f(x) -- tua-ignore-line TL5006\r\n return x\r\nend\n",
        ),
        (
            "local f = function(x: number) --[[hello]] return x end\n",
            "local f = function(x) --[[hello]] return x end\n",
        ),
        (
            "local function f(x: number): number -- hello\n return x\nend\n",
            "local function f(x) -- hello\n return x\nend\n",
        ),
        (
            "local function f(x: number): (number, string) --[=[hello]=]\n return x, 'ok'\nend\n",
            "local function f(x) --[=[hello]=]\n return x, 'ok'\nend\n",
        ),
    ] {
        let emitted = emit_tua_source("src/comments.tua", source).expect(source);
        assert_eq!(emitted, expected, "{source}");
        crate::parse_raw_lua_source("comments.lua", emitted).expect("Lua 5.1 output");
    }
}

#[test]
fn snapshot_erases_function_annotations() {
    let emitted = emit_tua_source(
        "src/functions.tua",
        r#"
type Player = {
  hp: number,
}

local function damage(player: Player, amount: number): Player
  player.hp = player.hp - amount
  return player
end

function heal(player: Player, amount: number): Player
  player.hp = player.hp + amount
  return player
end
"#,
    )
    .expect("annotated functions should emit");

    assert_eq!(
        emitted,
        r#"local function damage(player, amount)
  player.hp = player.hp - amount
  return player
end

function heal(player, amount)
  player.hp = player.hp + amount
  return player
end
"#
    );
}

#[test]
fn generic_function_header_comments_survive_type_erasure() {
    let emitted = emit_tua_source(
        "src/generic_comments.tua",
        r#"local function identity< -- binder-comment
T -- parameter-comment
>(value: T): T
  return value
end
print(identity(42))
"#,
    )
    .expect("comments in generic binders should survive Lua lowering");

    assert_eq!(emitted.matches("-- binder-comment").count(), 1, "{emitted}");
    assert_eq!(
        emitted.matches("-- parameter-comment").count(),
        1,
        "{emitted}"
    );
    assert!(
        !emitted.contains("<T>"),
        "generic syntax must still erase: {emitted}"
    );
    crate::parse_raw_lua_source("generic_comments.lua", emitted)
        .expect("comment-preserving generic erasure should remain valid Lua 5.1");
}

#[test]
fn generic_protocol_bound_comments_survive_type_erasure() {
    let emitted = emit_tua_source(
        "src/generic_bound_comments.tua",
        r#"protocol Runnable {
  run(): nil
}
local function identity<T: Runnable -- bound-comment, >
>(value: T): T
  return value
end
print(identity({ run = function(self) end }))
"#,
    )
    .expect("comments in generic protocol bounds should survive Lua lowering");

    assert_eq!(
        emitted.matches("-- bound-comment, >").count(),
        1,
        "{emitted}"
    );
    assert!(
        !emitted.contains("<T:"),
        "generic syntax must erase: {emitted}"
    );
    crate::parse_raw_lua_source("generic_bound_comments.lua", emitted)
        .expect("comment-preserving protocol-bound erasure should remain Lua 5.1");
}

#[test]
fn generic_protocol_bound_comments_between_tokens_survive_type_erasure() {
    let emitted = emit_tua_source(
        "src/generic_bound_comments.tua",
        r#"protocol Runnable {
  run(): nil
}
local function before_colon<T -- before-colon
: Runnable>(value: T): T
  return value
end
local function after_colon<U: -- after-colon
Runnable>(value: U): U
  return value
end
print(before_colon({ run = function(self) end }))
print(after_colon({ run = function(self) end }))
"#,
    )
    .expect("comments between generic bound tokens should survive Lua lowering");

    for comment in ["-- before-colon", "-- after-colon"] {
        assert_eq!(emitted.matches(comment).count(), 1, "{emitted}");
    }
    assert!(
        !emitted.contains("<T"),
        "generic syntax must erase: {emitted}"
    );
    assert!(
        !emitted.contains("<U"),
        "generic syntax must erase: {emitted}"
    );
    crate::parse_raw_lua_source("generic_bound_comments.lua", emitted)
        .expect("comment-preserving generic-bound erasure should remain valid Lua 5.1");
}

#[test]
fn generic_class_bound_comments_survive_type_erasure() {
    let emitted = emit_tua_source(
        "src/generic_class_bound_comments.tua",
        r#"protocol Runnable {
  run(): nil
}
final class Box<
  T -- binder-comment with >
  : -- bound-comment with , and >
  Runnable -- trailing-comment with , and >
> {
  value: T

  init(value: T) {
    self.value = value
  }
}
local box = Box.new({ run = function(self) end })
print(box.value)
"#,
    )
    .expect("comments in generic class bounds should survive Lua lowering");

    for comment in [
        "-- binder-comment",
        "-- bound-comment",
        "-- trailing-comment",
    ] {
        assert_eq!(emitted.matches(comment).count(), 1, "{emitted}");
    }
    assert!(
        !emitted.contains("class Box<"),
        "class syntax must erase: {emitted}"
    );
    crate::parse_raw_lua_source("generic_class_bound_comments.lua", emitted)
        .expect("comment-preserving generic class erasure should remain valid Lua 5.1");
}

#[test]
fn snapshot_erases_native_array_annotations_from_aliases_locals_and_functions() {
    let emitted = emit_tua_source(
        "src/actors.tua",
        r#"
type Actor = {
  name: string,
}
type Actors = Actor[]

local function keep(values: Actor[]): Actor[]
  return values
end

local function mixed(): (Actor | string)[]
  return {}
end

local function records(): { name: string }[]
  return {}
end

local actors: Actor[] = {}
return keep(actors)
"#,
    )
    .expect("native array annotations should emit as ordinary Lua");

    assert_eq!(
        emitted,
        r#"local function keep(values)
  return values
end

local function mixed()
  return {}
end

local function records()
  return {}
end

local actors = {}
return keep(actors)
"#
    );
    crate::parse_raw_lua_source("build/actors.lua", emitted)
        .expect("native array annotations must erase to Lua 5.1");
}

#[test]
fn snapshot_erases_anonymous_function_annotations() {
    let emitted = emit_tua_source(
        "src/functions.tua",
        r#"
local callbacks = {
  add = function(self: any, amount: number): number
    self.count = self.count + amount
    return self.count
  end,
}
"#,
    )
    .expect("annotated anonymous functions should emit");

    assert_eq!(
        emitted,
        r#"local callbacks = {
  add = function(self, amount)
    self.count = self.count + amount
    return self.count
  end,
}
"#
    );
}

#[test]
fn snapshot_lowers_runtime_is_checks_to_lua_type_and_metatable_checks() {
    let emitted = emit_tua_source(
        "src/runtime_is.tua",
        r#"
type UserId = number

local Player = {
  health = 0,
}
Player.__index = Player

if value is string then
  print(value)
end

if value is UserId then
  print(value)
end

if value is Player then
  value.health = value.health - 1
end
"#,
    )
    .expect("runtime is checks should emit");

    assert_eq!(
        emitted,
        r#"local Player = {
  health = 0,
}
Player.__index = Player

if type(value) == "string" then
  print(value)
end

if type(value) == "number" then
  print(value)
end

if getmetatable(value) == Player then
  value.health = value.health - 1
end
"#
    );
}

#[test]
fn unsupported_runtime_is_target_emits_diagnostic() {
    let diagnostics = emit_tua_source(
        "src/runtime_is.tua",
        r#"
if value is Array<string> then
  print(value)
end
"#,
    )
    .expect_err("unsupported runtime is target should not lower");

    assert_eq!(
        diagnostics[0].code,
        Some(DiagnosticCode::TYPE_UNSUPPORTED_RUNTIME_CHECK)
    );
    assert!(diagnostics[0].format_cli().contains("error TL1007"));
}

#[test]
fn runtime_is_target_must_be_visible_at_check_site() {
    let diagnostics = emit_tua_source(
        "src/runtime_is_scope.tua",
        r#"
if value is Player then
  print(value)
end

local Player = {}
"#,
    )
    .expect_err("runtime is target declared after the check should not lower");

    assert_eq!(
        diagnostics[0].code,
        Some(DiagnosticCode::TYPE_UNSUPPORTED_RUNTIME_CHECK)
    );
}

#[test]
fn snapshot_lowers_classes_to_optimized_metatable_lua() {
    let emitted = emit_tua_source(
        "src/classes.tua",
        r#"
open class Entity {
  x: number
  y: number

  init(x: number, y: number) {
    self.x = x
    self.y = y
  }

  update(dt: number) {
  }

  move(dx: number) {
    self.x += dx
  }
}

final class Particle extends Entity {
  speed: number = 120

  init(x: number, y: number) {
    super(x, y)
  }

  override final update(dt: number) {
    self.x += self.speed * dt
  }
}

local particle = Particle.new(1, 2)
particle.update(0.1)
particle:update(0.2)
particle.move(1)
particle:move(2)
local entity = Entity.new(0, 0)
entity.update(0.25)
entity:update(0.3)

if particle is Entity then
  particle.x = 3
end
"#,
    )
    .expect("class syntax should emit optimized Lua");

    assert!(emitted.contains("Entity.__type_id = 1"));
    assert!(emitted.contains(
        "Particle.__is = {\n  [1] = true,\n  [Entity] = true,\n  [2] = true,\n  [Particle] = true,\n}"
    ));
    assert!(emitted.contains("local function Particle_update(self, dt)"));
    assert!(emitted.contains(
        "return setmetatable({\n    x = x,\n    y = y,\n    speed = 120,\n  }, Particle)"
    ));
    assert!(emitted.contains("Particle_update(particle, 0.1)"));
    assert!(emitted.contains("Particle_update(particle, 0.2)"));
    assert!(emitted.contains("Entity_move(particle, 1)"));
    assert!(emitted.contains("Entity_move(particle, 2)"));
    assert!(emitted.contains("entity.update(entity, 0.25)"));
    assert!(emitted.contains("entity:update(0.3)"));
    assert!(emitted.contains(".__is[Entity] == true"));
}

#[test]
fn generic_class_types_erase_and_preserve_constructor_argument_order() {
    let emitted = emit_tua_source(
        "src/generic_box.tua",
        r#"
final class Box<T> {
  value: T

  init(value: T, marker: number) {
    self.value = value
  }
}

local function next_number(): number
  return 3
end

local function next_marker(): number
  return 7
end

local box: Box<number> = Box.new(next_number(), next_marker())
"#,
    )
    .expect("generic class type arguments should erase before Lua emission");

    assert!(!emitted.contains("Box<T>"));
    assert!(!emitted.contains("Box<number>"));
    assert!(
        emitted.contains("local box = Box.new(next_number(), next_marker())"),
        "unexpected emitted Lua:\n{emitted}"
    );
    assert_eq!(
        emitted
            .matches("Box.new(next_number(), next_marker())")
            .count(),
        1,
        "constructor invocation and argument order should be preserved once"
    );
}

#[test]
fn class_constructors_apply_field_defaults_after_init_assignments() {
    let emitted = emit_tua_source(
        "src/classes.tua",
        r#"
final class Optimized {
  value: number = 10

  init(value: number) {
    self.value = value
  }
}

final class Fallback {
  value: number = 10
  unrelated: any = {}

  init(value: number) {
    self.value = value
  }
}
"#,
    )
    .expect("class constructors should emit");

    assert!(emitted.contains("local self = setmetatable({}, Optimized)"));
    assert!(!emitted.contains("value = value,\n    value = 10,"));
    assert!(emitted.contains(
        "local function Fallback_init(self, value)\n\n  self.value = value\n\n  self.value = 10\n  self.unrelated = {}\nend"
    ));
}

#[test]
fn class_constructors_preserve_assignments_after_inline_super() {
    let emitted = emit_tua_source(
        "src/classes.tua",
        r#"
open class Base {
  speed: number = 0
}

final class Inline extends Base {
  init() { super(); self.speed = 120 }
}

final class Multiline extends Base {
  init() {
    super()
    self.speed = 120
  }
}
"#,
    )
    .expect("subclass constructors should emit");

    for class in ["Inline", "Multiline"] {
        assert!(
            emitted.contains(&format!(
                "local function {class}_new()\n  local self = setmetatable({{}}, {class})\n  {class}_init(self)\n  return self\nend"
            )),
            "{class} must execute its init body:\n{emitted}"
        );
        assert!(
            emitted.contains(&format!("local function {class}_init(self)")),
            "missing {class} initializer:\n{emitted}"
        );
    }
}

#[test]
fn class_constructors_preserve_varargs_and_only_rewrite_standalone_super_calls() {
    let emitted = emit_tua_source(
        "src/classes.tua",
        r#"
open class Parent {
  init(value: number, ...: string) {
    print(value, ...)
  }
}

final class Child extends Parent {
  init(helper: any, ...: string) {
    helper . super()
    -- Parent setup.
    super(1, ...)
  }
}
"#,
    )
    .expect("class constructor forwarding should emit");

    assert!(emitted.contains("local function Child_init(self, helper, ...)"));
    assert!(emitted.contains("helper . super()"));
    assert!(emitted.contains("-- Parent setup."));
    assert!(emitted.contains("Parent_init(self, 1, ...)"));
    assert!(emitted.contains("local function Child_new(helper, ...)"));
    assert!(emitted.contains("Child_init(self, helper, ...)"));
}

#[test]
fn child_classes_declared_before_parents_share_a_forward_runtime_table() {
    let source = r#"
final class Child extends Parent {
  init(_value: number) {
    super(1)
  }
}

open class Parent {
  values: any

  init(value: number) {
    self.values = { value }
  }

  getValue(): any {
    return self.values
  }
}

local child = Child.new(2)
local _value = child:getValue()
"#;
    let emitted = emit_tua_source("src/classes.tua", source)
        .expect("forward parent declarations should emit valid inheritance");

    crate::check_tua_source("src/classes.tua", source)
        .expect("forward parent declarations should still type-check");

    let parent_binding = emitted
        .find("local Parent = {}")
        .expect("parent runtime table should be declared");
    let inheritance = emitted
        .find("setmetatable(Child, { __index = Parent })")
        .expect("child inheritance should be emitted");

    assert!(parent_binding < inheritance);
    assert_eq!(emitted.matches("Parent = {}").count(), 1);
    assert!(emitted.contains("Parent.__init = Parent_init"));
    assert!(emitted.contains("Parent.__init(self, 1)"));
    assert!(emitted.contains("Parent.getValue = Parent_getValue"));
}

#[test]
fn snapshot_emits_luacats_annotations() {
    let emitted = emit_tua_source_with_mode(
        "src/functions.tua",
        r#"
type Player = {
  hp: number,
  alive: boolean,
}

local score: number = 0

function heal(player: Player, amount: number): Player
  player.hp = player.hp + amount
  return player
end
"#,
        AnnotationMode::Luacats,
    )
    .expect("luacats mode should emit type annotations");

    assert_eq!(
        emitted,
        r#"---@alias Player { hp: number, alive: boolean }

---@type number
local score = 0

---@param player Player
---@param amount number
---@return Player
function heal(player, amount)
  player.hp = player.hp + amount
  return player
end
"#
    );
}

#[test]
fn snapshot_emits_luacats_annotations_for_local_functions_and_exports() {
    let emitted = emit_tua_source_with_mode(
        "src/player_factory.tua",
        r#"
type Vec2 = {
  x: number,
  y: number,
}

type Player = {
  name: string,
  pos: Vec2,
}

local default_player: Player = {
  name = "hero",
  pos = { x = 0, y = 0 },
}

local function make_player(name: string): Player
  return {
    name = name,
    pos = { x = 0, y = 0 },
  }
end

return {
  default_player = default_player,
  make_player = make_player,
}
"#,
        AnnotationMode::Luacats,
    )
    .expect("luacats mode should annotate stable module exports");

    assert_eq!(
        emitted,
        r#"---@alias Vec2 { x: number, y: number }
---@alias Player { name: string, pos: Vec2 }

---@type Player
local default_player = {
  name = "hero",
  pos = { x = 0, y = 0 },
}

---@param name string
---@return Player
local function make_player(name)
  return {
    name = name,
    pos = { x = 0, y = 0 },
  }
end

---@class PlayerFactoryExports
---@field default_player Player
---@field make_player fun(name: string): Player
return {
  default_player = default_player,
  make_player = make_player,
}
"#
    );
}

#[test]
fn project_luacats_annotations_inline_imported_alias_contracts() {
    let types = r#"export type Kind = "I" | "O"
export type Game = { score: number, next: Kind }
"#;
    let source = r#"import type Types from "./types"
import type { Kind as PieceKind } from "./types"

local game: Types.Game = { score = 0, next = "I" }
local function next_kind(kind: PieceKind): Types.Game
  game.next = kind
  return game
end

return { game = game, next_kind = next_kind }
"#;
    let mut host = crate::AnalysisHost::new();
    host.set_source_roots([std::path::PathBuf::from("src")]);
    host.set_file("src/types.tua", types);
    host.set_file("src/main.tua", source);
    let snapshot = host.snapshot();
    let environment = snapshot
        .project_type_environment("src/main.tua")
        .expect("project environment should resolve imported aliases");
    let parsed =
        crate::parse_tua_source("src/main.tua", source).expect("annotated module should parse");

    let emitted = emit_lua_artifact_with_mode_import_resolver_and_environment(
        &parsed,
        AnnotationMode::Luacats,
        None,
        true,
        false,
        Some(&environment),
    )
    .expect("project LuaCATS annotations should emit")
    .code;

    assert!(
        emitted.contains("---@type { next: \"I\" | \"O\", score: number }"),
        "{emitted}"
    );
    assert!(
        emitted.contains("---@param kind \"I\" | \"O\""),
        "{emitted}"
    );
    assert!(
        emitted.contains("---@return { next: \"I\" | \"O\", score: number }"),
        "{emitted}"
    );
    assert!(!emitted.contains("Types.Game"), "{emitted}");
    assert!(!emitted.contains("PieceKind"), "{emitted}");
}

#[test]
fn snapshot_emits_luacats_type_only_alias_without_runtime_code() {
    let emitted = emit_tua_source_with_mode(
        "src/types.tua",
        r#"
type Player = {
  hp: number,
}
"#,
        AnnotationMode::Luacats,
    )
    .expect("luacats mode should keep alias information");

    assert_eq!(
        emitted,
        r#"---@alias Player { hp: number }
"#
    );
}

#[test]
fn snapshot_emits_native_function_alias_as_luacats_function_type() {
    let emitted = emit_tua_source_with_mode(
        "src/types.tua",
        r#"
type Handler = (value: number, ...string) -> string
"#,
        AnnotationMode::Luacats,
    )
    .expect("native function aliases should emit LuaCATS function types");

    assert_eq!(
        emitted,
        r#"---@alias Handler fun(value: number, ...: string): string
"#
    );
}

#[test]
fn snapshot_emits_luacats_alias_for_enums() {
    let emitted = emit_tua_source_with_mode(
        "src/enums.tua",
        r#"
enum FilterMode
  "linear"
  "nearest"
end
"#,
        AnnotationMode::Luacats,
    )
    .expect("luacats mode should emit enum aliases");

    assert_eq!(
        emitted,
        r#"---@alias FilterMode "linear" | "nearest"
"#
    );
}

#[test]
fn snapshot_luacats_annotations_follow_nested_indentation() {
    let emitted = emit_tua_source_with_mode(
        "src/nested.tua",
        r#"
if ready then
  local score: number = 1
end
"#,
        AnnotationMode::Luacats,
    )
    .expect("luacats comments should match declaration indentation");

    assert_eq!(
        emitted,
        r#"if ready then
  ---@type number
  local score = 1
end
"#
    );
}

#[test]
fn snapshot_luacats_mode_does_not_emit_annotations_by_default() {
    let emitted = emit_tua_source_with_mode(
        "src/functions.tua",
        r#"
type Player = {
  hp: number,
  alive: boolean,
}

local score: number = 0
"#,
        AnnotationMode::Off,
    )
    .expect("off mode should preserve erased output");

    assert_eq!(
        emitted,
        r#"local score = 0
"#
    );
}

#[test]
fn snapshot_preserves_ordinary_lua_statements_and_expressions() {
    let input = r#"
local Player = require("player")
local player = {
  hp = 10,
  alive = true,
}

if player.hp > 0 then
  print(Player, player.hp)
end
"#;
    let emitted = emit_tua_source("src/plain.tua", input).expect("plain Lua should emit");

    assert_eq!(
        emitted,
        r#"local Player = require("player")
local player = {
  hp = 10,
  alive = true,
}

if player.hp > 0 then
  print(Player, player.hp)
end
"#
    );
}

#[test]
fn snapshot_lowers_static_imports_with_project_resolution() {
    let parsed = parse_tua_source(
        "src/main.tua",
        r#"
local Player: any = import("./entities/player")
local Shared = import("shared")
"#,
    )
    .expect("source should parse");
    let resolver = |specifier: &str| match specifier {
        "./entities/player" => Some("entities.player".to_owned()),
        "shared" => Some("shared".to_owned()),
        _ => None,
    };
    let emitted =
        emit_lua_with_mode_and_import_resolver(&parsed, AnnotationMode::Off, Some(&resolver))
            .expect("static imports should emit");

    assert_eq!(
        emitted,
        r#"local Player = require("entities.player")
local Shared = require("shared")
"#
    );
}

#[test]
fn snapshot_lowers_project_imports_without_project_resolution() {
    let emitted = emit_tua_source("src/main.tua", "local Shared = import(\"shared\")\n")
        .expect("project module imports should emit like require");

    assert_eq!(emitted, "local Shared = require(\"shared\")\n");
}

#[test]
fn snapshot_leaves_runtime_import_calls_alone() {
    let emitted = emit_tua_source("src/runtime_import.tua", "print(import(\"./runtime\"))\n")
        .expect("ordinary runtime import calls should remain ordinary Lua calls");

    assert_eq!(emitted, "print(import(\"./runtime\"))\n");
}

#[test]
fn unresolved_child_relative_imports_do_not_emit_runtime_import_calls() {
    let diagnostics = emit_tua_source("src/main.tua", "local Player = import(\"./player\")\n")
        .expect_err("project-less child imports should not emit");

    assert_eq!(diagnostics[0].code, Some(DiagnosticCode::LINT_BAD_REQUIRE));
    assert!(diagnostics[0]
        .message
        .contains("without project module resolution"));
}

#[test]
fn snapshot_erases_annotations_in_nested_blocks() {
    let emitted = emit_tua_source(
        "src/nested.tua",
        r#"
if ready then
  type LocalState = {
    ok: boolean,
  }
  local state: LocalState = { ok = true }
  for index: number = 1, 3 do
    local value: number = index
    print(value)
  end
end
"#,
    )
    .expect("nested annotations should emit");

    assert_eq!(
        emitted,
        r#"if ready then
  local state = { ok = true }
  for index = 1, 3 do
    local value = index
    print(value)
  end
end
"#
    );
}

#[test]
fn snapshot_lowers_default_parameters() {
    let emitted = emit_tua_source(
        "src/shake.tua",
        r#"
function shake(duration: number = 0.3, strength = 1)
  return duration * strength
end
"#,
    )
    .expect("default parameters should emit");

    assert_eq!(
        emitted,
        r#"function shake(duration, strength)
  if duration == nil then
    duration = 0.3
  end
  if strength == nil then
    strength = 1
  end
  return duration * strength
end
"#
    );
}

#[test]
fn snapshot_erases_optional_parameters() {
    let emitted = emit_tua_source(
        "src/shake.tua",
        r#"
function shake(duration: number, easing?: string): number
  return duration
end
"#,
    )
    .expect("optional parameters should emit");

    assert_eq!(
        emitted,
        r#"function shake(duration, easing)
  return duration
end
"#
    );
}

#[test]
fn snapshot_lowers_all_supported_compound_assignments() {
    let emitted = emit_tua_source(
        "src/compound.tua",
        r#"
local x = 10
x += 5
x -= 2
x *= scale
x /= 3
x %= 4
player.hp -= amount
"#,
    )
    .expect("supported compound assignments should emit");

    assert_eq!(
        emitted,
        r#"local x = 10
x = x + 5
x = x - 2
x = x * scale
x = x / 3
x = x % 4
player.hp = player.hp - amount
"#
    );
}

#[test]
fn lowers_compound_assignments_in_inline_statement_positions() {
    let emitted = emit_tua_source(
        "src/inline-compound.tua",
        r#"local x: number = 1; x += 2; x *= 3
if ready then x -= 1 end
do x += -- keep the rhs comment
  4 end
return x
"#,
    )
    .expect("inline compound assignments should emit");

    assert_eq!(
        emitted,
        r#"local x = 1; x = x + 2; x = x * 3
if ready then x = x - 1 end
do x = x + -- keep the rhs comment
  4 end
return x
"#
    );

    crate::parse_raw_lua_source("build/inline-compound.lua", emitted)
        .expect("lowered inline assignments must parse as Lua 5.1");
}

#[test]
fn inline_compound_assignment_keeps_lowering_provenance() {
    let emission = emit_tua_source_artifact(
        "src/inline-compound.tua",
        "local x: number = 1; x += 2; return x\n",
    )
    .expect("inline compound assignment should emit");

    assert_eq!(emission.code, "local x = 1; x = x + 2; return x\n");
    assert_eq!(emission.provenance.len(), 1);
    assert_eq!(
        emission.provenance[0].lowering,
        LoweringKind::CompoundAssignment
    );
    assert_eq!(emission.provenance[0].source_span.start.line, 1);
}

#[test]
fn snapshot_lowers_love_asset_loader_calls() {
    let emitted = emit_tua_source(
        "src/assets.tua",
        r#"
local player = image "assets/player.png"
local jump = sound "assets/jump.wav"
local theme = music "assets/theme.ogg"
local mainFont = font("assets/ui.ttf", 18)
local wave = shader "assets/wave.glsl"
local data = imageData "assets/player.png"
local target = canvas(320, 180)
local frame = quad(0, 0, 16, 16, 64, 64)
local batch = spriteBatch(player, 128)
local sparks = particles(player, 64)
local ui = image("assets/ui.png")
"#,
    )
    .expect("asset loader calls should emit");

    assert_eq!(
        emitted,
        r#"local player = love.graphics.newImage("assets/player.png")
local jump = love.audio.newSource("assets/jump.wav", "static")
local theme = love.audio.newSource("assets/theme.ogg", "stream")
local mainFont = love.graphics.newFont("assets/ui.ttf", 18)
local wave = love.graphics.newShader("assets/wave.glsl")
local data = love.image.newImageData("assets/player.png")
local target = love.graphics.newCanvas(320, 180)
local frame = love.graphics.newQuad(0, 0, 16, 16, 64, 64)
local batch = love.graphics.newSpriteBatch(player, 128)
local sparks = love.graphics.newParticleSystem(player, 64)
local ui = love.graphics.newImage("assets/ui.png")
"#
    );
}

#[test]
fn snapshot_lowers_sprite_declarations_to_anim8_structure() {
    let emitted = emit_tua_source(
        "src/sprites.tua",
        r#"local Player: SpriteSheet = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    idle = { from = 0, to = 3, fps = 8 },
    run = { from = 4, to = 9, fps = 12, loop = false },
  },
})
"#,
    )
    .expect("sprite helper should emit");

    assert_eq!(
        emitted,
        r#"-- Sprite helper: Player lowers to anim8-backed Lua.
local anim8 = require("anim8")
local tuasprite = require("tuasprite")
local PlayerImage = love.graphics.newImage("assets/player.png")
local PlayerGrid = anim8.newGrid(16, 16, PlayerImage:getWidth(), PlayerImage:getHeight())
local Player = {
  image = PlayerImage,
  grid = PlayerGrid,
  frame = { width = 16, height = 16, left = 0, top = 0, border = 0 },
  origin = { x = 0, y = 0 },
  animations = {
    idle = anim8.newAnimation(PlayerGrid("1-4", 1), 1 / 8),
    run = anim8.newAnimation(PlayerGrid("5-10", 1), 1 / 12, "pauseAtEnd"),
  },
  animationOrder = {
    "idle",
    "run",
  },
  origins = {
    idle = { x = 0, y = 0 },
    run = { x = 0, y = 0 },
  },
  markers = {
    idle = {
    },
    run = {
    },
  },
  __tuaMarkerFrames = {
  },
  frameMetadata = {
    idle = {
    },
    run = {
    },
  },
  childOrder = {
  },
  children = {
  },
  looping = {
    idle = true,
    run = false,
  },
  player = function(self, initial)
    return tuasprite.new(self, initial)
  end,
}
"#
    );
}

#[test]
fn snapshot_lowers_builtin_vec2_constructor_calls_to_brinevector() {
    let emitted = emit_tua_source(
        "src/vector.tua",
        r#"
local position: Vec2 = vec2(100, 200)
local offset = vec2(player.x + 4, math.max(0, player.y))
"#,
    )
    .expect("Vec2 constructor calls should emit");

    assert_eq!(
        emitted,
        r#"local __tua_vec2 = require("brinevector")
local position = __tua_vec2(100, 200)
local offset = __tua_vec2(player.x + 4, math.max(0, player.y))
"#
    );
}

#[test]
fn snapshot_fuses_vec2_arithmetic_into_one_constructor_call() {
    let emitted = emit_tua_source(
        "src/vector-fusion.tua",
        r#"
local function step(p: Vec2, v: Vec2, g: Vec2, dt: number, k: number)
  local a = p + v * dt
  local b = -(p - v) * 2
  local c = p + (v + g)
  local d = (p * v) / 2
  local e = 0.5 * dt * v
  local f = vec2(1, 2) * k
  local h = p - -v
  local items = { p + g, positions[i] + velocities[i] * dt }
  p += v * dt
  p *= k + 1
  return a, b, c, d, e, f, h, items, p
end
"#,
    )
    .expect("fusible Vec2 arithmetic should emit");

    assert_eq!(
        emitted,
        r#"local __tua_vec2 = require("brinevector")
local function step(p, v, g, dt, k)
  local a = __tua_vec2(p.x + v.x * dt, p.y + v.y * dt)
  local b = __tua_vec2(-(p.x - v.x) * 2, -(p.y - v.y) * 2)
  local c = __tua_vec2(p.x + (v.x + g.x), p.y + (v.y + g.y))
  local d = __tua_vec2(p.x * v.x / 2, p.y * v.y / 2)
  local e = __tua_vec2(v.x * (0.5 * dt), v.y * (0.5 * dt))
  local f = __tua_vec2(1 * k, 2 * k)
  local h = __tua_vec2(p.x - -v.x, p.y - -v.y)
  local items = { __tua_vec2(p.x + g.x, p.y + g.y), positions[i] + velocities[i] * dt }
  p = __tua_vec2(p.x + v.x * dt, p.y + v.y * dt)
  p = __tua_vec2(p.x * (k + 1), p.y * (k + 1))
  return a, b, c, d, e, f, h, items, p
end
"#
    );
}

#[test]
fn snapshot_keeps_vec2_field_and_index_reads_single_evaluation() {
    let emitted = emit_tua_source(
        "src/vector-fields.tua",
        r#"
local positions: Vec2[] = {}
local velocities: Vec2[] = {}

class Body {
  pos: Vec2
  vel: Vec2

  init() {
    self.pos = vec2(0, 0)
    self.vel = vec2(1, 1)
  }

  update(dt: number) {
    self.pos += self.vel * dt
  }
}

local function move(dt: number)
  for i = 1, #positions do
    positions[i] = positions[i] + velocities[i] * dt
  end
end
"#,
    )
    .expect("typed Vec2 reads should emit");

    // Each field and index read is bound to a local once, in evaluation
    // order, and only the locals are read per component.
    assert!(
        emitted.contains(
            "do local __tua_self_pos = self.pos; local __tua_self_vel = self.vel; \
             self.pos = __tua_vec2(__tua_self_pos.x + __tua_self_vel.x * dt, \
             __tua_self_pos.y + __tua_self_vel.y * dt) end"
        ),
        "unexpected class-field emission:\n{emitted}"
    );
    assert!(
        emitted.contains(
            "do local __tua_positions_i = positions[i]; local __tua_velocities_i = velocities[i]; \
             positions[i] = __tua_vec2(__tua_positions_i.x + __tua_velocities_i.x * dt, \
             __tua_positions_i.y + __tua_velocities_i.y * dt) end"
        ),
        "unexpected indexed emission:\n{emitted}"
    );
    assert!(!emitted.contains("self.pos.x"));
    assert!(!emitted.contains("positions[i].x"));
    assert_eq!(emitted.matches("= self.vel").count(), 1);
    assert_eq!(emitted.matches("= velocities[i]").count(), 1);
}

#[test]
fn snapshot_hoists_vec2_reads_in_whole_statement_forms() {
    let emitted = emit_tua_source(
        "src/vector-hoisting.tua",
        r#"
type Body = {
  pos: Vec2,
  vel: Vec2,
  speed: number,
}

local function step(body: Body, dt: number, offset: Vec2): Vec2
  body.vel += offset * dt
  body.pos = body.pos + body.vel * (body.speed * dt);
  local predicted = body.pos + body.vel * dt -- predicted position
  local offset = offset + body.pos
  return body.pos + predicted + offset
end
"#,
    )
    .expect("statement-level Vec2 fusion should emit");

    assert_eq!(
        emitted,
        r#"local __tua_vec2 = require("brinevector")
local function step(body, dt, offset)
  do local __tua_body_vel = body.vel; body.vel = __tua_vec2(__tua_body_vel.x + offset.x * dt, __tua_body_vel.y + offset.y * dt) end
  do local __tua_body_pos = body.pos; local __tua_body_vel = body.vel; local __tua_body_speed = body.speed; body.pos = __tua_vec2(__tua_body_pos.x + __tua_body_vel.x * (__tua_body_speed * dt), __tua_body_pos.y + __tua_body_vel.y * (__tua_body_speed * dt)) end;
  local predicted; do local __tua_body_pos = body.pos; local __tua_body_vel = body.vel; predicted = __tua_vec2(__tua_body_pos.x + __tua_body_vel.x * dt, __tua_body_pos.y + __tua_body_vel.y * dt) end -- predicted position
  local offset = offset + body.pos
  do local __tua_body_pos = body.pos; return __tua_vec2(__tua_body_pos.x + predicted.x + offset.x, __tua_body_pos.y + predicted.y + offset.y) end
end
"#
    );
}

#[test]
fn snapshot_keeps_vec2_reads_that_cannot_be_hoisted() {
    let emitted = emit_tua_source(
        "src/vector-not-hoisted.tua",
        r#"
type Body = {
  pos: Vec2,
  vel: Vec2,
}

local function keep(body: Body, deep: { inner: Body }, offset: Vec2, dt: number)
  deep.inner.pos = deep.inner.pos + body.vel * dt
  print((body.pos + body.vel).x)
  body.pos = body.pos + -- explain
    body.vel
  local position = body.pos + body.vel:rotated(dt)
end
"#,
    )
    .expect("unhoistable Vec2 arithmetic should emit");

    assert_eq!(
        emitted,
        r#"local function keep(body, deep, offset, dt)
  deep.inner.pos = deep.inner.pos + body.vel * dt
  print((body.pos + body.vel).x)
  body.pos = body.pos + -- explain
    body.vel
  local position = body.pos + body.vel:rotated(dt)
end
"#
    );
}

#[test]
fn snapshot_keeps_comments_inside_unfused_vec2_expressions() {
    let emitted = emit_tua_source(
        "src/vector-comments.tua",
        r#"
local function add(p: Vec2, v: Vec2): Vec2
  return p + -- preserve this explanation
    v
end
"#,
    )
    .expect("commented Vec2 arithmetic should emit");

    assert!(emitted.contains("p + -- preserve this explanation\n    v"));
    assert!(!emitted.contains("__tua_vec2(p.x + v.x"));
}

#[test]
fn snapshot_fuses_vec2_arithmetic_next_to_comments() {
    let emitted = emit_tua_source(
        "src/vector-adjacent-comments.tua",
        r#"
local function step(p: Vec2, v: Vec2, dt: number): Vec2
  p = p + v * dt -- integrate velocity
  -- advance the position
  p += v * dt
  p += v * dt -- trailing note
  return p
end
"#,
    )
    .expect("Vec2 arithmetic beside comments should emit");

    assert_eq!(
        emitted,
        r#"local __tua_vec2 = require("brinevector")
local function step(p, v, dt)
  p = __tua_vec2(p.x + v.x * dt, p.y + v.y * dt) -- integrate velocity
  -- advance the position
  p = __tua_vec2(p.x + v.x * dt, p.y + v.y * dt)
  p = __tua_vec2(p.x + v.x * dt, p.y + v.y * dt) -- trailing note
  return p
end
"#
    );
}

#[test]
fn compound_assignment_keeps_a_preceding_comment_in_place() {
    let emitted = emit_tua_source(
        "src/compound-comment.tua",
        r#"
local x = 1
-- bump the counter
x += 1
"#,
    )
    .expect("commented compound assignment should emit");

    assert_eq!(emitted, "local x = 1\n-- bump the counter\nx = x + 1\n");
}

#[test]
fn snapshot_keeps_vec2_operators_that_cannot_be_fused_safely() {
    let emitted = emit_tua_source(
        "src/vector-kept.tua",
        r#"
local function offset(): Vec2
  return vec2(1, 1)
end

local function keep(p: Vec2, v: Vec2, n: number, unknown: any, dt: number)
  local call = offset() + v * dt
  local divided = p / n
  local zero = p / 0
  local dynamic = p + unknown
  print(p.normalized * 2)
  local scalar = n * 2 + 1
  return call, divided, zero, dynamic, scalar
end
"#,
    )
    .expect("unfusible Vec2 arithmetic should emit");

    assert_eq!(
        emitted,
        r#"local __tua_vec2 = require("brinevector")
local function offset()
  return __tua_vec2(1, 1)
end

local function keep(p, v, n, unknown, dt)
  local call = offset() + __tua_vec2(v.x * dt, v.y * dt)
  local divided = p / n
  local zero = p / 0
  local dynamic = p + unknown
  print(p.normalized * 2)
  local scalar = n * 2 + 1
  return call, divided, zero, dynamic, scalar
end
"#
    );
}

#[test]
fn compound_assignment_keeps_binary_right_hand_side_grouped() {
    let emitted = emit_tua_source(
        "src/compound-grouping.tua",
        r#"
local x = 2
x *= 3 + 4
x -= a - b
x /= 2 * 2 -- keep the comment
x += -1
"#,
    )
    .expect("compound assignments should emit");

    assert_eq!(
        emitted,
        r#"local x = 2
x = x * (3 + 4)
x = x - (a - b)
x = x / (2 * 2) -- keep the comment
x = x + -1
"#
    );
}

#[test]
fn snapshot_emits_only_used_game_math_helpers() {
    let emitted = emit_tua_source(
        "src/game_math.tua",
        r#"
local angle = math.tau
local value = math.clamp(12, 0, 10) + math.clamp(4, 0, 10)
local color = love.math.rgba(255, 128, 0, 255)
"#,
    )
    .expect("game math helpers should emit");

    assert_eq!(
        emitted,
        r#"math.clamp = math.clamp or function(value, minimum, maximum) return math.max(minimum, math.min(maximum, value)) end
math.tau = math.tau or math.pi * 2
love.math.rgba = love.math.rgba or function(red, green, blue, alpha) return { red / 255, green / 255, blue / 255, alpha / 255 } end
local angle = math.tau
local value = math.clamp(12, 0, 10) + math.clamp(4, 0, 10)
local color = love.math.rgba(255, 128, 0, 255)
"#
    );
}

#[test]
fn ordinary_and_shadowed_math_emit_without_game_math_preludes() {
    let ordinary = emit_tua_source("src/ordinary.tua", "return math.sin(1)\n")
        .expect("ordinary math should emit");
    let shadowed = emit_tua_source(
        "src/shadowed.tua",
        "local math = { clamp = function(value) return value end }\nreturn math.clamp(1)\n",
    )
    .expect("shadowed math should emit");

    assert_eq!(ordinary, "return math.sin(1)\n");
    assert_eq!(
        shadowed,
        "local math = { clamp = function(value) return value end }\nreturn math.clamp(1)\n"
    );
}

#[test]
fn snapshot_lowers_builtin_signal_constructor_calls_to_tuasignal() {
    let emitted = emit_tua_source(
        "src/signals.tua",
        r#"
local events: SignalBus = signal()
events:on("player.hit", function(player, damage)
  print(player, damage)
end)
events:emit("player.hit", "ada", 4)
"#,
    )
    .expect("SignalBus constructor calls should emit");

    assert_eq!(
        emitted,
        r#"local __tua_signal = require("tuasignal")
local events = __tua_signal()
events:on("player.hit", function(player, damage)
  print(player, damage)
end)
events:emit("player.hit", "ada", 4)
"#
    );
}

#[test]
fn snapshot_lowers_builtin_object_pool_constructor_to_bundled_runtime() {
    let emitted = emit_tua_source(
        "src/pool.tua",
        r#"
type Bullet = { active: boolean }
local bullets = objectPool({
  create = function(): Bullet
    return { active = false }
  end,
  initial = 16,
})
local bullet = bullets:acquire()
bullets:release(bullet)
"#,
    )
    .expect("objectPool constructor calls should emit");

    assert_eq!(
        emitted,
        r#"local __tua_object_pool = require("tuaobjectpool")
local bullets = __tua_object_pool({
  create = function()
    return { active = false }
  end,
  initial = 16,
})
local bullet = bullets:acquire()
bullets:release(bullet)
"#
    );
}

#[test]
fn snapshot_preserves_an_explicit_object_pool_binding() {
    let emitted = emit_tua_source(
        "src/pool.tua",
        r#"
local objectPool = require("project_pool")
local bullets = objectPool({ create = function() return {} end })
"#,
    )
    .expect("explicit objectPool binding should emit unchanged");

    assert_eq!(
        emitted,
        r#"local objectPool = require("project_pool")
local bullets = objectPool({ create = function() return {} end })
"#
    );
}

#[test]
fn snapshot_lowers_builtin_store_constructor_to_bundled_runtime() {
    let emitted = emit_tua_source(
        "src/store.tua",
        r#"
local game = store({ score = 0, paused = false })
game:update(function(state)
  state.score += 1
end)
"#,
    )
    .expect("store constructor calls should emit");

    assert_eq!(
        emitted,
        r#"local __tua_store = require("tuastore")
local game = __tua_store({ score = 0, paused = false })
game:update(function(state)
  state.score = state.score + 1
end)
"#
    );
}

#[test]
fn snapshot_preserves_an_explicit_store_binding() {
    let emitted = emit_tua_source(
        "src/store.tua",
        r#"
local store = require("project_store")
local game = store({ score = 0 })
"#,
    )
    .expect("explicit store bindings should emit unchanged");

    assert_eq!(
        emitted,
        r#"local store = require("project_store")
local game = store({ score = 0 })
"#
    );
}

#[test]
fn snapshot_lowers_builtin_state_machine_constructor_to_bundled_runtime() {
    let emitted = emit_tua_source(
        "src/state_machine.tua",
        r#"local light = stateMachine({
  initial = "green",
  events = {
    { name = "warn", from = "green", to = "yellow" },
  },
})
light:warn()
"#,
    )
    .expect("stateMachine constructor calls should emit");

    assert_eq!(
        emitted,
        r#"local __tua_state_machine = require("tuastatemachine").create
local light = __tua_state_machine({
  initial = "green",
  events = {
    { name = "warn", from = "green", to = "yellow" },
  },
})
light:warn()
"#
    );
}

#[test]
fn snapshot_preserves_an_explicit_state_machine_binding() {
    let emitted = emit_tua_source(
        "src/state_machine.tua",
        r#"local stateMachine = require("project_state_machine").create
local light = stateMachine({ events = {} })
"#,
    )
    .expect("explicit stateMachine binding should emit unchanged");

    assert_eq!(
        emitted,
        r#"local stateMachine = require("project_state_machine").create
local light = stateMachine({ events = {} })
"#
    );
}

#[test]
fn snapshot_injects_builtin_ecs_runtime_when_ecs_is_used() {
    let emitted = emit_tua_source(
        "src/ecs.tua",
        r#"
local Position = ecs.component("Position", { x = "number" })
local world = ecs.world()
local entity = world:create()
world:add(entity, Position, { x = 10 })
"#,
    )
    .expect("built-in ECS calls should emit");

    assert_eq!(
        emitted,
        r#"local ecs = require("tuaecs")
local Position = ecs.component("Position", { x = "number" })
local world = ecs.world()
local entity = world:create()
world:add(entity, Position, { x = 10 })
"#
    );
}

#[test]
fn preferred_module_names_emit_the_same_lazy_runtimes() {
    let source = "local Position = ECS.component(\"Position\", { x = \"number\" })\nlocal world = ECS.world()\nTween.to({ x = 0 }, 1, { x = 4 })\n";
    let emitted = emit_tua_source("src/main.tua", source).expect("preferred module names emit");
    assert_eq!(
        emitted.matches("require(\"tuaecs\")").count(),
        1,
        "{emitted}"
    );
    assert_eq!(
        emitted.matches("require(\"tuatween\")").count(),
        1,
        "{emitted}"
    );
    assert!(emitted.contains("ECS.component"), "{emitted}");
    assert!(emitted.contains("Tween.to"), "{emitted}");
    crate::parse_lua_source("src/main.lua", emitted).expect("generated Lua parses");
}

#[test]
fn preferred_ecs_module_can_be_forwarded_as_a_value() {
    let emitted = emit_tua_source("src/main.tua", "local framework = ECS\nreturn framework\n")
        .expect("forwarded ECS module emits");
    assert!(
        emitted.contains("local ECS = require(\"tuaecs\")"),
        "{emitted}"
    );
}

#[test]
fn preferred_module_names_respect_explicit_bindings() {
    let emitted = emit_tua_source(
        "src/main.tua",
        "local ECS = require(\"my_ecs\")\nlocal Tween = require(\"my_tween\")\nECS.world()\nTween.update(0.1)\n",
    )
    .expect("explicit bindings emit");
    assert!(!emitted.contains("tuaecs"), "{emitted}");
    assert!(!emitted.contains("tuatween"), "{emitted}");
}

#[test]
fn snapshot_preserves_an_explicit_ecs_runtime_binding() {
    let emitted = emit_tua_source(
        "src/ecs.tua",
        r#"
local ecs = require("project_ecs")
local world = ecs.world()
"#,
    )
    .expect("explicit ECS runtime should emit unchanged");

    assert_eq!(
        emitted,
        r#"local ecs = require("project_ecs")
local world = ecs.world()
"#
    );
}

#[test]
fn snapshot_does_not_treat_ecs_table_fields_as_runtime_bindings() {
    let emitted = emit_tua_source(
        "src/ecs.tua",
        r#"
local config = { ecs = true }
config.ecs = false
local world = ecs.world()
"#,
    )
    .expect("ECS field assignments should emit");

    assert!(emitted.starts_with("local ecs = require(\"tuaecs\")\n"));
}

#[test]
fn snapshot_injects_ecs_when_an_explicit_binding_appears_after_builtin_usage() {
    let emitted = emit_tua_source(
        "src/ecs.tua",
        r#"
local builtInWorld = ecs.world()
local ecs = require("project_ecs")
local projectWorld = ecs.world()
"#,
    )
    .expect("later ECS binding should not affect earlier built-in usage");

    assert!(emitted.starts_with("local ecs = require(\"tuaecs\")\n"));
}

#[test]
fn snapshot_does_not_lower_love_asset_loader_names_in_strings_or_comments() {
    let emitted = emit_tua_source(
        "src/assets.tua",
        r#"
-- image "assets/player.png"
local text = "sound \"assets/jump.wav\""
"#,
    )
    .expect("comments and strings should emit");

    assert_eq!(
        emitted,
        r#"-- image "assets/player.png"
local text = "sound \"assets/jump.wav\""
"#
    );
}

#[test]
fn indexed_compound_assignment_lowering_captures_receiver_and_key() {
    let emitted = emit_tua_source(
        "src/compound.tua",
        "get_player()[next_key()].hp += amount + 1\n",
    )
    .expect("indexed targets should lower to Lua 5.1");
    assert_eq!(emitted.matches("get_player()").count(), 1, "{emitted}");
    assert_eq!(emitted.matches("next_key()").count(), 1, "{emitted}");
    assert!(emitted.contains("( amount + 1) end"), "{emitted}");
}

#[test]
fn indexed_compound_lowering_preserves_comments_and_nested_assignments() {
    let source = r#"-- target comment
(function() local n = 1; n += 1; return { age = n } end)().age +=
  -- rhs comment
  (function() local a = {1}; a[1] *= 2; return a[1] end)() -- trailing comment
"#;
    let emitted = emit_tua_source("src/nested_compound.tua", source).expect("nested updates emit");
    assert!(!emitted.contains("+="), "{emitted}");
    assert!(!emitted.contains("*="), "{emitted}");
    for comment in ["-- target comment", "-- rhs comment", "-- trailing comment"] {
        assert_eq!(emitted.matches(comment).count(), 1, "{emitted}");
    }
}

#[test]
fn final_emission_validation_remains_a_lua51_safety_net() {
    let parsed = crate::parse_tua_source("src/safety.tua", "local value = 1\n")
        .expect("source should parse");
    let emission = LuaEmission {
        code: "local value = if ready then 1 else 2\n".to_owned(),
        provenance: vec![LuaLineProvenance {
            generated_line: 1,
            source_span: parsed.span.expect("parsed source should have a span"),
            lowering: LoweringKind::Source,
        }],
    };
    let diagnostics = validate_lua51_emission(&parsed, emission)
        .expect_err("invalid compiler output must fail final Lua 5.1 validation");

    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(
        diagnostics[0].code,
        Some(DiagnosticCode::EMIT_UNSUPPORTED_SYNTAX)
    );
    assert_eq!(diagnostics[0].line, 1);
    assert!(diagnostics[0].message.contains("Lua 5.1"));
    assert!(diagnostics[0].message.contains("compiler output"));
}

#[test]
fn successful_emission_is_parseable_as_lua51() {
    let emitted = emit_tua_source(
        "src/portable.tua",
        r#"local value: number = 1
value += 1
return value
"#,
    )
    .expect("supported Tua syntax should emit");

    crate::parse_raw_lua_source("build/portable.lua", emitted)
        .expect("successful Tua emission must parse as Lua 5.1");
}

#[test]
fn mixed_lowering_pipeline_emits_stable_lua_with_source_provenance() {
    let emission = emit_tua_source_artifact(
        "src/mixed.tua",
        r#"type Count = number

local function tick(value: Count = 1)
  local shared = import("shared")
  local position = vec2(1, 2)
  local events = signal()
  local icon = image "assets/icon.png"
  value += 2
  if value is Count then
    events:emit("tick", position, icon)
  end
  return shared, value
end
"#,
    )
    .expect("mixed lowering should emit");

    assert_eq!(
        emission.code,
        r#"local __tua_signal = require("tuasignal")
local __tua_vec2 = require("brinevector")
local function tick(value)
  if value == nil then
    value = 1
  end
  local shared = require("shared")
  local position = __tua_vec2(1, 2)
  local events = __tua_signal()
  local icon = love.graphics.newImage("assets/icon.png")
  value = value + 2
  if type(value) == "number" then
    events:emit("tick", position, icon)
  end
  return shared, value
end
"#
    );

    let provenance_for = |needle: &str| {
        let line = emission
            .code
            .lines()
            .position(|line| line.trim() == needle)
            .expect("generated line should exist");
        emission.provenance[line]
    };

    assert_eq!(
        provenance_for("local __tua_signal = require(\"tuasignal\")"),
        LuaLineProvenance {
            generated_line: 1,
            source_span: SourceSpan {
                start: SourcePosition { line: 6, column: 1 },
                end: SourcePosition {
                    line: 6,
                    column: 26,
                },
            },
            lowering: LoweringKind::BuiltinCall,
        }
    );
    assert_eq!(
        provenance_for("if value == nil then").lowering,
        LoweringKind::DefaultParameter
    );
    assert_eq!(
        provenance_for("if value == nil then")
            .source_span
            .start
            .line,
        3
    );
    assert_eq!(
        provenance_for("local shared = require(\"shared\")").lowering,
        LoweringKind::Import
    );
    assert_eq!(
        provenance_for("value = value + 2").lowering,
        LoweringKind::CompoundAssignment
    );
    assert_eq!(
        provenance_for("if type(value) == \"number\" then").lowering,
        LoweringKind::RuntimeTypeCheck
    );
}

#[test]
fn multiline_types_and_non_ascii_defaults_keep_operation_provenance() {
    let emission = emit_tua_source_artifact(
        "src/non_ascii.tua",
        r#"type Message = {
  text: string,
}

local function greet(name: string = "Olá")
  local count = 1
  count += 1
  return name, count
end
"#,
    )
    .expect("multiline non-ASCII fixture should emit");

    assert_eq!(
        emission.code,
        r#"local function greet(name)
  if name == nil then
    name = "Olá"
  end
  local count = 1
  count = count + 1
  return name, count
end
"#
    );
    assert_eq!(emission.provenance[0].source_span.start.line, 5);
    assert!(emission.provenance[1..4]
        .iter()
        .all(|line| line.lowering == LoweringKind::DefaultParameter));
    assert!(emission.provenance[1..4]
        .iter()
        .all(|line| line.source_span.start.line == 5));
    assert_eq!(
        emission.provenance[5],
        LuaLineProvenance {
            generated_line: 6,
            source_span: SourceSpan {
                start: SourcePosition { line: 7, column: 1 },
                end: SourcePosition {
                    line: 7,
                    column: 13,
                },
            },
            lowering: LoweringKind::CompoundAssignment,
        }
    );
}

#[test]
fn class_and_sprite_expansions_keep_declaration_provenance() {
    let emission = emit_tua_source_artifact(
        "src/domain.tua",
        r#"final class Player {
  hp: number = 10
}

local afterClass = 1

local Sheet = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    idle = { from = 0, to = 3, fps = 8 },
  },
})
"#,
    )
    .expect("domain lowering should emit");

    let provenance_for = |needle: &str| {
        let line = emission
            .code
            .lines()
            .position(|line| line.trim() == needle)
            .expect("generated line should exist");
        emission.provenance[line]
    };

    let class_line = provenance_for("local Player = {}");
    assert_eq!(class_line.lowering, LoweringKind::Class);
    assert_eq!(class_line.source_span.start.line, 1);

    let after_class = provenance_for("local afterClass = 1");
    assert_eq!(after_class.lowering, LoweringKind::Source);
    assert_eq!(after_class.source_span.start.line, 5);

    let sprite_comment = provenance_for("-- Sprite helper: Sheet lowers to anim8-backed Lua.");
    let sprite_runtime = provenance_for("local anim8 = require(\"anim8\")");
    assert_eq!(sprite_comment.lowering, LoweringKind::Sprite);
    assert_eq!(sprite_runtime.lowering, LoweringKind::Sprite);
    assert_eq!(sprite_comment.source_span.start.line, 7);
    assert_eq!(sprite_runtime.source_span, sprite_comment.source_span);
}

#[test]
fn class_method_body_keeps_source_provenance_in_generated_lua() {
    let emission = emit_tua_source_artifact(
        "src/class_method.tua",
        r#"final class Counter {
  value: number

  init() {
    self.value = "wrong"
  }
}
"#,
    )
    .expect("class method should emit");
    let line = emission
        .code
        .lines()
        .position(|line| line.trim() == "self.value = \"wrong\"")
        .expect("generated assignment should exist");
    let provenance = emission.provenance[line];

    assert_eq!(provenance.lowering, LoweringKind::Source);
    assert_eq!(provenance.source_span.start.line, 5);
    assert_eq!(provenance.source_span.start.column, 5);
}

#[test]
fn class_normalization_preserves_following_multiline_and_non_ascii_provenance() {
    let emission = emit_tua_source_artifact(
        "src/class_following.tua",
        r#"final class Player {
  hp: number = 10
}

type Message = {
  text: string,
}

local greeting: string = "Olá"
local count = 1
count += 1
"#,
    )
    .expect("class and following typed source should emit");

    let provenance_for = |needle: &str| {
        let line = emission
            .code
            .lines()
            .position(|line| line.trim() == needle)
            .expect("generated line should exist");
        emission.provenance[line]
    };

    let class_line = provenance_for("local Player = {}");
    assert_eq!(class_line.lowering, LoweringKind::Class);
    assert_eq!(class_line.source_span.start.line, 1);
    assert_eq!(class_line.source_span.end.line, 3);

    let greeting = provenance_for("local greeting = \"Olá\"");
    assert_eq!(greeting.lowering, LoweringKind::Source);
    assert_eq!(greeting.source_span.start.line, 9);

    let compound = provenance_for("count = count + 1");
    assert_eq!(compound.lowering, LoweringKind::CompoundAssignment);
    assert_eq!(compound.source_span.start.line, 11);
}

#[test]
fn luacats_operations_keep_declaration_provenance() {
    let emission = emit_tua_source_artifact_with_mode(
        "src/annotated_module.tua",
        r#"type Player = {
  name: string,
}

local score: number = 0

local function heal(player: Player, amount: number): Player
  return player
end

return { score = score, heal = heal }
"#,
        AnnotationMode::Luacats,
    )
    .expect("LuaCats annotations should emit");

    let provenance_for = |needle: &str| {
        let line = emission
            .code
            .lines()
            .position(|line| line.trim() == needle)
            .expect("annotation line should exist");
        emission.provenance[line]
    };

    let alias = provenance_for("---@alias Player { name: string }");
    assert_eq!(alias.lowering, LoweringKind::Annotation);
    assert_eq!(alias.source_span.start.line, 1);
    assert_eq!(alias.source_span.end.line, 3);

    let local = provenance_for("---@type number");
    assert_eq!(local.lowering, LoweringKind::Annotation);
    assert_eq!(local.source_span.start.line, 5);

    let parameter = provenance_for("---@param player Player");
    assert_eq!(parameter.lowering, LoweringKind::Annotation);
    assert_eq!(parameter.source_span.start.line, 7);

    let exports = provenance_for("---@class AnnotatedModuleExports");
    assert_eq!(exports.lowering, LoweringKind::Annotation);
    assert_eq!(exports.source_span.start.line, 11);
}

#[test]
fn lowers_input_calls_to_bundled_baton_constructor() {
    let emitted = emit_tua_source(
        "src/input.tua",
        r#"local controls = input({
  controls = { confirm = { "key:return", "button:a" } },
})
return controls
"#,
    )
    .expect("input constructor should emit");

    assert!(emitted.starts_with("local __tua_input = require(\"baton\").new\n"));
    assert!(emitted.contains("local controls = __tua_input({"));
    assert!(!emitted.contains("controls = input({"));
}

#[test]
fn preserves_explicit_input_bindings() {
    let emitted = emit_tua_source(
        "src/input.tua",
        r#"local input = require("project_input")
local controls = input({ controls = {} })
return controls
"#,
    )
    .expect("explicit input binding should emit unchanged");

    assert_eq!(
        emitted,
        r#"local input = require("project_input")
local controls = input({ controls = {} })
return controls
"#
    );
}

#[test]
fn lowers_audio_system_calls_to_replaceable_runtime() {
    let emitted = emit_tua_source(
        "src/audio.tua",
        r#"local audio = audioSystem({
  buses = { master = { volume = 1 }, sfx = { parent = "master" } },
  cues = { jump = { source = sound("assets/jump.wav"), bus = "sfx" } },
  music = {},
})
return audio
"#,
    )
    .expect("audio system should emit");

    assert!(emitted.starts_with("local __tua_audio_system = require(\"tuaaudio\")\n"));
    assert!(emitted.contains("local audio = __tua_audio_system({"));
}

#[test]
fn lowers_asset_helpers_nested_in_audio_system_declarations() {
    let emitted = emit_tua_source(
        "src/audio.tua",
        r#"local audio = audioSystem({
  cues = { jump = { source = sound("assets/jump.wav") } },
  music = {
    sample = { layers = { track = { source = music("assets/sample.wav") } } },
  },
})
return audio
"#,
    )
    .expect("nested audio asset helpers should emit");

    assert!(
        emitted.contains("source = love.audio.newSource(\"assets/jump.wav\", \"static\")"),
        "{emitted}"
    );
    assert!(
        emitted.contains("source = love.audio.newSource(\"assets/sample.wav\", \"stream\")"),
        "{emitted}"
    );
    assert!(!emitted.contains("source = music("));
}

#[test]
fn preserves_explicit_audio_system_bindings() {
    let emitted = emit_tua_source(
        "src/audio.tua",
        r#"local audioSystem = require("project_audio")
return audioSystem({})
"#,
    )
    .expect("explicit audio binding should emit");
    assert!(!emitted.contains("require(\"tuaaudio\")"));
    assert!(emitted.contains("return audioSystem({})"));
}

#[test]
fn luacats_emission_preserves_multiple_function_returns() {
    let emitted = emit_tua_source_with_mode(
        "api.tua",
        r#"local function dimensions(): (number, string)
  return 320, "width"
end
return { dimensions = dimensions }
"#,
        AnnotationMode::Luacats,
    )
    .unwrap();
    assert!(emitted.contains("---@return number, string"), "{emitted}");
    assert!(
        emitted.contains("---@field dimensions fun(): number, string"),
        "{emitted}"
    );
    let parsed = crate::parse_lua_source("api.lua", emitted).unwrap();
    let environment = crate::build_type_environment(&parsed).unwrap();
    assert_eq!(
        environment.function("dimensions").unwrap().return_types,
        vec![crate::Type::number(), crate::Type::string()]
    );
}

#[test]
fn input_helper_lowering_preserves_lexical_bindings_and_exports() {
    for source in [
        "local function input(value: number): number return value + 1 end\nlocal exported = { call = input }\nassert(exported.call(2) == 3)\n",
        "function input(value: number): number return value + 1 end\nassert(input(2) == 3)\n",
        "local function run(input: (value: number) -> number): number return input(2) end\nreturn run\n",
        "local function outer() local function input(value: number): number return value end; return input(2) end\nreturn outer\n",
        "local object = {}\nfunction object.input(value: number): number return value end\nreturn object.input(2)\n",
    ] {
        let emitted = emit_tua_source("src/input.tua", source).unwrap();
        assert!(!emitted.contains("__tua_input"), "{emitted}");
        assert!(!emitted.contains("baton"), "{emitted}");
        assert!(emitted.contains("input"));
    }
}

#[test]
fn input_helper_lowering_respects_scope_and_local_initializer_visibility() {
    let source = r#"local function wrapper(input: (value: number) -> number)
  return input(2)
end
local input = input({ controls = {} })
return wrapper, input
"#;
    let emitted = emit_tua_source("src/input.tua", source).unwrap();
    assert!(emitted.starts_with("local __tua_input = require(\"baton\").new\n"));
    assert!(emitted.contains("return input(2)"), "{emitted}");
    assert!(
        emitted.contains("local input = __tua_input({ controls = {} })"),
        "{emitted}"
    );
}

#[test]
fn helper_defaults_keep_builtin_lowering_and_outer_lexical_shadows() {
    let builtin = emit_tua_source(
        "src/defaults.tua",
        "local function load(icon: Image = image(\"icon.png\"))\n  return icon\nend\n",
    )
    .unwrap();
    assert!(
        builtin.contains("icon = love.graphics.newImage(\"icon.png\")"),
        "{builtin}"
    );
    let shadowed = emit_tua_source("src/defaults.tua", "local function image(n: number): number return n end\nlocal function load(icon: number = image(2))\n  return icon\nend\n").unwrap();
    assert!(shadowed.contains("icon = image(2)"), "{shadowed}");
    assert!(!shadowed.contains("love.graphics"), "{shadowed}");
}

#[test]
fn callable_helpers_preserve_shadowing_across_helper_families() {
    for helper in [
        "image",
        "font",
        "sound",
        "shader",
        "vec2",
        "signal",
        "objectPool",
        "stateMachine",
        "store",
        "input",
        "audioSystem",
    ] {
        let source = format!(
            "local function run({helper}: (value: number) -> number)\n  return {helper}(2)\nend\nreturn run\n"
        );
        let emitted = emit_tua_source("src/shadow.tua", source).unwrap();
        assert!(
            emitted.contains(&format!("return {helper}(2)")),
            "{emitted}"
        );
        assert!(!emitted.contains("require("), "{emitted}");
    }
}

#[test]
fn nested_default_helpers_lower_and_preserve_lexical_shadows() {
    let source = "local function make(value: any = store({position = vec2(1, 2)}))\n  return value\nend\nreturn make\n";
    let emitted = emit_tua_source("src/defaults.tua", source).unwrap();
    assert!(emitted.contains("require(\"brinevector\")"), "{emitted}");
    assert!(
        emitted.contains("__tua_store({position = __tua_vec2(1, 2)})"),
        "{emitted}"
    );

    let shadowed =
        format!("local function vec2(x: number, y: number): number return x + y end\n{source}");
    let emitted = emit_tua_source("src/defaults.tua", shadowed).unwrap();
    assert!(
        emitted.contains("__tua_store({position = vec2(1, 2)})"),
        "{emitted}"
    );
    assert!(!emitted.contains("require(\"brinevector\")"), "{emitted}");
}

#[test]
fn helper_callee_trivia_survives_ast_lowering() {
    for (source, callee) in [
        (
            "local p = vec2 -- preserve vector explanation\n  (1, 2)\nreturn p\n",
            "__tua_vec2 -- preserve vector explanation\n",
        ),
        (
            "local p = image -- preserve image explanation\n  (\"icon.png\")\nreturn p\n",
            "love.graphics.newImage -- preserve image explanation\n",
        ),
        (
            "local p = image -- preserve sugar explanation\n  \"icon.png\"\nreturn p\n",
            "love.graphics.newImage -- preserve sugar explanation\n",
        ),
    ] {
        let emitted = emit_tua_source("src/helpers.tua", source).unwrap();
        assert!(emitted.contains(callee), "{emitted}");
        crate::parse_raw_lua_source("build/helpers.lua", emitted).unwrap();
    }
}

#[test]
fn helper_ast_lowering_preserves_following_source_provenance() {
    let emitted = emit_tua_source_artifact(
        "src/helpers.tua",
        "local p = vec2 -- keep explanation\n  (1, 2)\nlocal tone = sound(\"tone.wav\")\nerror(\"after helpers\")\n",
    ).unwrap();
    let error_line = emitted
        .code
        .lines()
        .position(|line| line.contains("error(\"after helpers\")"))
        .unwrap();
    assert_eq!(emitted.provenance[error_line].source_span.start.line, 4);
    let sound_line = emitted
        .code
        .lines()
        .position(|line| line.contains("local tone"))
        .unwrap();
    assert_eq!(emitted.provenance[sound_line].source_span.start.line, 3);
}

#[test]
fn default_callback_helpers_use_callback_and_outer_lexical_scopes() {
    let source = r#"local function make(handler: any = function(image) return image(2) end)
  return handler
end
local function makeVector(handler: any = function() return vec2(1, 2) end)
  return handler
end
local function vec2(x: number, y: number): number return x + y end
local function makeShadow(handler: any = function() return vec2(3, 4) end)
  return handler
end
return make, makeVector, makeShadow
"#;
    let emitted = emit_tua_source("src/defaults.tua", source).unwrap();
    assert!(
        emitted.contains("function(image) return image(2) end"),
        "{emitted}"
    );
    assert!(
        emitted.contains("function() return __tua_vec2(1, 2) end"),
        "{emitted}"
    );
    assert!(
        emitted.contains("function() return vec2(3, 4) end"),
        "{emitted}"
    );
    assert!(!emitted.contains("love.graphics.newImage"), "{emitted}");
}

#[test]
fn default_helpers_respect_parameters_later_in_the_header() {
    let source = r#"local function make(value: any = vec2(1, 2), vec2: any = nil)
  return value
end
local function makeCallback(handler: any = function() return image(2) end, image: any = nil)
  return handler
end
final class Later {
  run(value: any = vec2(3, 4), vec2: any = nil): any { return value }
}
return make, makeCallback, Later
"#;
    let emitted = emit_tua_source("src/defaults.tua", source).unwrap();
    assert!(emitted.contains("value = vec2(1, 2)"), "{emitted}");
    assert!(
        emitted.contains("function() return image(2) end"),
        "{emitted}"
    );
    assert!(!emitted.contains("require("), "{emitted}");
    assert!(!emitted.contains("love.graphics.newImage"), "{emitted}");
}

#[test]
fn generated_default_guard_errors_use_available_source_origins() {
    let parsed = parse_tua_source(
        "src/defaults.tua",
        "final class Example {\n  init(value: number = 1) {\n  }\n}\nlocal function after(value: number = 1)\nend\n",
    ).unwrap();
    let scope = crate::scope::scope_map_parsed_source(&parsed);
    // User-authored class defaults retain their header line. A following
    // ordinary function also retains its line despite class expansion.
    for (name, source_line) in [("Example_init", 2), ("after", 5)] {
        let function = parsed
            .function_annotations
            .iter()
            .find(|function| function.name.as_deref() == Some(name))
            .unwrap();
        let span = function.default_parameters[0].span.unwrap();
        let diagnostics = lower_generated_default_helpers(
            "if value == nil then\n value = )\nend\n",
            &parsed,
            &scope,
            span,
            &mut BTreeMap::new(),
        )
        .unwrap_err();
        assert!(!diagnostics.is_empty());
        assert!(diagnostics
            .iter()
            .all(|diagnostic| diagnostic.line == source_line
                && diagnostic.end_line == source_line
                && diagnostic.column == diagnostic.end_column));
    }
}

#[test]
fn anonymous_defaults_lower_inside_callbacks_and_single_line_bodies() {
    let emitted = emit_tua_source(
        "callbacks.tua",
        r#"
local f = function(value: number = 3): number return value end
local nested = function()
  return function(value: number = 4): number return value end
end
local holder = { f = function(value?: string) return value or "ok" end }
assert(f() == 3)
assert(f(8) == 8)
assert(nested()() == 4)
assert(holder.f() == "ok")
"#,
    )
    .expect("anonymous defaults should lower");
    assert!(emitted.contains("value = 3"), "{emitted}");
    assert!(emitted.contains("value = 4"), "{emitted}");
    crate::parse_lua_source("callbacks.lua", emitted).expect("valid Lua output");
}

#[test]
fn anonymous_nested_default_expressions_preserve_outer_helper_shadows() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let emitted = emit_tua_source(
                "callbacks.tua",
                r#"
local image = function(value) return value end
local f = function(callback = function(value: number = image(7)) return value end)
  return callback()
end
assert(f() == 7)
"#,
            )
            .expect("nested anonymous defaults");
            assert!(emitted.contains("value = image(7)"), "{emitted}");
            assert!(!emitted.contains("love.graphics"), "{emitted}");
            crate::parse_lua_source("callbacks.lua", emitted).expect("valid Lua output");
        })
        .expect("spawn emitter regression with the CLI/LSP worker stack")
        .join()
        .expect("emitter regression should not panic");
}

#[test]
fn class_constructor_self_references_require_allocated_receiver() {
    let emitted = emit_tua_source(
        "self.tua",
        r#"
open class Node {
  next: Self
  init() {
    self.next = self
  }
}
final class Child extends Node {}
"#,
    )
    .expect("self-referencing constructors emit");
    assert!(!emitted.contains("next = self,"), "{emitted}");
    assert!(emitted.contains("self.next = self"), "{emitted}");
    assert!(
        emitted.contains("local self = setmetatable({}, Node)"),
        "{emitted}"
    );
    assert!(
        emitted.contains("local self = setmetatable({}, Child)"),
        "{emitted}"
    );
}

#[test]
fn lowers_constructor_prefixes_of_property_reads() {
    let source = "local unit = vec2(3, 4).normalized\nlocal x = vec2(1, 2).x\n";
    let lua = emit_tua_source("src/main.tua", source).unwrap();
    assert!(lua.contains("__tua_vec2(3, 4).normalized"), "{lua}");
    assert!(lua.contains("__tua_vec2(1, 2).x"), "{lua}");
    assert!(lua.contains("require(\"brinevector\")"), "{lua}");
}

#[test]
fn builtin_modules_are_injected_when_used_as_values() {
    for source in [
        "local C = Camera\nlocal cam = C.new()\n",
        "return Camera\n",
        "consume(tween)\n",
    ] {
        let emitted = emit_tua_source("src/main.tua", source).unwrap();
        let runtime = if source.contains("Camera") {
            "tuacamera"
        } else {
            "tuatween"
        };
        assert!(
            emitted.contains(&format!("require(\"{runtime}\")")),
            "{emitted}"
        );
    }
    let shadowed = emit_tua_source("src/main.tua", "local Camera = {}\nreturn Camera\n").unwrap();
    assert!(!shadowed.contains("require("), "{shadowed}");
}

#[test]
fn emits_math_helpers_used_through_comments_and_static_indices() {
    let source = "local a = math -- keep\n .clamp(4,0,2)\nlocal b = math[\"lerp\"](0,1,.5)\n";
    let emitted = emit_tua_source("src/main.tua", source).unwrap();
    assert!(
        emitted.contains("math.clamp = math.clamp or function"),
        "{emitted}"
    );
    assert!(
        emitted.contains("math.lerp = math.lerp or function"),
        "{emitted}"
    );
    assert!(emitted.contains("-- keep"), "{emitted}");
}
#[test]
fn save_runtime_is_injected_only_for_unshadowed_tua_references() {
    let emitted = emit_tua_source(
        "src/profile.tua",
        "local profile = Save.contract({slot = \"profile\", version = 1, schema = Save.record({score = Save.number(0)})})\nreturn profile\n",
    )
    .expect("save contracts should emit");
    assert!(
        emitted.starts_with("local Save = require(\"tuasave\")\n"),
        "{emitted}"
    );
    assert_eq!(emitted.matches("require(\"tuasave\")").count(), 1);

    let forwarded = emit_tua_source(
        "src/profile.tua",
        "local serializer = Save\nreturn serializer.number(0)\n",
    )
    .expect("forwarded Save module should emit");
    assert!(
        forwarded.starts_with("local Save = require(\"tuasave\")\n"),
        "{forwarded}"
    );

    let property = emit_tua_source(
        "src/profile.tua",
        "local metadata = {Save = {value = 3}}\nreturn metadata.Save.value\n",
    )
    .expect("ordinary Save property should emit");
    assert!(!property.contains("tuasave"), "{property}");

    let shadowed = emit_tua_source(
        "src/profile.tua",
        "local Save = require(\"custom_save\")\nreturn Save.contract({})\n",
    )
    .expect("custom Save binding should emit");
    assert!(!shadowed.contains("tuasave"), "{shadowed}");

    let unused = emit_tua_source("src/profile.tua", "return {score = 0}\n")
        .expect("ordinary Tua should emit");
    assert!(!unused.contains("tuasave"), "{unused}");
}

#[test]
fn indexed_compound_assignment_keeps_rhs_source_provenance() {
    let emitted = emit_tua_source_artifact(
        "src/indexed-lines.tua",
        "local rows = {1}\nrows[1] +=\n  missing_value()\n",
    )
    .expect("indexed update should emit");
    let line = emitted
        .code
        .lines()
        .position(|line| line.contains("missing_value"))
        .unwrap();
    assert_eq!(emitted.provenance[line].source_span.start.line, 3);
}

#[test]
fn indexed_compound_assignment_preserves_comments_inside_key() {
    let emitted = emit_tua_source(
        "src/commented-index.tua",
        "values[-- key comment\n nextKey() -- after key\n] += 1\n",
    )
    .expect("key comments should survive capture");
    assert!(emitted.contains("-- key comment"), "{emitted}");
    assert!(emitted.contains("-- after key"), "{emitted}");
}
