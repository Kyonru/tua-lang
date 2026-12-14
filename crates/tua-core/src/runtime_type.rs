pub(crate) const LUAJIT_TYPE_NAMES: &[&str] = &[
    "nil", "boolean", "userdata", "number", "string", "table", "function", "thread", "cdata",
];

pub(crate) fn unrecognized_name(name: &str, love_object: bool) -> Option<String> {
    let (names, kind, expected) = if love_object {
        (
            crate::lua::love_type_names(),
            "LOVE object type",
            "a LOVE 11.x object type name",
        )
    } else {
        (
            LUAJIT_TYPE_NAMES,
            "LuaJIT runtime type",
            "a value returned by the built-in `type(...)`",
        )
    };
    if names.contains(&name) {
        return None;
    }
    let explanation = names
        .iter()
        .find(|candidate| candidate.eq_ignore_ascii_case(name))
        .map_or_else(
            || format!("expected {expected}"),
            |candidate| format!("did you mean `{candidate}`?"),
        );
    Some(format!("unknown {kind} name `{name}`; {explanation}"))
}
