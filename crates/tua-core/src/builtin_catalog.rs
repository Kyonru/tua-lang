//! Static game type names and schemas used by stock Lua documentation tools.

use crate::{audio, input, object_pool, save, signal, sprite, state_machine, store, vector, Type};

pub(crate) fn builtin_type_names() -> impl Iterator<Item = &'static str> {
    [
        vector::builtin_type_names(),
        sprite::builtin_type_names(),
        signal::builtin_type_names(),
        object_pool::builtin_type_names(),
        state_machine::builtin_type_names(),
        store::builtin_type_names(),
        input::builtin_type_names(),
        audio::builtin_type_names(),
    ]
    .into_iter()
    .flatten()
    .copied()
    .chain([
        "LoveColor",
        crate::lua::OS_DATE_TABLE_TYPE,
        crate::lua::OS_DATE_INPUT_TYPE,
    ])
}

pub(crate) fn builtin_aliases() -> impl Iterator<Item = (String, Type)> {
    [
        vec![(vector::TYPE_NAME.to_owned(), vector::vec2_type())],
        sprite::builtin_aliases(),
        vec![(signal::TYPE_NAME.to_owned(), signal::signal_bus_type())],
        object_pool::builtin_aliases(),
        state_machine::builtin_aliases(),
        store::builtin_aliases(),
        input::builtin_aliases(),
        audio::builtin_aliases(),
        vec![
            ("LoveColor".to_owned(), Type::array(Type::number())),
            (
                crate::lua::OS_DATE_TABLE_TYPE.to_owned(),
                crate::lua::os_date_table_type(),
            ),
            (
                crate::lua::OS_DATE_INPUT_TYPE.to_owned(),
                crate::lua::os_date_input_type(),
            ),
        ],
        save::builtin_aliases(),
    ]
    .into_iter()
    .flatten()
}
