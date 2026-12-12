use full_moon::ast::{Expression, FunctionCall};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::types::{FunctionType, Type, TypeEnvironment, TypedFunction};
use crate::{
    audio, ecs, input, object_pool, signal, sprite, state_machine, store, vector, Diagnostic,
    ParsedSource, TableField,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BuiltinDomain {
    Vector,
    Sprite,
    Signal,
    ObjectPool,
    StateMachine,
    Store,
    Input,
    Audio,
    Ecs,
}

const DEFAULT_DOMAINS: &[BuiltinDomain] = &[
    BuiltinDomain::Vector,
    BuiltinDomain::Sprite,
    BuiltinDomain::Signal,
    BuiltinDomain::ObjectPool,
    BuiltinDomain::StateMachine,
    BuiltinDomain::Store,
    BuiltinDomain::Input,
    BuiltinDomain::Audio,
];

const MEMBER_DOMAINS: &[BuiltinDomain] = &[
    BuiltinDomain::Ecs,
    BuiltinDomain::Sprite,
    BuiltinDomain::Signal,
    BuiltinDomain::ObjectPool,
    BuiltinDomain::StateMachine,
    BuiltinDomain::Store,
    BuiltinDomain::Input,
    BuiltinDomain::Audio,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BuiltinDomainRegistry {
    ecs_enabled: bool,
    i18n_enabled: bool,
}

impl BuiltinDomainRegistry {
    pub(crate) const fn standard() -> Self {
        Self {
            ecs_enabled: false,
            i18n_enabled: false,
        }
    }

    pub(crate) const fn with_ecs(ecs_enabled: bool) -> Self {
        Self {
            ecs_enabled,
            i18n_enabled: false,
        }
    }

    pub(crate) const fn with_features(ecs_enabled: bool, i18n_enabled: bool) -> Self {
        Self {
            ecs_enabled,
            i18n_enabled,
        }
    }

    pub(crate) const fn i18n_enabled(self) -> bool {
        self.i18n_enabled
    }

    pub(crate) fn domains(self) -> impl Iterator<Item = BuiltinDomain> {
        DEFAULT_DOMAINS
            .iter()
            .copied()
            .chain(self.ecs_enabled.then_some(BuiltinDomain::Ecs))
    }

    pub(crate) fn builtin_type_names(self) -> Vec<&'static str> {
        self.domains()
            .flat_map(BuiltinDomain::builtin_type_names)
            .chain([
                "LoveColor",
                crate::lua::OS_DATE_TABLE_TYPE,
                crate::lua::OS_DATE_INPUT_TYPE,
            ])
            .chain(self.i18n_enabled.then_some(crate::i18n::KEY_TYPE))
            .chain(self.i18n_enabled.then_some(crate::i18n::LOCALE_TYPE))
            .collect()
    }

    pub(crate) fn builtin_aliases(self) -> Vec<(String, Type)> {
        self.domains()
            .flat_map(BuiltinDomain::builtin_aliases)
            .chain([
                ("LoveColor".to_owned(), Type::array(Type::number())),
                (
                    crate::lua::OS_DATE_TABLE_TYPE.to_owned(),
                    crate::lua::os_date_table_type(),
                ),
                (
                    crate::lua::OS_DATE_INPUT_TYPE.to_owned(),
                    crate::lua::os_date_input_type(),
                ),
            ])
            .chain(
                self.i18n_enabled
                    .then(crate::i18n::builtin_aliases)
                    .into_iter()
                    .flatten(),
            )
            .chain(crate::save::builtin_aliases())
            .collect()
    }

    pub(crate) fn shared_builtin_aliases(self) -> Arc<BTreeMap<String, Type>> {
        static CACHE: [OnceLock<Arc<BTreeMap<String, Type>>>; 4] = [const { OnceLock::new() }; 4];
        let cache = &CACHE[(self.ecs_enabled as usize) * 2 + self.i18n_enabled as usize];
        cache
            .get_or_init(|| Arc::new(self.builtin_aliases().into_iter().collect()))
            .clone()
    }

    pub(crate) fn shared_builtin_locals(
        self,
        locals: BTreeMap<String, Type>,
        save_enabled: bool,
    ) -> Arc<BTreeMap<String, Type>> {
        static CACHE: [OnceLock<Arc<BTreeMap<String, Type>>>; 8] = [const { OnceLock::new() }; 8];
        let cache = &CACHE[((self.ecs_enabled as usize) * 2 + self.i18n_enabled as usize) * 2
            + save_enabled as usize];
        cache.get_or_init(|| Arc::new(locals)).clone()
    }

    pub(crate) fn defines_alias(self, name: &str, ty: &Type) -> bool {
        self.shared_builtin_aliases().get(name) == Some(ty)
    }

    pub(crate) fn builtin_locals(self) -> Vec<(String, Type)> {
        let mut locals = if self.ecs_enabled {
            ecs::builtin_locals()
        } else {
            Vec::new()
        };
        if self.i18n_enabled {
            locals.extend(crate::i18n::builtin_locals());
        }
        locals.extend(crate::save::builtin_locals());
        locals
    }

    pub(crate) fn constructor_domain(self, name: &str) -> Option<BuiltinDomain> {
        self.domains().find(|domain| domain.is_constructor(name))
    }

    pub(crate) fn constructor(self, name: &str) -> Option<BuiltinConstructor> {
        let domain = self.constructor_domain(name)?;
        domain.constructor()
    }

    pub(crate) fn runtime_module_type(self, module: &str) -> Option<Type> {
        let constructor = |domain: BuiltinDomain| {
            self.domains()
                .any(|candidate| candidate == domain)
                .then_some(domain)
                .and_then(BuiltinDomain::constructor)
                .map(|constructor| Type::Function(constructor.function_type()))
        };

        match module {
            "shove" => Some(crate::builtin_module::module_type(
                &crate::builtin_module::SHOVE,
            )),
            "tuaboundedqueue" => Some(crate::bounded_queue::module_type()),
            "tuadialogue" => Some(crate::dialogue::module_type()),
            vector::RUNTIME_MODULE => constructor(BuiltinDomain::Vector),
            signal::RUNTIME_MODULE => constructor(BuiltinDomain::Signal),
            object_pool::RUNTIME_MODULE => constructor(BuiltinDomain::ObjectPool),
            store::RUNTIME_MODULE => constructor(BuiltinDomain::Store),
            audio::RUNTIME_MODULE => constructor(BuiltinDomain::Audio),
            state_machine::RUNTIME_MODULE => constructor(BuiltinDomain::StateMachine)
                .map(|ty| Type::table([("create", TableField::required(ty))])),
            input::RUNTIME_MODULE => constructor(BuiltinDomain::Input)
                .map(|ty| Type::table([("new", TableField::required(ty))])),
            ecs::RUNTIME_MODULE if self.ecs_enabled => ecs::builtin_locals()
                .into_iter()
                .find_map(|(name, ty)| (name == ecs::MODULE_NAME).then_some(ty)),
            crate::i18n::RUNTIME_MODULE if self.i18n_enabled => crate::i18n::builtin_locals()
                .into_iter()
                .find_map(|(name, ty)| (name == crate::i18n::MODULE_NAME).then_some(ty)),
            crate::save::RUNTIME_MODULE => crate::save::builtin_locals()
                .into_iter()
                .find_map(|(name, ty)| (name == crate::save::MODULE_NAME).then_some(ty)),
            runtime if runtime == crate::builtin_module::TWEEN.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::TWEEN),
            ),
            runtime if runtime == crate::builtin_module::PGM.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::PGM),
            ),
            runtime if runtime == crate::builtin_module::SCENE3D.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::SCENE3D),
            ),
            runtime if runtime == crate::builtin_module::CAMERA.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::CAMERA),
            ),
            runtime if runtime == crate::builtin_module::ROT.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::ROT),
            ),
            runtime if runtime == crate::builtin_module::BEHAVIOR_TREE.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::BEHAVIOR_TREE),
            ),
            runtime if runtime == crate::builtin_module::LOG.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::LOG),
            ),
            runtime if runtime == crate::builtin_module::AUDIO_DESIGN.runtime => Some(
                crate::builtin_module::module_type(&crate::builtin_module::AUDIO_DESIGN),
            ),
            _ => None,
        }
    }

    pub(crate) fn runtime_module_type_from_call(self, call: &FunctionCall) -> Option<Type> {
        let module = crate::bundled_runtime::required_module_from_call(call)?;
        self.runtime_module_type(&module)
    }

    pub(crate) fn imported_constructor_domain_from_bindings(
        self,
        bindings: &std::collections::BTreeMap<String, String>,
        parts: &[String],
    ) -> Option<BuiltinDomain> {
        let (receiver, fields) = parts.split_first()?;
        self.imported_constructor_domain_for_module(bindings.get(receiver)?, fields)
    }

    fn imported_constructor_domain_for_module(
        self,
        module: &str,
        fields: &[String],
    ) -> Option<BuiltinDomain> {
        let (domain, expected_fields) = match module {
            vector::RUNTIME_MODULE => (BuiltinDomain::Vector, &[][..]),
            signal::RUNTIME_MODULE => (BuiltinDomain::Signal, &[][..]),
            object_pool::RUNTIME_MODULE => (BuiltinDomain::ObjectPool, &[][..]),
            store::RUNTIME_MODULE => (BuiltinDomain::Store, &[][..]),
            audio::RUNTIME_MODULE => (BuiltinDomain::Audio, &[][..]),
            state_machine::RUNTIME_MODULE => (BuiltinDomain::StateMachine, &["create"][..]),
            input::RUNTIME_MODULE => (BuiltinDomain::Input, &["new"][..]),
            _ => return None,
        };

        (fields == expected_fields && self.domains().any(|candidate| candidate == domain))
            .then_some(domain)
    }

    pub(crate) fn typed_member(
        self,
        environment: &TypeEnvironment,
        receiver_type: &Type,
        member: &str,
    ) -> Option<TypedFunction> {
        MEMBER_DOMAINS
            .iter()
            .find_map(|domain| domain.typed_member(environment, receiver_type, member))
    }

    pub(crate) fn method_return_types_from_call(
        self,
        receiver_type: &Type,
        call: &FunctionCall,
        mut type_of_expression: impl FnMut(&Expression) -> Option<Type>,
    ) -> Option<Vec<Type>> {
        if self.ecs_enabled {
            let component_type =
                ecs::component_argument(receiver_type, call).and_then(&mut type_of_expression);
            if let Some(returns) =
                ecs::inferred_method_return_types(receiver_type, call, component_type.as_ref())
            {
                return Some(returns);
            }
        }

        self.domains()
            .find_map(|domain| domain.method_return_types_from_direct_type(receiver_type, call))
    }

    pub(crate) fn diagnostics(
        self,
        parsed: &ParsedSource,
        environment: &TypeEnvironment,
    ) -> Vec<Diagnostic> {
        let mut diagnostics = signal::event_schema_diagnostics(parsed, environment);

        if environment.local(state_machine::CONSTRUCTOR_NAME).is_none()
            && environment
                .function(state_machine::CONSTRUCTOR_NAME)
                .is_none()
        {
            diagnostics.extend(state_machine::config_diagnostics(parsed));
        }

        if environment.local(input::CONSTRUCTOR_NAME).is_none()
            && environment.function(input::CONSTRUCTOR_NAME).is_none()
        {
            diagnostics.extend(input::config_diagnostics(parsed));
        }

        if environment.local(audio::CONSTRUCTOR_NAME).is_none()
            && environment.function(audio::CONSTRUCTOR_NAME).is_none()
        {
            diagnostics.extend(audio::config_diagnostics(parsed));
        }

        if parsed.raw.language == crate::ParsedLanguage::Tua {
            diagnostics.extend(crate::save::config_diagnostics(parsed));
        }

        diagnostics
    }
}

#[derive(Clone, Debug)]
pub(crate) enum BuiltinConstructor {
    Function(FunctionType),
    Typed(Box<TypedFunction>),
}

impl BuiltinConstructor {
    pub(crate) fn function_type(&self) -> FunctionType {
        match self {
            Self::Function(function) => function.clone(),
            Self::Typed(function) => function
                .as_type()
                .and_then(|ty| match ty {
                    Type::Function(function) => Some(function),
                    _ => None,
                })
                .expect("built-in constructor signatures must be fully typed"),
        }
    }
}

impl BuiltinDomain {
    pub(crate) fn builtin_type_names(self) -> impl Iterator<Item = &'static str> {
        let names = match self {
            Self::Vector => vector::builtin_type_names(),
            Self::Sprite => sprite::builtin_type_names(),
            Self::Signal => signal::builtin_type_names(),
            Self::ObjectPool => object_pool::builtin_type_names(),
            Self::StateMachine => state_machine::builtin_type_names(),
            Self::Store => store::builtin_type_names(),
            Self::Input => input::builtin_type_names(),
            Self::Audio => audio::builtin_type_names(),
            Self::Ecs => ecs::builtin_type_names(),
        };

        names.iter().copied()
    }

    pub(crate) fn builtin_aliases(self) -> Vec<(String, Type)> {
        match self {
            Self::Vector => vec![(vector::TYPE_NAME.to_owned(), vector::vec2_type())],
            Self::Sprite => sprite::builtin_aliases(),
            Self::Signal => vec![(signal::TYPE_NAME.to_owned(), signal::signal_bus_type())],
            Self::ObjectPool => object_pool::builtin_aliases(),
            Self::StateMachine => state_machine::builtin_aliases(),
            Self::Store => store::builtin_aliases(),
            Self::Input => input::builtin_aliases(),
            Self::Audio => audio::builtin_aliases(),
            Self::Ecs => ecs::builtin_aliases(),
        }
    }

    pub(crate) fn is_constructor(self, name: &str) -> bool {
        match self {
            Self::Vector => vector::is_constructor(name),
            Self::Sprite => sprite::is_helper(name),
            Self::Signal => signal::is_constructor(name),
            Self::ObjectPool => object_pool::is_constructor(name),
            Self::StateMachine => state_machine::is_constructor(name),
            Self::Store => store::is_constructor(name),
            Self::Input => input::is_constructor(name),
            Self::Audio => audio::is_constructor(name),
            Self::Ecs => false,
        }
    }

    pub(crate) const fn preserves_literal_unions(self) -> bool {
        matches!(
            self,
            Self::Sprite | Self::StateMachine | Self::Input | Self::Audio
        )
    }

    pub(crate) fn inferred_constructor_return_type(
        self,
        call: &FunctionCall,
        first_argument_type: Option<&Type>,
    ) -> Option<Type> {
        match self {
            Self::Sprite => sprite::sprite_sheet_type_from_call(call)
                .or_else(|| Some(Type::alias(sprite::TYPE_NAME))),
            Self::StateMachine => state_machine::machine_type_from_call(call)
                .or_else(|| Some(Type::alias(state_machine::TYPE_NAME))),
            Self::Input => {
                input::input_type_from_call(call).or_else(|| Some(Type::alias(input::TYPE_NAME)))
            }
            Self::Audio => {
                audio::audio_type_from_call(call).or_else(|| Some(Type::alias(audio::TYPE_NAME)))
            }
            Self::ObjectPool => Some(
                first_argument_type
                    .map(object_pool::pool_type_from_options)
                    .unwrap_or_else(|| Type::alias(object_pool::TYPE_NAME)),
            ),
            Self::Store => Some(
                first_argument_type
                    .map(store::store_type_from_initial)
                    .unwrap_or_else(|| Type::alias(store::TYPE_NAME)),
            ),
            Self::Vector | Self::Signal | Self::Ecs => None,
        }
    }

    pub(crate) fn constructor(self) -> Option<BuiltinConstructor> {
        match self {
            Self::Vector => Some(BuiltinConstructor::Function(vector::constructor_type())),
            Self::Sprite => Some(BuiltinConstructor::Typed(
                Box::new(sprite::typed_function()),
            )),
            Self::Signal => Some(BuiltinConstructor::Function(signal::constructor_type())),
            Self::ObjectPool => Some(BuiltinConstructor::Typed(Box::new(
                object_pool::constructor_typed_function(),
            ))),
            Self::StateMachine => Some(BuiltinConstructor::Typed(Box::new(
                state_machine::constructor_typed_function(),
            ))),
            Self::Store => Some(BuiltinConstructor::Typed(Box::new(
                store::constructor_typed_function(),
            ))),
            Self::Input => Some(BuiltinConstructor::Typed(Box::new(
                input::constructor_typed_function(),
            ))),
            Self::Audio => Some(BuiltinConstructor::Typed(Box::new(
                audio::constructor_typed_function(),
            ))),
            Self::Ecs => None,
        }
    }

    fn typed_member(
        self,
        environment: &TypeEnvironment,
        receiver_type: &Type,
        member: &str,
    ) -> Option<TypedFunction> {
        match self {
            Self::Ecs => ecs::typed_member(environment, receiver_type, member),
            Self::Signal if signal::type_is_signal_bus(environment, receiver_type) => {
                signal::typed_method(member)
            }
            Self::ObjectPool => object_pool::typed_member(environment, receiver_type, member),
            Self::StateMachine => state_machine::typed_member(environment, receiver_type, member),
            Self::Store => store::typed_member(environment, receiver_type, member),
            Self::Input => input::typed_member(environment, receiver_type, member),
            Self::Audio => audio::typed_member(environment, receiver_type, member),
            Self::Sprite => sprite::typed_member(environment, receiver_type, member),
            Self::Vector | Self::Signal => None,
        }
    }

    fn method_return_types_from_direct_type(
        self,
        receiver_type: &Type,
        call: &FunctionCall,
    ) -> Option<Vec<Type>> {
        match self {
            Self::Input => input::method_return_types_from_direct_type(receiver_type, call),
            Self::Vector
            | Self::Sprite
            | Self::Signal
            | Self::ObjectPool
            | Self::StateMachine
            | Self::Store
            | Self::Audio
            | Self::Ecs => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_alias_identity_preserves_names_types_and_ecs_configuration() {
        for registry in [
            BuiltinDomainRegistry::standard(),
            BuiltinDomainRegistry::with_ecs(true),
        ] {
            let aliases = registry.builtin_aliases();
            let cached = registry.shared_builtin_aliases();
            assert_eq!(aliases.len(), cached.len(), "built-in names must be unique");
            for (name, ty) in aliases {
                assert!(registry.defines_alias(&name, &ty), "{name}");
                assert!(
                    !registry.defines_alias(&name, &Type::Any),
                    "shadowed {name}"
                );
            }
            assert!(!registry.defines_alias("UserClass", &Type::Any));
        }
        let ecs = BuiltinDomainRegistry::with_ecs(true).shared_builtin_aliases();
        assert!(!BuiltinDomainRegistry::standard()
            .defines_alias(ecs::WORLD_TYPE, &ecs[ecs::WORLD_TYPE]));
    }

    #[test]
    fn registry_keeps_ecs_explicit_and_constructor_order_stable() {
        let standard = BuiltinDomainRegistry::standard();
        let with_ecs = BuiltinDomainRegistry::with_ecs(true);

        assert!(!standard.builtin_type_names().contains(&ecs::WORLD_TYPE));
        assert!(with_ecs.builtin_type_names().contains(&ecs::WORLD_TYPE));
        assert_eq!(
            standard.constructor_domain(state_machine::CONSTRUCTOR_NAME),
            Some(BuiltinDomain::StateMachine)
        );
    }
}
