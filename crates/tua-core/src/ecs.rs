mod graph;

pub use graph::{
    EcsAccessKind, EcsComponent, EcsComponentField, EcsComponentUse, EcsGraph, EcsInsight,
    EcsInsightKind, EcsQuery, EcsQueryKind, EcsSystem,
};

pub(crate) const MODULE_NAME: &str = "ecs";

pub(crate) const PREFERRED_MODULE_NAME: &str = "ECS";

pub(crate) const RUNTIME_MODULE: &str = "tuaecs";

pub(crate) const fn module_documentation() -> &'static str {
    "Built-in data-oriented ECS helpers. Define components, create a world, then update matching entities through queries or systems."
}

pub(crate) const fn workflow_snippet() -> &'static str {
    "local ${1:Position} = ECS.component(\"${1:Position}\", { ${2:x} = \"${3:number}\" })\nlocal ${4:world} = ECS.world()\nlocal ${5:entity} = ${4:world}:create()\n${4:world}:add(${5:entity}, ${1:Position}, { ${2:x} = ${6:0} })\n${0}"
}

pub(crate) fn runtime_source() -> &'static str {
    include_str!("../../../vendor/runtime/tuaecs.lua")
}

pub(crate) const WORLD_TYPE: &str = "EcsWorld";
pub(crate) const ENTITY_ID_TYPE: &str = "EcsEntityId";
pub(crate) const COMPONENT_TYPE: &str = "EcsComponent";
pub(crate) const SYSTEM_TYPE: &str = "EcsSystem";
pub(crate) const QUERY_TYPE: &str = "EcsQuery";

const BUILTIN_TYPE_NAMES: &[&str] = &[
    WORLD_TYPE,
    ENTITY_ID_TYPE,
    COMPONENT_TYPE,
    SYSTEM_TYPE,
    QUERY_TYPE,
];

pub(crate) fn builtin_type_names() -> &'static [&'static str] {
    BUILTIN_TYPE_NAMES
}
