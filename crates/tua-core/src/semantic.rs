use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use full_moon::ast::{
    self, Call, Expression, Field, FunctionArgs, FunctionCall, Index, LastStmt, Prefix, Suffix,
    TableConstructor, Var,
};
use full_moon::node::Node;
use full_moon::visitors::Visitor;

use crate::asset::{self, AssetLoaderKind};
use crate::ast_utils::{
    assignment_expression_for_local, field_chain_before_first_call,
    plain_field_chain_from_expression, plain_field_chain_from_var,
};
use crate::love_conf;
use crate::lua::{self, LuaItem, LuaItemKind};
use crate::module_index::{
    required_module_export_for_fields, required_module_export_type_for_fields,
    required_module_exports_for_receiver, ModuleExportField, ModuleExports,
};
use crate::narrowing::{
    directly_assigned_name, name_assigned_between, narrowed_type_at_position, type_may_be_nil,
};
use crate::semantic_domains::BuiltinDomainRegistry;
use crate::types::{
    deduplicate_inferred_types, FunctionType, MetatableFacts, PrimitiveType, TableField, Type,
    TypeEnvironment, TypedFunction,
};
use crate::{
    ecs, input, object_pool, signal, sprite, state_machine, store, vector, ParsedLanguage,
    ParsedSource, SourcePosition, SourceSpan, TypedParameter,
};

const MAX_SEMANTIC_INFERENCE_DEPTH: usize = 32;

pub(crate) struct SemanticModel<'a> {
    parsed: &'a ParsedSource,
    environment: &'a TypeEnvironment,
    shadowed_names: OnceCell<BTreeSet<String>>,
    runtime_imports: OnceCell<BTreeMap<String, String>>,
    /// Names being resolved right now, by line, column, and an exact interned
    /// name identity. Some paths re-enter name inference without carrying the
    /// depth, so a value that depends on itself would otherwise recurse until
    /// the stack overflows.
    resolving_names: RefCell<BTreeSet<(usize, usize, usize)>>,
    resolution_name_ids: RefCell<BTreeMap<String, usize>>,
}

pub(crate) struct LocalInitializerInference {
    pub(crate) ty: Type,
    pub(crate) expression_span: Option<SourceSpan>,
}

#[derive(Default)]
struct FunctionBodyCollector {
    bodies: Vec<ast::FunctionBody>,
}

#[derive(Default)]
struct FunctionCallCollector {
    calls: Vec<FunctionCall>,
}

#[derive(Default)]
struct ShadowedNameCollector {
    names: BTreeSet<String>,
}

impl Visitor for FunctionBodyCollector {
    fn visit_function_body(&mut self, body: &ast::FunctionBody) {
        self.bodies.push(body.clone());
    }
}

impl Visitor for FunctionCallCollector {
    fn visit_function_call(&mut self, call: &FunctionCall) {
        self.calls.push(call.clone());
    }
}

impl Visitor for ShadowedNameCollector {
    fn visit_local_assignment(&mut self, local: &ast::LocalAssignment) {
        self.names.extend(local.names().iter().map(token_text));
    }

    fn visit_local_function(&mut self, function: &ast::LocalFunction) {
        self.names.insert(token_text(function.name()));
    }

    fn visit_function_body(&mut self, body: &ast::FunctionBody) {
        self.names
            .extend(body.parameters().iter().filter_map(|parameter| {
                let ast::Parameter::Name(name) = parameter else {
                    return None;
                };

                Some(token_text(name))
            }));
    }

    fn visit_numeric_for(&mut self, for_stmt: &ast::NumericFor) {
        self.names.insert(token_text(for_stmt.index_variable()));
    }

    fn visit_generic_for(&mut self, for_stmt: &ast::GenericFor) {
        self.names.extend(for_stmt.names().iter().map(token_text));
    }
}

impl<'a> SemanticModel<'a> {
    pub(crate) fn new(parsed: &'a ParsedSource, environment: &'a TypeEnvironment) -> Self {
        Self {
            parsed,
            environment,
            shadowed_names: OnceCell::new(),
            runtime_imports: OnceCell::new(),
            resolving_names: RefCell::new(BTreeSet::new()),
            resolution_name_ids: RefCell::new(BTreeMap::new()),
        }
    }

    fn runtime_imports(&self) -> &BTreeMap<String, String> {
        self.runtime_imports.get_or_init(|| {
            crate::module_index::require_bindings_for_parsed_source(self.parsed)
                .into_iter()
                .filter(|binding| crate::is_bundled_runtime_module(&binding.module))
                .map(|binding| (binding.alias, binding.module))
                .collect()
        })
    }

    fn unshadowed_lua_function(&self, parts: &[String]) -> Option<LuaItem> {
        let [root] = parts else {
            return None;
        };
        if !self.is_unshadowed_lua_root(root) {
            return None;
        }

        if self.environment.has_busted_globals() {
            if let Some(item) =
                crate::busted::hover_item(parts).filter(|item| item.kind == LuaItemKind::Function)
            {
                return Some(item);
            }
        }

        lua::hover_item(parts).filter(|item| item.kind == LuaItemKind::Function)
    }

    fn is_unshadowed_lua_root(&self, root: &str) -> bool {
        self.environment.local(root).is_none()
            && self.environment.function(root).is_none()
            && !self
                .shadowed_names
                .get_or_init(|| {
                    let mut collector = ShadowedNameCollector::default();
                    collector.visit_ast(&self.parsed.ast);
                    collector.names
                })
                .contains(root)
    }

    fn table_remove_result(
        &self,
        call: &FunctionCall,
        parts: &[String],
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        if parts != ["table", "remove"]
            || self.environment.table_remove_is_overridden()
            || !self.is_unshadowed_lua_root("table")
            || self.environment.function("table.remove").is_some()
        {
            return None;
        }
        let argument = lua::first_call_argument(call)?;
        let collection =
            self.type_of_expression_return_at_depth(argument, position, 0, depth + 1)?;
        lua::table_remove_return_type(self.environment.resolve_aliases(&collection))
    }

    pub(crate) fn type_of_name(&self, name: &str, position: SourcePosition) -> Option<Type> {
        self.type_of_name_at_depth(name, position, 0)
    }

    pub(crate) fn type_of_local_assignment(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<Type> {
        let local = self.local_assignment_value(name, position)?;

        let ty = match local.expression {
            Some(expression) => self
                .type_of_expression_return_at_depth(
                    expression,
                    local.evaluation_position,
                    local.return_index,
                    0,
                )
                .unwrap_or(Type::Any),
            None => Type::nil(),
        };

        Some(ty)
    }

    pub(crate) fn local_initializer_inference(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<LocalInitializerInference> {
        let local = self.local_assignment_value(name, position)?;
        let expression_span = local.expression.and_then(node_span);
        let ty = match local.expression {
            Some(Expression::String(value)) => {
                Type::string_literal(unquote_string(&value.to_string()))
            }
            Some(expression) => self.type_of_expression_return_at_depth(
                expression,
                local.evaluation_position,
                local.return_index,
                0,
            )?,
            None => Type::nil(),
        };

        Some(LocalInitializerInference {
            ty,
            expression_span,
        })
    }

    pub(crate) fn local_initializer_field_chain(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<Vec<String>> {
        let expression = self.local_assignment_value(name, position)?.expression?;

        plain_field_chain_from_expression(expression)
    }

    pub(crate) fn local_initializer_expression(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<&'a Expression> {
        self.local_assignment_value(name, position)?.expression
    }

    pub(crate) fn local_initializer_callee_chain(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<Vec<String>> {
        let mut expression = self.local_assignment_value(name, position)?.expression?;
        while let Expression::Parentheses {
            expression: inner, ..
        }
        | Expression::TypeAssertion {
            expression: inner, ..
        } = expression
        {
            expression = inner;
        }
        let Expression::FunctionCall(call) = expression else {
            return None;
        };
        field_chain_before_first_call(call)
    }

    /// Whether a local's simple field or call-result initializer ultimately
    /// reads one of the named roots. Each step uses the initializer's own
    /// evaluation position, so a later shadow or reassignment cannot create a
    /// false dependency. This is used to defer source-only editor answers
    /// when a transitive require needs project facts.
    pub(crate) fn local_initializer_depends_on_roots(
        &self,
        name: &str,
        position: SourcePosition,
        roots: &BTreeSet<String>,
    ) -> bool {
        let mut current = name.to_owned();
        let mut evaluation_position = position;
        for _ in 0..MAX_SEMANTIC_INFERENCE_DEPTH {
            if roots.contains(&current) {
                return true;
            }
            let Some(local) = self.local_assignment_value(&current, evaluation_position) else {
                return false;
            };
            let Some(mut expression) = local.expression else {
                return false;
            };
            while let Expression::Parentheses {
                expression: inner, ..
            }
            | Expression::TypeAssertion {
                expression: inner, ..
            } = expression
            {
                expression = inner;
            }
            let parts = match expression {
                Expression::Var(var) => plain_field_chain_from_var(var),
                Expression::FunctionCall(call) => field_chain_before_first_call(call),
                _ => None,
            };
            let Some(root) = parts.and_then(|parts| parts.into_iter().next()) else {
                return false;
            };
            current = root;
            evaluation_position = local.evaluation_position;
        }
        false
    }

    pub(crate) fn local_initializer_field_chain_with_position(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<(Vec<String>, SourcePosition)> {
        let local = self.local_assignment_value(name, position)?;
        Some((
            plain_field_chain_from_expression(local.expression?)?,
            local.evaluation_position,
        ))
    }

    pub(crate) fn type_of_expression_return(
        &self,
        expression: &Expression,
        position: SourcePosition,
        return_index: usize,
    ) -> Option<Type> {
        self.type_of_expression_return_at_depth(expression, position, return_index, 0)
    }

    /// Resolve a bounded expression fragment against this snapshot's environment,
    /// keeping the original query position for lexical and class scopes.
    pub(crate) fn type_of_receiver_before(
        &self,
        source: &str,
        end: SourcePosition,
        position: SourcePosition,
    ) -> Option<Type> {
        let end = crate::source_text::byte_for_position(source, end)?;
        let receiver = crate::source_text::receiver_before(source, end)?;
        self.type_of_receiver_expression(receiver, position)
    }

    pub(crate) fn type_of_receiver_expression(
        &self,
        receiver: &str,
        position: SourcePosition,
    ) -> Option<Type> {
        let ast = full_moon::parse(&format!("local __receiver = {receiver}")).ok()?;
        let ast::Stmt::LocalAssignment(local) = ast.nodes().stmts().next()? else {
            return None;
        };
        self.type_of_expression_return(local.expressions().iter().next()?, position, 0)
    }

    pub(crate) fn type_of_expression_at_position(
        &self,
        position: SourcePosition,
    ) -> Option<(Type, SourceSpan)> {
        let mut candidates = Vec::new();
        let parser_position = self
            .parsed
            .raw
            .parser_position_for_source(position)
            .unwrap_or(position);
        self.collect_expression_types_in_block(
            self.parsed.ast.nodes(),
            parser_position,
            &mut candidates,
        );

        candidates
            .into_iter()
            .filter_map(|(ty, span)| {
                let start = self.parsed.raw.parser_position_origin(span.start)?;
                let end = self.parsed.raw.parser_position_origin(span.end)?;
                (!start.class_generated && !end.class_generated).then_some((
                    ty,
                    SourceSpan {
                        start: start.source_position,
                        end: end.source_position,
                    },
                ))
            })
            .min_by_key(|(_, span)| span_size(*span))
    }

    pub(crate) fn type_of_field_chain(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<Type> {
        let (root, fields) = parts.split_first()?;

        if fields.is_empty() {
            return self.type_of_name(root, position);
        }

        if self.environment.exact_module_binding(root).is_some()
            && !self.project_module_binding_visible(root, position)
        {
            let mut current = self.type_of_name(root, position)?;
            for field in fields {
                current = resolve_table_field_type(self.environment, &current, field)?;
            }
            return Some(current);
        }

        if let Some(ty) = crate::narrowing::guarded_member_type(
            self.parsed,
            self.alias_map(),
            parts,
            position,
            |name| {
                if name == "assert" {
                    self.assertion_guard_lookup(position, 0)
                } else {
                    self.type_of_name(name, position)
                }
            },
        ) {
            return Some(ty);
        }

        if let Some(ty) = resolve_field_chain_type(self.environment, parts) {
            return Some(ty);
        }

        if let Some(ty) = required_module_export_type_for_fields(self.parsed, root, fields) {
            return Some(ty);
        }

        let mut current = self.type_of_name(root, position)?;

        for field in fields {
            current = resolve_table_field_type(self.environment, &current, field)?;
        }

        Some(current)
    }

    pub(crate) fn return_types_of_call(
        &self,
        function_call: &FunctionCall,
        position: SourcePosition,
    ) -> Vec<Type> {
        self.return_types_of_call_at_depth(function_call, position, 0)
    }

    fn return_types_of_call_at_depth(
        &self,
        function_call: &FunctionCall,
        position: SourcePosition,
        depth: usize,
    ) -> Vec<Type> {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return Vec::new();
        }
        let first = self.return_types_of_first_call(function_call, position, depth);
        crate::types::resolve_chained_call_returns(self.alias_map(), function_call, first)
    }

    fn return_types_of_first_call(
        &self,
        function_call: &FunctionCall,
        position: SourcePosition,
        depth: usize,
    ) -> Vec<Type> {
        let domains =
            BuiltinDomainRegistry::with_ecs(self.environment.alias(ecs::WORLD_TYPE).is_some());
        if let Some(ty) = domains.runtime_module_type_from_call(function_call) {
            return vec![ty];
        }

        if let Some(ty) = self.setmetatable_return_type(function_call, position) {
            return vec![ty];
        }

        let Some(parts) = field_chain_before_first_call(function_call) else {
            return self
                .return_types_of_expression_call(function_call, position, depth + 1)
                .unwrap_or_default();
        };

        if parts == ["os", "date"]
            && self.is_unshadowed_lua_root("os")
            && self.environment.function("os.date").is_none()
        {
            return vec![lua::os_date_return_type(function_call)];
        }

        if parts == ["require"] && self.is_unshadowed_lua_root("require") {
            if let Some(Expression::String(module)) = lua::first_call_argument(function_call) {
                let name = module.to_string();
                let name = name.trim().trim_matches(['\"', '\'']);
                if let Some(ty) = self.environment.required_module_type(name) {
                    return vec![ty.clone()];
                }
                if self.environment.has_project_module_types() {
                    return vec![Type::Any];
                }
                if let Some(exports) =
                    crate::module_index::resolve_required_module(&self.parsed.path, name).and_then(
                        |path| crate::module_index::required_module_exports_for_path(&path),
                    )
                {
                    return vec![exports.value_type];
                }
            }
        }

        let constructor_domain = domains
            .imported_constructor_domain_from_bindings(self.runtime_imports(), &parts)
            .or_else(|| {
                let [name] = parts.as_slice() else {
                    return None;
                };
                (self.environment.local(name).is_none()
                    && self.environment.function(name).is_none())
                .then(|| domains.constructor_domain(name))
                .flatten()
            });
        if let Some(domain) = constructor_domain {
            let argument = first_parenthesized_call_argument(function_call).and_then(|argument| {
                self.type_of_expression_return_at_depth(argument, position, 0, 1)
            });
            if let Some(ty) =
                domain.inferred_constructor_return_type(function_call, argument.as_ref())
            {
                return vec![ty];
            }
            return domain
                .constructor()
                .map(|constructor| constructor.function_type().return_types_or_any().to_vec())
                .unwrap_or_default();
        }

        if let Some(result) = self.table_remove_result(function_call, &parts, position, depth) {
            return vec![result];
        }

        if parts.as_slice() == ["rawget"]
            && self.environment.local("rawget").is_none()
            && self.environment.function("rawget").is_none()
        {
            if let Some(value) = rawget_collection_argument(function_call)
                .and_then(|argument| {
                    self.type_of_expression_return_at_depth(argument, position, 0, 1)
                })
                .and_then(|collection| self.environment.optional_index_value_type(&collection))
            {
                return vec![value];
            }
        }

        if parts.len() == 1
            && sprite::is_helper(&parts[0])
            && self.environment.local(&parts[0]).is_none()
            && self.environment.function(&parts[0]).is_none()
        {
            return vec![sprite::sprite_sheet_type_from_call(function_call)
                .unwrap_or_else(|| Type::alias(sprite::TYPE_NAME))];
        }

        if parts.len() == 1
            && state_machine::is_constructor(&parts[0])
            && self.environment.local(&parts[0]).is_none()
            && self.environment.function(&parts[0]).is_none()
        {
            return vec![state_machine::machine_type_from_call(function_call)
                .unwrap_or_else(|| Type::alias(state_machine::TYPE_NAME))];
        }

        if parts.len() == 1
            && object_pool::is_constructor(&parts[0])
            && self.environment.local(&parts[0]).is_none()
            && self.environment.function(&parts[0]).is_none()
        {
            let pool = first_parenthesized_call_argument(function_call)
                .and_then(|options| {
                    self.type_of_expression_return_at_depth(options, position, 0, 1)
                })
                .map(|options| object_pool::pool_type_from_options(&options))
                .unwrap_or_else(|| Type::alias(object_pool::TYPE_NAME));

            return vec![pool];
        }

        if parts.len() == 1
            && store::is_constructor(&parts[0])
            && self.environment.local(&parts[0]).is_none()
            && self.environment.function(&parts[0]).is_none()
        {
            let store = first_parenthesized_call_argument(function_call)
                .and_then(|initial| {
                    self.type_of_expression_return_at_depth(initial, position, 0, 1)
                })
                .map(|initial| store::store_type_from_initial(&initial))
                .unwrap_or_else(|| Type::alias(store::TYPE_NAME));

            return vec![store];
        }

        if parts.len() == 1
            && input::is_constructor(&parts[0])
            && self.environment.local(&parts[0]).is_none()
            && self.environment.function(&parts[0]).is_none()
        {
            return vec![input::input_type_from_call(function_call)
                .unwrap_or_else(|| Type::alias(input::TYPE_NAME))];
        }

        if let Some((_, receiver_parts)) = parts.split_last() {
            if let Some(receiver_type) = self.type_of_field_chain(receiver_parts, position) {
                if let Some(function) = crate::behavior_tree::typing::specialized_call(
                    &receiver_type,
                    function_call,
                    |expression| {
                        self.type_of_expression_return_at_depth(expression, position, 0, depth + 1)
                            .map(|ty| self.environment.resolve_nested_aliases(&ty))
                    },
                ) {
                    return function.return_types;
                }
                if let Some(returns) = input::method_return_types_from_call(
                    self.environment,
                    &receiver_type,
                    function_call,
                ) {
                    return returns;
                }

                let domains = BuiltinDomainRegistry::with_ecs(
                    self.environment.alias(ecs::WORLD_TYPE).is_some(),
                );
                if let Some(returns) = domains.method_return_types_from_call(
                    &receiver_type,
                    function_call,
                    |expression| {
                        self.type_of_expression_return_at_depth(expression, position, 0, 1)
                    },
                ) {
                    return returns;
                }
            }
        }

        if parts.len() == 2 && parts[1] == "new" {
            if let Some(function) = self.class_constructor_at_source_position(&parts[0], position) {
                if !function.generic_parameters.is_empty() {
                    if let Some(Type::Function(scheme)) = function.as_type() {
                        let arguments = function_call_expression_arguments(function_call)
                            .map(|argument| {
                                self.type_of_expression_return_at_depth(
                                    argument,
                                    position,
                                    0,
                                    depth + 1,
                                )
                            })
                            .collect::<Vec<_>>();
                        if let Ok(instantiated) = crate::types::instantiate_generic_function(
                            &scheme,
                            &arguments,
                            &self.environment.to_type_context(),
                        ) {
                            return instantiated.return_types_or_any().to_vec();
                        }
                    }
                }
            }
        }

        if let Some(function) = self.typed_function_for_call_parts(&parts, position) {
            if function.overloads.is_empty() && !function.generic_parameters.is_empty() {
                if let Some(Type::Function(scheme)) = function.as_type() {
                    let mut arguments = function_call_expression_arguments(function_call)
                        .map(|expression| {
                            self.type_of_expression_return_at_depth(
                                expression,
                                position,
                                0,
                                depth + 1,
                            )
                        })
                        .collect::<Vec<_>>();
                    if function_call_is_method(function_call) {
                        arguments.insert(
                            0,
                            self.type_of_field_chain(&parts[..parts.len() - 1], position),
                        );
                    }
                    if let Ok(instantiated) = crate::types::instantiate_generic_function(
                        &scheme,
                        &arguments,
                        &self.environment.to_type_context(),
                    ) {
                        return instantiated.return_types_or_any().to_vec();
                    }
                }
            }
            if !function.overloads.is_empty() {
                let mut arguments = function_call_expression_arguments(function_call)
                    .map(|expression| {
                        self.type_of_expression_return_at_depth(expression, position, 0, depth + 1)
                            .unwrap_or(Type::Any)
                    })
                    .collect::<Vec<_>>();
                if function_call
                    .suffixes()
                    .any(|suffix| matches!(suffix, Suffix::Call(Call::MethodCall(_))))
                {
                    arguments.insert(
                        0,
                        self.type_of_field_chain(&parts[..parts.len() - 1], position)
                            .unwrap_or(Type::Any),
                    );
                }
                let context = self.environment.to_type_context();
                if let Some(overload) = function.overloads.iter().find(|overload| {
                    arguments.len() >= overload.parameters.len()
                        && (overload.has_varargs || arguments.len() == overload.parameters.len())
                        && arguments.iter().enumerate().all(|(index, argument)| {
                            overload
                                .parameters
                                .get(index)
                                .map(|parameter| &parameter.ty)
                                .or(overload.vararg_type.as_ref())
                                .is_none_or(|parameter| context.is_assignable(argument, parameter))
                        })
                }) {
                    return overload.return_types_or_any();
                }
            }
        }
        self.return_types_for_call_parts(&parts, position)
    }

    fn return_types_of_expression_call(
        &self,
        call: &FunctionCall,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Vec<Type>> {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return None;
        }
        let mut current = match call.prefix() {
            Prefix::Name(name) => {
                self.type_of_name_at_depth(&token_text(name), position, depth + 1)?
            }
            Prefix::Expression(expression) => {
                self.type_of_expression_return_at_depth(expression, position, 0, depth + 1)?
            }
            _ => return None,
        };
        for suffix in call.suffixes() {
            match suffix {
                Suffix::Index(Index::Dot { name, .. }) => {
                    let name = token_text(name);
                    current = resolve_table_field_type(self.environment, &current, &name).or_else(
                        || {
                            self.lua_type_field_item(&current, &name)
                                .and_then(typed_function_from_lua_item)
                                .and_then(|function| function.as_type())
                        },
                    )?;
                }
                Suffix::Index(Index::Brackets { expression, .. }) => {
                    let key = self.index_key_type(expression, position, depth + 1)?;
                    current = resolve_index_type(self.environment, &current, &key)?;
                }
                Suffix::Call(Call::AnonymousCall(_)) => {
                    return call_metamethod_return_types(self.environment, &current)
                }
                Suffix::Call(Call::MethodCall(method)) => {
                    let name = token_text(method.name());
                    if let Some(function) =
                        resolve_table_field_type(self.environment, &current, &name)
                    {
                        return call_metamethod_return_types(self.environment, &function);
                    }
                    return self
                        .lua_type_field_item(&current, &name)
                        .map(|item| return_types_from_function_detail(item.detail));
                }
                _ => return None,
            }
        }
        None
    }

    pub(crate) fn return_types_for_call_parts(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Vec<Type> {
        let Some((root, fields)) = parts.split_first() else {
            return Vec::new();
        };

        if fields.is_empty() {
            if let Some(function) = self.function_at_source_position(root, position) {
                return function.return_types_or_any();
            }

            if let Some(item) = self.unshadowed_lua_function(parts) {
                return return_types_from_function_detail(item.detail);
            }

            if let Some(kind) = asset::loader_kind(root) {
                return vec![kind.return_type()];
            }

            if vector::is_constructor(root) {
                return vector::constructor_type().return_types_or_any().to_vec();
            }

            if sprite::is_helper(root) {
                return sprite::constructor_type().return_types_or_any().to_vec();
            }

            if signal::is_constructor(root) {
                return signal::constructor_type().return_types_or_any().to_vec();
            }

            if object_pool::is_constructor(root) {
                return object_pool::constructor_type()
                    .return_types_or_any()
                    .to_vec();
            }

            if state_machine::is_constructor(root) {
                return state_machine::constructor_type()
                    .return_types_or_any()
                    .to_vec();
            }

            if store::is_constructor(root) {
                return store::constructor_type().return_types_or_any().to_vec();
            }

            if input::is_constructor(root) && self.environment.local(root).is_none() {
                return input::constructor_type().return_types_or_any().to_vec();
            }

            if let Some(returns) = self
                .type_of_name(root, position)
                .and_then(|ty| call_metamethod_return_types(self.environment, &ty))
            {
                return returns;
            }
        }

        if fields == ["new"] {
            if let Some(function) = self.class_constructor_at_source_position(root, position) {
                return function.return_types_or_any();
            }
        }

        if let Some(Type::Function(function)) = self.type_of_field_chain(parts, position) {
            if let Some(ty) = self.constructor_call_return_type(parts, position) {
                return vec![ty];
            }

            return function.return_types_or_any().to_vec();
        }

        if !fields.is_empty() {
            if let Some(method) = parts.last() {
                if let Some(receiver_parts) = parts.get(..parts.len().saturating_sub(1)) {
                    if let Some(receiver_type) = self.type_of_field_chain(receiver_parts, position)
                    {
                        if let Some(item) = self.lua_type_field_item(&receiver_type, method) {
                            return return_types_from_function_detail(item.detail);
                        }
                    }
                }
            }
        }

        lua::hover_item(parts)
            .map(|item| return_types_from_function_detail(item.detail))
            .unwrap_or_default()
    }

    pub(crate) fn typed_function_for_call(
        &self,
        function_call: &FunctionCall,
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let parts = field_chain_before_first_call(function_call)?;
        if parts == ["table", "sort"]
            && !self.environment.table_sort_is_overridden()
            && self.is_unshadowed_lua_root("table")
            && self.environment.function("table.sort").is_none()
        {
            let collection = lua::first_call_argument(function_call).and_then(|argument| {
                self.type_of_expression_return_at_depth(argument, position, 0, 1)
            });
            if let Some(signature) = collection.and_then(|collection| {
                lua::table_sort_signature(self.environment.resolve_aliases(&collection))
            }) {
                return Some(typed_function_from_function_type(
                    Some("table.sort".into()),
                    signature,
                ));
            }
        }
        let mut function = self.typed_function_for_call_parts(&parts, position)?;
        if parts == [object_pool::CONSTRUCTOR_NAME]
            && self.is_unshadowed_lua_root(object_pool::CONSTRUCTOR_NAME)
        {
            if let Some(signature) =
                object_pool::contextual_constructor_type(function_call, |expression| {
                    self.type_of_expression_return_at_depth(expression, position, 0, 1)
                })
            {
                function = typed_function_from_function_type(
                    Some(object_pool::CONSTRUCTOR_NAME.into()),
                    signature,
                );
            }
        }
        if let Some(result) = self.table_remove_result(function_call, &parts, position, 0) {
            function.return_type = Some(result.clone());
            function.return_types = vec![result];
        }

        if let Some((_, receiver_parts)) = parts
            .split_last()
            .filter(|(method, _)| crate::behavior_tree::typing::is_constructor(method))
        {
            if let Some(receiver) = self.type_of_field_chain(receiver_parts, position) {
                if let Some(signature) = crate::behavior_tree::typing::specialized_call(
                    &receiver,
                    function_call,
                    |expression| {
                        self.type_of_expression_return_at_depth(expression, position, 0, 1)
                            .map(|ty| self.environment.resolve_nested_aliases(&ty))
                    },
                ) {
                    return Some(typed_function_from_function_type(
                        parts.last().cloned(),
                        signature,
                    ));
                }
            }
        }

        if self.environment.alias(ecs::WORLD_TYPE).is_some() {
            if let Some((_, receiver_parts)) = parts.split_last() {
                if let Some(receiver_type) = self.type_of_field_chain(receiver_parts, position) {
                    if let Some(callback) =
                        ecs::system_callback_type(&receiver_type, function_call, |expression| {
                            self.type_of_expression_return_at_depth(expression, position, 0, 1)
                        })
                    {
                        if let Some(parameter) = function.parameters.get_mut(2) {
                            parameter.ty = callback;
                        }
                    }
                    let component_type = ecs::component_argument(&receiver_type, function_call)
                        .and_then(|expression| {
                            self.type_of_expression_return_at_depth(expression, position, 0, 1)
                        });
                    if let Some(returns) = ecs::inferred_method_return_types(
                        &receiver_type,
                        function_call,
                        component_type.as_ref(),
                    ) {
                        function.return_type = Some(returns.first().cloned().unwrap_or(Type::Any));
                        function.return_types = returns;
                    }
                }
            }
        }

        Some(function)
    }

    fn class_constructor_at_source_position(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<&TypedFunction> {
        if let Some(binding) = self.local_assignment_value(name, position) {
            let origin = self.parsed.raw.parser_position_origin(binding.span.start)?;
            if !origin.class_generated {
                return None;
            }
        }
        self.environment.class_constructor(name)
    }

    pub(crate) fn function_at_source_position(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<&TypedFunction> {
        let parser_position = self
            .parsed
            .raw
            .parser_position_for_source(position)
            .or_else(|| {
                self.parsed.raw.parser_position_for_source(SourcePosition {
                    line: position.line,
                    column: 1,
                })
            })
            .unwrap_or(position);
        self.environment.function_at(name, parser_position)
    }

    fn project_module_binding_visible(&self, root: &str, position: SourcePosition) -> bool {
        let Some(module) = self.environment.exact_module_binding(root) else {
            return false;
        };
        let Some(mut expression) = self
            .local_assignment_value(root, position)
            .and_then(|local| local.expression)
        else {
            return false;
        };
        while let Expression::Parentheses {
            expression: inner, ..
        }
        | Expression::TypeAssertion {
            expression: inner, ..
        } = expression
        {
            expression = inner;
        }
        let Expression::FunctionCall(call) = expression else {
            return false;
        };
        if field_chain_before_first_call(call).as_deref() != Some(&["require".to_owned()]) {
            return false;
        }
        matches!(lua::first_call_argument(call), Some(Expression::String(value)) if unquote_string(&value.to_string()) == module)
    }

    pub(crate) fn project_module_signature(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<&TypedFunction> {
        if !self.project_module_binding_visible(parts.first()?, position) {
            return None;
        }
        let (contract, presentation) = self
            .environment
            .project_module_signature(&parts.join("."))?;
        let resolved = self
            .typed_function_for_call_parts(parts, position)?
            .as_type()?;
        (resolved == *contract).then_some(presentation)
    }

    pub(crate) fn typed_function_for_call_parts(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let (root, fields) = parts.split_first()?;
        let qualified_name = parts.join(".");

        let domains =
            BuiltinDomainRegistry::with_ecs(self.environment.alias(ecs::WORLD_TYPE).is_some());
        if let Some(domain) =
            domains.imported_constructor_domain_from_bindings(self.runtime_imports(), parts)
        {
            return domain.constructor().map(|constructor| {
                typed_function_from_function_type(
                    Some(qualified_name.clone()),
                    constructor.function_type(),
                )
            });
        }

        let project_module =
            !fields.is_empty() && self.environment.exact_module_binding(root).is_some();
        if !project_module {
            if let Some(function) = self.function_at_source_position(&qualified_name, position) {
                return Some(function.clone());
            }
        }

        if fields.is_empty() {
            if let Some(function) = self.function_at_source_position(root, position) {
                return Some(function.clone());
            }

            if let Some(item) = self.unshadowed_lua_function(parts) {
                return typed_function_from_lua_item(item);
            }

            if let Some(function) = self.typed_function_for_local_export_alias(root, position) {
                return Some(function);
            }

            if let Some(kind) = asset::loader_kind(root) {
                return Some(typed_function_from_asset_loader(kind));
            }

            if vector::is_constructor(root) {
                return Some(typed_function_from_vector_constructor());
            }

            if sprite::is_helper(root) {
                return Some(sprite::typed_function());
            }

            if signal::is_constructor(root) {
                return Some(signal::constructor_typed_function());
            }

            if object_pool::is_constructor(root) {
                return Some(object_pool::constructor_typed_function());
            }

            if state_machine::is_constructor(root) {
                return Some(state_machine::constructor_typed_function());
            }

            if store::is_constructor(root) {
                return Some(store::constructor_typed_function());
            }

            if input::is_constructor(root) && self.environment.local(root).is_none() {
                return Some(input::constructor_typed_function());
            }

            if let Some(function) = self
                .type_of_name(root, position)
                .and_then(|ty| call_metamethod_function(self.environment, &ty))
            {
                return Some(typed_function_from_function_type(
                    Some(qualified_name),
                    function,
                ));
            }
        }

        if (root == ecs::MODULE_NAME || root == ecs::PREFERRED_MODULE_NAME) && fields.len() == 1 {
            let receiver_type = self.type_of_name(root, position)?;

            if ecs::is_module_type(self.environment, &receiver_type) {
                return ecs::typed_module_function(&fields[0]);
            }
        }

        if fields == ["new"] {
            if let Some(function) = self.class_constructor_at_source_position(root, position) {
                return Some(function.clone());
            }
        }

        if let Some(function) = self.prototype_typed_function_for_call_parts(parts, position) {
            return Some(function);
        }

        if !fields.is_empty() {
            let method = parts.last()?;
            let receiver_parts = parts.get(..parts.len().saturating_sub(1))?;
            let receiver_type = self.type_of_field_chain(receiver_parts, position)?;

            if let Some(function) = domains.typed_member(self.environment, &receiver_type, method) {
                return Some(function);
            }

            if let Some(function) =
                signal_typed_method_for_receiver(self.environment, &receiver_type, method)
            {
                return Some(function);
            }
        }

        // Keep specialized domain methods above, but prefer snapshot module
        // contracts to current-file filesystem metadata for ordinary exports.
        if project_module {
            if let Some(Type::Function(function)) = self.type_of_field_chain(parts, position) {
                return Some(typed_function_from_function_type(
                    Some(qualified_name.clone()),
                    function,
                ));
            }
        }

        if !fields.is_empty() {
            if let Some(export) = required_module_export_for_fields(self.parsed, root, fields) {
                if let Some(function) =
                    typed_function_from_module_export(Some(qualified_name.clone()), export)
                {
                    return Some(function);
                }
            }
        }

        if let Some(Type::Function(function)) = self.type_of_field_chain(parts, position) {
            return Some(typed_function_from_function_type(
                Some(qualified_name),
                function,
            ));
        }

        if let Some(item) = self.lua_function_item_for_call_parts(parts, position) {
            return typed_function_from_lua_item(item);
        }

        None
    }

    fn typed_function_for_local_export_alias(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let local = self.local_assignment_value(name, position)?;
        let expression = local.expression?;
        let Expression::Var(var) = expression else {
            return None;
        };
        let parts = plain_field_chain_from_var(var)?;
        let (root, fields) = parts.split_first()?;

        if fields.is_empty() {
            return None;
        }

        required_module_export_for_fields(self.parsed, root, fields)
            .and_then(|export| typed_function_from_module_export(Some(name.to_owned()), export))
    }

    pub(crate) fn lua_function_item_for_call_parts(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<LuaItem> {
        if self.environment.has_busted_globals() {
            if let Some(item) =
                crate::busted::hover_item(parts).filter(|item| item.kind == LuaItemKind::Function)
            {
                return Some(item);
            }
        }

        if let Some(item) = lua::hover_item(parts).filter(|item| item.kind == LuaItemKind::Function)
        {
            return Some(item);
        }

        let (method, receiver_parts) = parts.split_last()?;
        let receiver_type = self.type_of_field_chain(receiver_parts, position)?;

        self.lua_type_field_item(&receiver_type, method)
            .filter(|item| item.kind == LuaItemKind::Function)
    }

    pub(crate) fn function_type_for_call_parts(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<crate::FunctionType> {
        match resolve_aliases(
            self.environment,
            &self.type_of_field_chain(parts, position)?,
            0,
        ) {
            Type::Function(function) => Some(function),
            _ => None,
        }
    }

    pub(crate) fn lua_type_field_item(&self, ty: &Type, field: &str) -> Option<LuaItem> {
        lua_type_field_item(self.environment, ty, field)
    }

    // LuaAssert is a callable table in Busted sources, but its supported
    // unshadowed call has the same truthy continuation as Lua's builtin assert.
    fn assertion_guard_lookup(&self, position: SourcePosition, depth: usize) -> Option<Type> {
        if self.environment.assert_is_overridden() {
            Some(Type::Any)
        } else if self.environment.has_busted_globals() && self.is_unshadowed_lua_root("assert") {
            None
        } else {
            self.type_of_name_without_narrowing("assert", position, depth)
        }
    }

    fn type_of_name_at_depth(
        &self,
        name: &str,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return None;
        }

        if let Some(base) = self.type_of_name_without_narrowing(name, position, depth) {
            let aliases = self.alias_map();
            if let Some(narrowed) =
                narrowed_type_at_position(self.parsed, aliases, name, position, |lookup_name| {
                    if lookup_name == "assert" {
                        self.assertion_guard_lookup(position, depth + 1)
                    } else {
                        self.type_of_name_without_narrowing(lookup_name, position, depth + 1)
                    }
                })
            {
                return Some(narrowed);
            }
            if let Some(guarded) = self.guarded_sibling_type(name, position, depth) {
                return Some(guarded);
            }

            return Some(base);
        }

        None
    }

    /// The type of `y` in `local x, y = call()` where `x` is known not to be
    /// `nil` at `position` and the call's first value guards the others.
    fn guarded_sibling_type(
        &self,
        name: &str,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        let local = self.local_assignment_value(name, position)?;
        let guard = token_text(local.guard?);
        let guard = guard.as_str();
        let Some(Expression::FunctionCall(function_call)) = local.expression else {
            return None;
        };
        let calls = function_call
            .suffixes()
            .filter(|suffix| matches!(suffix, Suffix::Call(_)))
            .count();
        if calls != 1 || !matches!(function_call.suffixes().last(), Some(Suffix::Call(_))) {
            return None;
        }
        if name_assigned_between(self.parsed, name, local.span.start, position)
            || name_assigned_between(self.parsed, guard, local.span.start, position)
        {
            return None;
        }

        let aliases = self.alias_map();
        let guard_type =
            narrowed_type_at_position(self.parsed, aliases, guard, position, |lookup_name| {
                if lookup_name == "assert" {
                    self.assertion_guard_lookup(position, depth + 1)
                } else {
                    self.type_of_name_without_narrowing(lookup_name, position, depth + 1)
                }
            })?;
        if type_may_be_nil(&guard_type) {
            return None;
        }

        let parts = field_chain_before_first_call(function_call)?;
        self.function_type_for_call_parts(&parts, local.evaluation_position)?
            .guarded_return_types?
            .get(local.return_index)
            .cloned()
    }

    fn type_of_name_without_narrowing(
        &self,
        name: &str,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return None;
        }
        // A request that is already in progress has no answer yet; the
        // caller falls back to other sources, as at the depth limit.
        let name_id = {
            let mut ids = self.resolution_name_ids.borrow_mut();
            if let Some(id) = ids.get(name) {
                *id
            } else {
                let id = ids.len();
                ids.insert(name.to_owned(), id);
                id
            }
        };
        let key = (position.line, position.column, name_id);
        if !self.resolving_names.borrow_mut().insert(key) {
            return None;
        }
        let ty = self.resolve_name_without_narrowing(name, position, depth);
        self.resolving_names.borrow_mut().remove(&key);
        ty
    }

    pub(crate) fn local_contract_at_source_position(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<&Type> {
        let position = self
            .parsed
            .raw
            .parser_position_for_source(position)
            .or_else(|| {
                self.parsed.raw.parser_position_for_source(SourcePosition {
                    line: position.line,
                    column: 1,
                })
            })
            .unwrap_or(position);
        self.environment.local_at_position(name, position)
    }

    fn resolve_name_without_narrowing(
        &self,
        name: &str,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        let parser_position = self
            .parsed
            .raw
            .parser_position_for_source(position)
            .or_else(|| {
                self.parsed.raw.parser_position_for_source(SourcePosition {
                    line: position.line,
                    column: 1,
                })
            })
            .unwrap_or(position);
        if self
            .environment
            .annotated_name_binding(name, parser_position)
            .is_some_and(|binding| binding.kind == crate::ScopeDeclarationKind::Parameter)
        {
            return self.parameter_type_at_source_position(name, position);
        }
        if self.environment.exact_module_binding(name).is_some()
            && !self.project_module_binding_visible(name, position)
        {
            if self
                .environment
                .annotated_name_binding(name, parser_position)
                .is_some()
            {
                return self
                    .local_contract_at_source_position(name, position)
                    .cloned();
            }
            if let Some(local) = self.local_assignment_value(name, position) {
                return match local.expression {
                    Some(expression) => self.type_of_expression_return_at_depth(
                        expression,
                        local.evaluation_position,
                        local.return_index,
                        depth + 1,
                    ),
                    None => Some(Type::nil()),
                };
            }
        }
        let ty = self
            .class_self_type_at_position(name, position)
            .or_else(|| {
                self.local_contract_at_source_position(name, position)
                    .cloned()
            })
            .or_else(|| love_conf::parameter_type_at_position(self.parsed, name, position))
            .or_else(|| {
                self.function_at_source_position(name, position)
                    .and_then(TypedFunction::as_type)
            })
            .or_else(|| {
                required_module_exports_for_receiver(self.parsed, name)
                    .map(module_exports_table_type)
            })
            .or_else(|| {
                let local = self.local_assignment_value(name, position)?;

                let ty = match local.expression {
                    Some(expression) => self.type_of_expression_return_at_depth(
                        expression,
                        local.evaluation_position,
                        local.return_index,
                        depth + 1,
                    )?,
                    None => Type::nil(),
                };

                Some(ty)
            })
            .or_else(|| self.loop_variable_type_at_position(name, position, depth + 1))
            .or_else(|| self.parameter_type_at_source_position(name, position))
            .or_else(|| self.environment.busted_global(name).cloned())?;

        Some(self.apply_table_mutations_to_name(name, ty, position, depth + 1))
    }

    fn class_self_type_at_position(&self, name: &str, position: SourcePosition) -> Option<Type> {
        if name != "self" {
            return None;
        }

        self.parsed
            .class_declarations
            .iter()
            .find(|class| {
                class
                    .init
                    .iter()
                    .chain(&class.methods)
                    .any(|method| contains_position(method.span, position))
            })
            .map(|class| Type::alias(class.name.clone()))
    }

    fn setmetatable_return_type(
        &self,
        function_call: &FunctionCall,
        position: SourcePosition,
    ) -> Option<Type> {
        let (target, meta) = setmetatable_arguments(function_call)?;
        if let Some(class_type) = self.class_setmetatable_instance_type(meta) {
            return Some(class_type);
        }
        let base = self.type_of_expression_return_at_depth(target, position, 0, 0)?;
        let meta = self.type_of_expression_return_at_depth(meta, position, 0, 0)?;

        Some(crate::types::MetatableFacts::from_type(&meta).apply_to_type(base))
    }

    fn class_setmetatable_instance_type(&self, expression: &Expression) -> Option<Type> {
        let Expression::Var(Var::Name(name)) = expression else {
            return None;
        };
        let name = token_text(name);

        self.parsed
            .class_declarations
            .iter()
            .any(|class| class.name == name)
            .then_some(Type::alias(name))
    }

    fn apply_table_mutations_to_name(
        &self,
        name: &str,
        ty: Type,
        position: SourcePosition,
        depth: usize,
    ) -> Type {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return ty;
        }
        let Type::Table(mut table) = ty else {
            return ty;
        };

        self.apply_table_mutations_in_block(
            self.parsed.ast.nodes(),
            name,
            position,
            depth + 1,
            &mut table,
        );

        Type::Table(table)
    }

    fn apply_table_mutations_in_block(
        &self,
        block: &ast::Block,
        name: &str,
        position: SourcePosition,
        depth: usize,
        table: &mut crate::TableShape,
    ) {
        for stmt in block.stmts() {
            if !starts_before_or_at(node_start(stmt), position) {
                continue;
            }

            match stmt {
                ast::Stmt::Assignment(assignment) => {
                    for (variable, expression) in
                        assignment.variables().iter().zip(assignment.expressions())
                    {
                        let Some(parts) = plain_field_chain_from_var(variable) else {
                            continue;
                        };
                        let Some((root, fields)) = parts.split_first() else {
                            continue;
                        };
                        if fields.is_empty() {
                            continue;
                        }

                        if root != name {
                            continue;
                        }

                        let is_self_index =
                            fields == ["__index"] && expression_is_name(expression, name);
                        if is_self_index {
                            table.mark_self_index();
                        }

                        let ty = if is_self_index {
                            Type::Table(table.clone())
                        } else {
                            self.type_of_expression_return_at_depth(
                                expression,
                                node_start(variable),
                                0,
                                depth + 1,
                            )
                            .unwrap_or(Type::Any)
                        };
                        table.insert_field_path(fields, ty);
                    }
                }
                ast::Stmt::FunctionDeclaration(function) => {
                    let Some((root, field, is_method)) = function_declaration_table_field(function)
                    else {
                        continue;
                    };

                    let path = root
                        .split('.')
                        .chain(std::iter::once(field.as_str()))
                        .map(str::to_owned)
                        .collect::<Vec<_>>();
                    if path.first().is_none_or(|root| root != name) {
                        continue;
                    }

                    let ty = self
                        .environment
                        .function(function.name().to_string().trim())
                        .and_then(TypedFunction::as_type)
                        .unwrap_or_else(|| {
                            function_type_from_body_with_receiver(function.body(), is_method)
                        });
                    if path.len() == 2
                        && is_method
                        && function_body_returns_setmetatable_self(function.body())
                    {
                        table.mark_constructor_method(&field);
                    }
                    table.insert_field_path(&path[1..], ty);
                }
                ast::Stmt::FunctionCall(function_call) => {
                    let Some((target, meta)) = setmetatable_arguments(function_call) else {
                        continue;
                    };
                    if !expression_is_name(target, name) {
                        continue;
                    }
                    let Some(meta) = self.type_of_expression_return_at_depth(
                        meta,
                        node_start(function_call),
                        0,
                        depth + 1,
                    ) else {
                        continue;
                    };

                    MetatableFacts::from_type(&meta).apply_to_table(table);
                }
                _ => {}
            }
        }
    }

    fn constructor_call_return_type(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<Type> {
        let (method, receiver_parts) = parts.split_last()?;
        let receiver_type = self.type_of_field_chain(receiver_parts, position)?;
        let Type::Table(table) = resolve_aliases(self.environment, &receiver_type, 0) else {
            return None;
        };

        (table.has_self_index() && table.is_constructor_method(method)).then_some(receiver_type)
    }

    fn prototype_typed_function_for_call_parts(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let (method, receiver_parts) = parts.split_last()?;
        let [receiver] = receiver_parts else {
            return None;
        };
        let prototype = self
            .setmetatable_prototype_for_receiver(receiver, position)
            .filter(|prototype| self.prototype_has_self_index(prototype, position))?;

        self.environment
            .function(&format!("{prototype}:{method}"))
            .or_else(|| self.environment.function(&format!("{prototype}.{method}")))
            .cloned()
    }

    fn setmetatable_prototype_for_receiver(
        &self,
        receiver: &str,
        position: SourcePosition,
    ) -> Option<String> {
        let mut candidates = Vec::new();

        for stmt in self.parsed.ast.nodes().stmts() {
            let Some(stmt_span) = node_span(stmt) else {
                continue;
            };
            if !starts_before_or_at(stmt_span.start, position) {
                continue;
            }

            match stmt {
                ast::Stmt::LocalAssignment(local) => {
                    for (name, expression) in local.names().iter().zip(local.expressions()) {
                        if token_text(name) != receiver {
                            continue;
                        }
                        let Some(prototype) = setmetatable_prototype_from_expression(expression)
                        else {
                            continue;
                        };

                        candidates.push((stmt_span.start, prototype));
                    }
                }
                ast::Stmt::Assignment(assignment) => {
                    for (variable, expression) in
                        assignment.variables().iter().zip(assignment.expressions())
                    {
                        let Var::Name(name) = variable else {
                            continue;
                        };
                        if token_text(name) != receiver {
                            continue;
                        }
                        let Some(prototype) = setmetatable_prototype_from_expression(expression)
                        else {
                            continue;
                        };

                        candidates.push((stmt_span.start, prototype));
                    }
                }
                ast::Stmt::FunctionCall(function_call) => {
                    let Some((target, meta)) = setmetatable_arguments(function_call) else {
                        continue;
                    };
                    if !expression_is_name(target, receiver) {
                        continue;
                    }
                    let Some(prototype) = expression_name(meta) else {
                        continue;
                    };

                    candidates.push((stmt_span.start, prototype));
                }
                _ => {}
            }
        }

        candidates
            .into_iter()
            .max_by_key(|(position, _)| position_key(*position))
            .map(|(_, prototype)| prototype)
    }

    fn prototype_has_self_index(&self, prototype: &str, position: SourcePosition) -> bool {
        for stmt in self.parsed.ast.nodes().stmts() {
            let Some(stmt_span) = node_span(stmt) else {
                continue;
            };
            if !starts_before_or_at(stmt_span.start, position) {
                continue;
            }
            let ast::Stmt::Assignment(assignment) = stmt else {
                continue;
            };

            for (variable, expression) in
                assignment.variables().iter().zip(assignment.expressions())
            {
                let Some(parts) = plain_field_chain_from_var(variable) else {
                    continue;
                };
                if parts.as_slice() == [prototype, "__index"]
                    && expression_is_name(expression, prototype)
                {
                    return true;
                }
            }
        }

        false
    }

    fn alias_map(&self) -> &BTreeMap<String, Type> {
        self.environment.alias_map()
    }

    fn type_of_expression_return_at_depth(
        &self,
        expression: &Expression,
        position: SourcePosition,
        return_index: usize,
        depth: usize,
    ) -> Option<Type> {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return None;
        }

        match expression {
            Expression::FunctionCall(function_call) => self
                .return_types_of_call_at_depth(function_call, position, depth + 1)
                .get(return_index)
                .cloned(),
            _ if return_index > 0 => None,
            Expression::BinaryOperator { lhs, binop, rhs } => {
                let left = self.type_of_expression_return_at_depth(lhs, position, 0, depth + 1)?;
                let right = self.type_of_expression_return_at_depth(rhs, position, 0, depth + 1)?;

                infer_binary_operator_type(self.environment, binop, &left, &right)
            }
            Expression::UnaryOperator { unop, expression } => {
                let operand =
                    self.type_of_expression_return_at_depth(expression, position, 0, depth + 1)?;

                infer_unary_operator_type(self.environment, unop, &operand)
            }
            Expression::Number(_) => Some(Type::number()),
            Expression::String(_) => Some(Type::string()),
            Expression::Symbol(symbol) => infer_symbol_type(&token_text(symbol)),
            Expression::TableConstructor(table) => {
                Some(self.type_of_table_constructor(table, position, depth + 1))
            }
            Expression::Parentheses { expression, .. }
            | Expression::TypeAssertion { expression, .. } => self
                .type_of_expression_return_at_depth(expression, position, return_index, depth + 1),
            Expression::Function(function) => Some(crate::types::inferred_function_type_from_body(
                self.parsed,
                self.environment,
                function.body(),
            )),
            Expression::Var(var) => self.type_of_var_at_depth(var, position, depth + 1),
            _ => None,
        }
    }

    fn type_of_table_constructor(
        &self,
        table: &TableConstructor,
        position: SourcePosition,
        depth: usize,
    ) -> Type {
        let mut fields = Vec::new();
        let mut array_items = Vec::new();

        for field in table.fields() {
            match field {
                Field::ExpressionKey { key, value, .. } => {
                    let ty = self
                        .type_of_expression_return_at_depth(value, position, 0, depth + 1)
                        .unwrap_or(Type::Any);

                    if let Some(key) = string_literal_expression(key) {
                        fields.push((key, TableField::required(ty)));
                    } else if expression_is_number(key) {
                        array_items.push(ty);
                    }
                }
                Field::NameKey { key, value, .. } => {
                    let key_text = token_text(key);
                    let ty = if key_text == "__index" {
                        index_type_from_expression(value).or_else(|| {
                            self.type_of_expression_return_at_depth(value, position, 0, depth + 1)
                        })
                    } else {
                        self.type_of_expression_return_at_depth(value, position, 0, depth + 1)
                    }
                    .unwrap_or(Type::Any);

                    fields.push((key_text, TableField::required(ty)));
                }
                Field::NoKey(value) => {
                    array_items.push(
                        self.type_of_expression_return_at_depth(value, position, 0, depth + 1)
                            .unwrap_or(Type::Any),
                    );
                }
                _ => {}
            }
        }

        table_or_array_type(fields, array_items)
    }

    fn collect_expression_types_in_block(
        &self,
        block: &'a ast::Block,
        position: SourcePosition,
        candidates: &mut Vec<(Type, SourceSpan)>,
    ) {
        for stmt in block.stmts() {
            if let Some(span) = node_span(stmt) {
                if !contains_position(span, position) {
                    continue;
                }
            }

            match stmt {
                ast::Stmt::Assignment(assignment) => {
                    for variable in assignment.variables() {
                        self.collect_assignment_variable_types(variable, position, candidates);
                    }

                    for expression in assignment.expressions() {
                        self.collect_expression_type(expression, position, candidates);
                    }
                }
                ast::Stmt::Do(block) => {
                    self.collect_expression_types_in_block(block.block(), position, candidates);
                }
                ast::Stmt::FunctionDeclaration(function) => {
                    self.collect_expression_types_in_block(
                        function.body().block(),
                        position,
                        candidates,
                    );
                }
                ast::Stmt::FunctionCall(function_call) => {
                    if let Some(span) = node_span(function_call) {
                        if contains_position(span, position) {
                            self.collect_function_call_expression_types(
                                function_call,
                                position,
                                candidates,
                            );
                            if let Some(ty) = self
                                .return_types_of_call(function_call, position)
                                .first()
                                .cloned()
                            {
                                candidates.push((ty, span));
                            }
                        }
                    }
                }
                ast::Stmt::GenericFor(for_stmt) => {
                    self.collect_expression_types_in_block(for_stmt.block(), position, candidates);
                }
                ast::Stmt::If(if_stmt) => {
                    self.collect_expression_type(if_stmt.condition(), position, candidates);
                    self.collect_expression_types_in_block(if_stmt.block(), position, candidates);

                    if let Some(else_ifs) = if_stmt.else_if() {
                        for else_if in else_ifs {
                            self.collect_expression_type(else_if.condition(), position, candidates);
                            self.collect_expression_types_in_block(
                                else_if.block(),
                                position,
                                candidates,
                            );
                        }
                    }

                    if let Some(else_block) = if_stmt.else_block() {
                        self.collect_expression_types_in_block(else_block, position, candidates);
                    }
                }
                ast::Stmt::LocalAssignment(local) => {
                    for expression in local.expressions() {
                        self.collect_expression_type(expression, position, candidates);
                    }
                }
                ast::Stmt::LocalFunction(function) => {
                    self.collect_expression_types_in_block(
                        function.body().block(),
                        position,
                        candidates,
                    );
                }
                ast::Stmt::NumericFor(for_stmt) => {
                    self.collect_expression_type(for_stmt.start(), position, candidates);
                    self.collect_expression_type(for_stmt.end(), position, candidates);

                    if let Some(step) = for_stmt.step() {
                        self.collect_expression_type(step, position, candidates);
                    }

                    self.collect_expression_types_in_block(for_stmt.block(), position, candidates);
                }
                ast::Stmt::Repeat(repeat) => {
                    self.collect_expression_types_in_block(repeat.block(), position, candidates);
                    self.collect_expression_type(repeat.until(), position, candidates);
                }
                ast::Stmt::While(while_stmt) => {
                    self.collect_expression_type(while_stmt.condition(), position, candidates);
                    self.collect_expression_types_in_block(
                        while_stmt.block(),
                        position,
                        candidates,
                    );
                }
                _ => {}
            }
        }

        if let Some(LastStmt::Return(return_stmt)) = block.last_stmt() {
            for expression in return_stmt.returns() {
                self.collect_expression_type(expression, position, candidates);
            }
        }
    }

    fn collect_assignment_variable_types(
        &self,
        variable: &'a Var,
        position: SourcePosition,
        candidates: &mut Vec<(Type, SourceSpan)>,
    ) {
        let Some(span) = node_span(variable) else {
            return;
        };
        if !contains_position(span, position) {
            return;
        }

        let Var::Expression(expression) = variable else {
            return;
        };

        if let Prefix::Expression(prefix) = expression.prefix() {
            self.collect_expression_type(prefix, position, candidates);
        }

        for suffix in expression.suffixes() {
            if let Suffix::Index(Index::Brackets { expression, .. }) = suffix {
                self.collect_expression_type(expression, position, candidates);
            }
        }

        let source_position = self
            .parsed
            .raw
            .parser_position_origin(position)
            .map(|origin| origin.source_position)
            .unwrap_or(position);
        if let Some(ty) = self.type_of_var_at_depth(variable, source_position, 0) {
            candidates.push((ty, span));
        }
    }

    fn collect_expression_type(
        &self,
        expression: &'a Expression,
        position: SourcePosition,
        candidates: &mut Vec<(Type, SourceSpan)>,
    ) {
        let Some(span) = node_span(expression) else {
            return;
        };
        if !contains_position(span, position) {
            return;
        }

        match expression {
            Expression::BinaryOperator { lhs, rhs, .. } => {
                self.collect_expression_type(lhs, position, candidates);
                self.collect_expression_type(rhs, position, candidates);
            }
            Expression::Function(function) => {
                self.collect_expression_types_in_block(
                    function.body().block(),
                    position,
                    candidates,
                );
            }
            Expression::FunctionCall(function_call) => {
                self.collect_function_call_expression_types(function_call, position, candidates);
            }
            Expression::Parentheses { expression, .. }
            | Expression::TypeAssertion { expression, .. }
            | Expression::UnaryOperator { expression, .. } => {
                self.collect_expression_type(expression, position, candidates);
            }
            Expression::TableConstructor(table) => {
                for field in table.fields() {
                    match field {
                        Field::ExpressionKey { key, value, .. } => {
                            self.collect_expression_type(key, position, candidates);
                            self.collect_expression_type(value, position, candidates);
                        }
                        Field::NameKey { value, .. } => {
                            self.collect_expression_type(value, position, candidates);
                        }
                        Field::NoKey(value) => {
                            self.collect_expression_type(value, position, candidates);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }

        let source_position = self
            .parsed
            .raw
            .parser_position_origin(position)
            .map(|origin| origin.source_position)
            .unwrap_or(position);
        if let Some(ty) = self.type_of_expression_return(expression, source_position, 0) {
            candidates.push((ty, span));
        }
    }

    fn collect_function_call_expression_types(
        &self,
        function_call: &'a FunctionCall,
        position: SourcePosition,
        candidates: &mut Vec<(Type, SourceSpan)>,
    ) {
        if let Prefix::Expression(expression) = function_call.prefix() {
            self.collect_expression_type(expression, position, candidates);
        }

        for suffix in function_call.suffixes() {
            match suffix {
                Suffix::Index(Index::Brackets { expression, .. }) => {
                    self.collect_expression_type(expression, position, candidates);
                }
                Suffix::Call(Call::AnonymousCall(args)) => {
                    if let FunctionArgs::Parentheses { arguments, .. } = args.as_ref() {
                        for argument in arguments {
                            self.collect_expression_type(argument, position, candidates);
                        }
                    }
                }
                Suffix::Call(Call::MethodCall(method)) => {
                    if let FunctionArgs::Parentheses { arguments, .. } = method.args() {
                        for argument in arguments {
                            self.collect_expression_type(argument, position, candidates);
                        }
                    }
                }
                Suffix::Index(Index::Dot { .. }) => {}
                _ => {}
            }
        }
    }

    fn type_of_var_at_depth(
        &self,
        var: &Var,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return None;
        }

        match var {
            Var::Name(name) => self.type_of_name_at_depth(&token_text(name), position, depth + 1),
            Var::Expression(expression) => {
                self.type_of_var_expression_at_depth(expression, position, depth + 1)
            }
            _ => None,
        }
    }

    fn type_of_var_expression_at_depth(
        &self,
        expression: &ast::VarExpression,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        if depth >= MAX_SEMANTIC_INFERENCE_DEPTH {
            return None;
        }

        if let Some(parts) = crate::ast_utils::plain_field_chain_from_var_expression(expression) {
            if let Some(ty) = crate::narrowing::guarded_member_type(
                self.parsed,
                self.alias_map(),
                &parts,
                position,
                |name| {
                    if name == "assert" {
                        self.assertion_guard_lookup(position, depth + 1)
                    } else {
                        self.type_of_name_at_depth(name, position, depth + 1)
                    }
                },
            ) {
                return Some(ty);
            }
        }

        let mut current = match expression.prefix() {
            Prefix::Name(name) => self
                .type_of_name_at_depth(&token_text(name), position, depth + 1)
                .or_else(|| {
                    (token_text(name) == "require"
                        && self.is_unshadowed_lua_root("require")
                        && matches!(expression.suffixes().next(), Some(Suffix::Call(_))))
                    .then_some(Type::Any)
                })?,
            Prefix::Expression(expression) => {
                self.type_of_expression_return_at_depth(expression, position, 0, depth + 1)?
            }
            _ => return None,
        };

        let mut prefix_suffixes = Vec::new();
        for suffix in expression.suffixes() {
            prefix_suffixes.push(suffix.clone());
            match suffix {
                Suffix::Index(Index::Dot { name, .. }) => {
                    current =
                        resolve_table_field_type(self.environment, &current, &token_text(name))?;
                }
                Suffix::Index(Index::Brackets { expression, .. }) => {
                    let key = self.index_key_type(expression, position, depth + 1)?;
                    current = resolve_index_type(self.environment, &current, &key)?;
                }
                Suffix::Call(_) => {
                    let call = FunctionCall::new(expression.prefix().clone())
                        .with_suffixes(prefix_suffixes.clone());
                    current = self
                        .return_types_of_call_at_depth(&call, position, depth + 1)
                        .into_iter()
                        .next()?;
                }
                _ => return None,
            }
        }

        Some(current)
    }

    fn index_key_type(
        &self,
        expression: &Expression,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        match expression {
            Expression::Number(_) => Some(Type::number()),
            Expression::String(value) => {
                Some(Type::string_literal(unquote_string(&value.to_string())))
            }
            _ => self.type_of_expression_return_at_depth(expression, position, 0, depth + 1),
        }
    }

    fn local_assignment_value(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<LocalAssignmentValue<'a>> {
        let has_classes = !self.parsed.class_declarations.is_empty();
        let parser_position = if has_classes {
            self.parsed
                .raw
                .parser_position_for_source(position)
                .or_else(|| {
                    self.parsed.raw.parser_position_for_source(SourcePosition {
                        line: position.line,
                        column: 1,
                    })
                })
                .unwrap_or(position)
        } else {
            position
        };
        let mut local = local_assignment_value_in_block(
            self.parsed.ast.nodes(),
            name,
            parser_position,
            self.parsed.raw.language == ParsedLanguage::Lua,
        )?;
        if has_classes {
            if let Some(origin) = self
                .parsed
                .raw
                .parser_position_origin(local.evaluation_position)
            {
                local.evaluation_position = origin.source_position;
            }
        }
        Some(local)
    }

    pub(crate) fn parameter_type_at_source_position(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<Type> {
        let parser_position = self
            .parsed
            .raw
            .parser_position_for_source(position)
            .or_else(|| {
                self.parsed.raw.parser_position_for_source(SourcePosition {
                    line: position.line,
                    column: 1,
                })
            })
            .unwrap_or(position);
        self.parameter_type_at_position(name, parser_position)
    }

    pub(crate) fn parameter_type_at_position(
        &self,
        name: &str,
        position: SourcePosition,
    ) -> Option<Type> {
        self.parsed
            .function_annotations
            .iter()
            .filter_map(|function| {
                let span = function.span?;

                contains_position(span, position).then_some(function)
            })
            .filter_map(|function| self.environment.annotation_parameter_type(function, name))
            .next_back()
            .or_else(|| self.contextual_call_parameter_type(name, position))
            .or_else(|| {
                let mut collector = FunctionBodyCollector::default();
                collector.visit_ast(&self.parsed.ast);
                let body = collector
                    .bodies
                    .iter()
                    .filter(|body| {
                        node_span(*body).is_some_and(|span| contains_position(span, position))
                    })
                    .min_by_key(|body| node_span(*body).map(span_size))?;
                let Type::Function(function) = function_type_from_body(body) else {
                    return None;
                };

                function.parameters.into_iter().find_map(|parameter| {
                    (parameter.name.as_deref() == Some(name)).then_some(parameter.ty)
                })
            })
    }

    fn contextual_call_parameter_type(&self, name: &str, position: SourcePosition) -> Option<Type> {
        let mut bodies = FunctionBodyCollector::default();
        bodies.visit_ast(&self.parsed.ast);
        let binding_body = bodies.bodies.iter().filter(|body| {
            node_span(*body).is_some_and(|span| contains_position(span, position))
                && body.parameters().iter().any(|parameter| matches!(parameter, ast::Parameter::Name(parameter) if token_text(parameter) == name))
        }).min_by_key(|body| node_span(*body).map(span_size)).and_then(node_span)?;
        let mut collector = FunctionCallCollector::default();
        collector.visit_ast(&self.parsed.ast);

        collector
            .calls
            .iter()
            .filter_map(|call| {
                let call_span = node_span(call)?;
                if !contains_position(call_span, position) {
                    return None;
                }
                let (argument_index, body, fields) = function_call_expression_arguments(call)
                    .enumerate()
                    .find_map(|(index, expression)| {
                        contextual_callback_path(expression, binding_body)
                            .map(|(body, fields)| (index, body, fields))
                    })?;
                if node_span(body) != Some(binding_body) {
                    return None;
                }
                let callback_parameter_index =
                    body.parameters()
                        .iter()
                        .enumerate()
                        .find_map(|(index, parameter)| match parameter {
                            ast::Parameter::Name(parameter) if token_text(parameter) == name => {
                                Some(index)
                            }
                            ast::Parameter::Name(_) | ast::Parameter::Ellipsis(_) => None,
                            _ => None,
                        })?;

                if let Some((receiver_parts, event_name)) = signal_handler_event(call) {
                    // Signal schemas must apply to this callback's parameter,
                    // not an identically named binding in a nested function.
                    signal::handler_parameter_context(self.parsed, name, position)?;
                    if let Some(receiver_type) =
                        self.type_of_field_chain(&receiver_parts, call_span.start)
                    {
                        if signal::type_is_signal_bus(self.environment, &receiver_type) {
                            if let Some(parameter) = signal::event_schema_for_receiver(
                                self.parsed,
                                self.environment,
                                &receiver_parts,
                                &event_name,
                                call_span.start,
                            )
                            .and_then(|schema| {
                                schema.payload.get(callback_parameter_index).cloned()
                            }) {
                                return Some((span_size(call_span), parameter.ty));
                            }
                        }
                    }
                }

                let function = self.typed_function_for_call(call, call_span.start)?;
                let argument_index = argument_index + usize::from(function_call_is_method(call));
                let mut expected = function.parameters.get(argument_index)?.ty.clone();
                for field in fields {
                    expected = resolve_table_field_type(self.environment, &expected, &field)?;
                }
                let callback = crate::types::contextual_function_type(resolve_aliases(
                    self.environment,
                    &expected,
                    0,
                ))?;
                let ty = callback
                    .parameters
                    .get(callback_parameter_index)
                    .map(|parameter| parameter.ty.clone())?;

                Some((span_size(call_span), ty))
            })
            .min_by_key(|(size, _)| *size)
            .map(|(_, ty)| ty)
            .or_else(|| self.contextual_local_parameter_type(name, binding_body))
    }

    fn contextual_local_parameter_type(
        &self,
        name: &str,
        binding_body: SourceSpan,
    ) -> Option<Type> {
        struct LocalCallbackContext<'a> {
            environment: &'a TypeEnvironment,
            name: &'a str,
            body: SourceSpan,
            ty: Option<Type>,
        }
        impl Visitor for LocalCallbackContext<'_> {
            fn visit_local_assignment(&mut self, local: &ast::LocalAssignment) {
                let expressions = local.expressions().iter().collect::<Vec<_>>();
                for (index, name) in local.names().iter().enumerate() {
                    let Some((Expression::Function(function), 0)) =
                        assignment_expression_for_local(&expressions, index)
                    else {
                        continue;
                    };
                    if node_span(function.body()) != Some(self.body) {
                        continue;
                    }
                    let Some(parameter_index) = function.body().parameters().iter().position(|parameter| {
                        matches!(parameter, ast::Parameter::Name(name) if token_text(name) == self.name)
                    }) else { continue; };
                    let Some(target) = self
                        .environment
                        .local_at_declaration(&token_text(name), node_start(name))
                    else {
                        continue;
                    };
                    let Some(callback) = crate::types::contextual_function_type(
                        self.environment.resolve_aliases(target),
                    ) else {
                        continue;
                    };
                    self.ty = callback
                        .parameters
                        .get(parameter_index)
                        .map(|parameter| parameter.ty.clone());
                }
            }
        }
        let mut context = LocalCallbackContext {
            environment: self.environment,
            name,
            body: binding_body,
            ty: None,
        };
        context.visit_ast(&self.parsed.ast);
        context.ty
    }

    fn loop_variable_type_at_position(
        &self,
        name: &str,
        position: SourcePosition,
        depth: usize,
    ) -> Option<Type> {
        // AST scopes use normalized parser coordinates, while semantic expression
        // queries below use source coordinates.
        let position = self
            .parsed
            .raw
            .parser_position_for_source(position)
            .or_else(|| {
                self.parsed.raw.parser_position_for_source(SourcePosition {
                    line: position.line,
                    column: 1,
                })
            })
            .unwrap_or(position);
        let mut candidates = Vec::new();

        self.collect_loop_variable_types_in_block(
            self.parsed.ast.nodes(),
            name,
            position,
            depth,
            &mut candidates,
        );

        candidates
            .into_iter()
            .max_by_key(|(span, _)| position_key(span.start))
            .map(|(_, ty)| ty)
    }

    fn collect_loop_variable_types_in_block(
        &self,
        block: &'a ast::Block,
        name: &str,
        position: SourcePosition,
        depth: usize,
        candidates: &mut Vec<(SourceSpan, Type)>,
    ) {
        for stmt in block.stmts() {
            let Some(stmt_span) = node_span(stmt) else {
                continue;
            };
            if !contains_position(stmt_span, position) {
                continue;
            }

            match stmt {
                ast::Stmt::GenericFor(for_stmt) => {
                    if for_stmt
                        .names()
                        .iter()
                        .any(|binding| token_text(binding) == name)
                    {
                        if let Some(block_span) = node_span(for_stmt.block()) {
                            let types = self.generic_for_variable_types(for_stmt, position, depth);
                            for (binding, ty) in for_stmt.names().iter().zip(types) {
                                if token_text(binding) == name {
                                    candidates.push((block_span, ty));
                                }
                            }
                        }
                    }
                    self.collect_loop_variable_types_in_block(
                        for_stmt.block(),
                        name,
                        position,
                        depth + 1,
                        candidates,
                    );
                }
                ast::Stmt::NumericFor(for_stmt) => {
                    if token_text(for_stmt.index_variable()) == name
                        && contains_position(stmt_span, position)
                    {
                        candidates.push((stmt_span, Type::number()));
                    }
                    self.collect_loop_variable_types_in_block(
                        for_stmt.block(),
                        name,
                        position,
                        depth + 1,
                        candidates,
                    );
                }
                ast::Stmt::Do(block) => self.collect_loop_variable_types_in_block(
                    block.block(),
                    name,
                    position,
                    depth + 1,
                    candidates,
                ),
                ast::Stmt::FunctionDeclaration(function) => self
                    .collect_loop_variable_types_in_block(
                        function.body().block(),
                        name,
                        position,
                        depth + 1,
                        candidates,
                    ),
                ast::Stmt::If(if_stmt) => {
                    self.collect_loop_variable_types_in_block(
                        if_stmt.block(),
                        name,
                        position,
                        depth + 1,
                        candidates,
                    );
                    if let Some(else_ifs) = if_stmt.else_if() {
                        for else_if in else_ifs {
                            self.collect_loop_variable_types_in_block(
                                else_if.block(),
                                name,
                                position,
                                depth + 1,
                                candidates,
                            );
                        }
                    }
                    if let Some(else_block) = if_stmt.else_block() {
                        self.collect_loop_variable_types_in_block(
                            else_block,
                            name,
                            position,
                            depth + 1,
                            candidates,
                        );
                    }
                }
                ast::Stmt::LocalFunction(function) => self.collect_loop_variable_types_in_block(
                    function.body().block(),
                    name,
                    position,
                    depth + 1,
                    candidates,
                ),
                ast::Stmt::Repeat(repeat) => self.collect_loop_variable_types_in_block(
                    repeat.block(),
                    name,
                    position,
                    depth + 1,
                    candidates,
                ),
                ast::Stmt::While(while_stmt) => self.collect_loop_variable_types_in_block(
                    while_stmt.block(),
                    name,
                    position,
                    depth + 1,
                    candidates,
                ),
                _ => {}
            }
        }
    }

    fn generic_for_variable_types(
        &self,
        for_stmt: &ast::GenericFor,
        position: SourcePosition,
        depth: usize,
    ) -> Vec<Type> {
        let Some(Expression::FunctionCall(function_call)) = for_stmt.expressions().iter().next()
        else {
            return vec![Type::Any; for_stmt.names().into_iter().count()];
        };
        let Some((iterator, value_expression)) = iterator_call(function_call) else {
            return vec![Type::Any; for_stmt.names().into_iter().count()];
        };
        let position = self
            .parsed
            .raw
            .parser_position_origin(position)
            .map(|origin| origin.source_position)
            .unwrap_or(position);
        let value_type = self
            .type_of_expression_return_at_depth(value_expression, position, 0, depth + 1)
            .unwrap_or(Type::Any);

        match iterator.as_str() {
            "ipairs" => iterator_metamethod_pair_types(self.environment, &value_type, "__ipairs")
                .map(|(key, value)| vec![key, value])
                .unwrap_or_else(|| {
                    vec![
                        Type::number(),
                        array_element_type(self.environment, &value_type).unwrap_or(Type::Any),
                    ]
                }),
            "pairs" => iterator_metamethod_pair_types(self.environment, &value_type, "__pairs")
                .or_else(|| pair_key_value_types(self.environment, &value_type))
                .map(|(key, value)| vec![key, value])
                .unwrap_or_else(|| vec![Type::Any, Type::Any]),
            _ => vec![Type::Any; for_stmt.names().into_iter().count()],
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct LocalAssignmentValue<'a> {
    span: SourceSpan,
    evaluation_position: SourcePosition,
    expression: Option<&'a Expression>,
    return_index: usize,
    /// The first name of `local first, ... = call()` when this value is a
    /// later one; checking `first` may narrow it.
    guard: Option<&'a full_moon::tokenizer::TokenReference>,
}

pub(crate) fn resolve_field_chain_type(
    environment: &TypeEnvironment,
    parts: &[String],
) -> Option<Type> {
    let (root, fields) = parts.split_first()?;
    let mut current = environment
        .local(root)
        .or_else(|| environment.busted_global(root))?
        .clone();

    for field in fields {
        current = resolve_table_field_type(environment, &current, field)?;
    }

    Some(current)
}

pub(crate) fn resolve_table_field_type(
    environment: &TypeEnvironment,
    ty: &Type,
    field: &str,
) -> Option<Type> {
    resolve_table_field_type_inner(environment, ty, field, 0)
}

fn resolve_table_field_type_inner(
    environment: &TypeEnvironment,
    ty: &Type,
    field: &str,
    depth: usize,
) -> Option<Type> {
    const MAX_GENERIC_ALIAS_MEMBER_DEPTH: usize = 64;
    if depth >= MAX_GENERIC_ALIAS_MEMBER_DEPTH {
        return None;
    }
    if let Some(view) = environment.generic_protocol_view(ty) {
        return resolve_table_field_type_inner(environment, view, field, depth + 1);
    }
    // A concrete table shape already exposes its declared fields. Preserve a
    // generic application at the selected edge instead of recursively
    // expanding every field in the table first. This keeps recursive generic
    // edges symbolic while leaving existing alias normalization in place for
    // other member types (including class `Self`).
    if let Type::Table(table) = ty {
        if let Some(field_type) = table
            .semantic_field(field)
            .map(|field| field.value_type())
            .filter(type_contains_generic_alias_application)
        {
            return Some(field_type);
        }
    }
    if let Some(body) = environment.generic_alias_body(ty) {
        return resolve_table_field_type_inner(environment, &body, field, depth + 1);
    }
    match resolve_aliases(environment, ty, 0) {
        Type::Readonly(inner) => {
            resolve_table_field_type_inner(environment, &inner, field, depth + 1)
                .map(Type::readonly)
        }
        Type::Table(table) => table.semantic_field(field).map(|field| field.value_type()),
        application @ Type::GenericAliasApplication { .. } => environment
            .generic_alias_body(&application)
            .and_then(|body| resolve_table_field_type_inner(environment, &body, field, depth + 1)),
        application @ Type::GenericClassApplication { .. } => {
            let Type::Table(members) = environment.generic_class_members(&application)? else {
                return None;
            };
            members
                .semantic_field(field)
                .map(|field| field.value_type())
        }
        Type::Dictionary { key, value } => key_accepts_index(&key, &Type::string_literal(field))
            .then(|| Type::union([*value, Type::nil()])),
        Type::Union(types) => resolve_union_operation(types, |ty| {
            if matches!(resolve_aliases(environment, ty, 0), Type::Any) {
                Some(Type::Any)
            } else {
                resolve_table_field_type_inner(environment, ty, field, depth + 1)
            }
        }),
        _ => None,
    }
}

fn type_contains_generic_alias_application(ty: &Type) -> bool {
    match ty {
        Type::Readonly(inner) => type_contains_generic_alias_application(inner),
        Type::GenericAliasApplication { .. } => true,
        Type::Array(item) => type_contains_generic_alias_application(item),
        Type::Dictionary { key, value } => {
            type_contains_generic_alias_application(key)
                || type_contains_generic_alias_application(value)
        }
        Type::Tuple(items) | Type::Union(items) => {
            items.iter().any(type_contains_generic_alias_application)
        }
        Type::Function(function) => {
            function
                .parameters
                .iter()
                .any(|parameter| type_contains_generic_alias_application(&parameter.ty))
                || function
                    .vararg_type
                    .as_deref()
                    .is_some_and(type_contains_generic_alias_application)
                || function
                    .return_types_or_any()
                    .iter()
                    .any(type_contains_generic_alias_application)
        }
        Type::Table(table) => table
            .semantic_fields()
            .into_iter()
            .any(|(_, field)| type_contains_generic_alias_application(&field.ty)),
        Type::Any
        | Type::Alias(_)
        | Type::GenericParameter { .. }
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::GenericClassApplication { .. } => false,
    }
}

pub(crate) fn resolve_index_type(
    environment: &TypeEnvironment,
    collection: &Type,
    key: &Type,
) -> Option<Type> {
    match resolve_aliases(environment, collection, 0) {
        Type::Readonly(inner) => resolve_index_type(environment, &inner, key).map(Type::readonly),
        Type::Array(item) => is_number_like(key).then_some(*item),
        Type::Tuple(items) => is_number_like(key).then(|| union_types(items)),
        Type::Dictionary {
            key: dict_key,
            value,
        } => key_accepts_index(&dict_key, key).then(|| Type::union([*value, Type::nil()])),
        Type::Table(table) => match key {
            Type::StringLiteral(value) => {
                table.semantic_field(value).map(|field| field.value_type())
            }
            Type::Primitive(PrimitiveType::String) => union_types_optional(
                table
                    .semantic_fields()
                    .into_values()
                    .map(|field| field.value_type()),
            ),
            _ => None,
        },
        Type::Union(types) => resolve_union_operation(types, |ty| {
            if matches!(resolve_aliases(environment, ty, 0), Type::Any) {
                Some(Type::Any)
            } else {
                resolve_index_type(environment, ty, key)
            }
        }),
        Type::Any
        | Type::Alias(_)
        | Type::Function(_)
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => None,
    }
}

/// Resolve an operation on a union only when every member supports it.
///
/// Silently dropping unsupported members makes expressions such as
/// `({ x: number } | nil).x` appear safe. Keeping this rule next to the shared
/// field and index resolvers ensures checker and editor queries agree.
fn resolve_union_operation(
    types: Vec<Type>,
    mut resolve: impl FnMut(&Type) -> Option<Type>,
) -> Option<Type> {
    let resolved = types.iter().map(&mut resolve).collect::<Option<Vec<_>>>()?;

    match resolved.len() {
        0 => None,
        1 => resolved.into_iter().next(),
        _ => Some(Type::union(resolved)),
    }
}

fn array_element_type(environment: &TypeEnvironment, ty: &Type) -> Option<Type> {
    match resolve_aliases(environment, ty, 0) {
        Type::Readonly(inner) => array_element_type(environment, &inner).map(Type::readonly),
        Type::Array(item) => Some(*item),
        Type::Tuple(items) => Some(union_types(items)),
        Type::Union(types) => union_types_optional(
            types
                .iter()
                .filter_map(|ty| array_element_type(environment, ty)),
        ),
        Type::Any
        | Type::Alias(_)
        | Type::Dictionary { .. }
        | Type::Function(_)
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::Table(_)
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => None,
    }
}

fn pair_key_value_types(environment: &TypeEnvironment, ty: &Type) -> Option<(Type, Type)> {
    match resolve_aliases(environment, ty, 0) {
        Type::Readonly(inner) => pair_key_value_types(environment, &inner)
            .map(|(key, value)| (Type::readonly(key), Type::readonly(value))),
        Type::Array(item) => Some((Type::number(), *item)),
        Type::Tuple(items) => Some((Type::number(), union_types(items))),
        Type::Dictionary { key, value } => Some((*key, *value)),
        Type::Table(table) => {
            let fields = table.semantic_fields();
            let keys = fields
                .keys()
                .cloned()
                .map(Type::string_literal)
                .collect::<Vec<_>>();
            let values = fields
                .into_values()
                .map(|field| field.ty)
                .collect::<Vec<_>>();

            Some((union_types(keys), union_types(values)))
        }
        Type::Union(types) => {
            let pairs = types
                .iter()
                .filter_map(|ty| pair_key_value_types(environment, ty))
                .collect::<Vec<_>>();
            let keys = pairs.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>();
            let values = pairs
                .into_iter()
                .map(|(_, value)| value)
                .collect::<Vec<_>>();

            Some((union_types(keys), union_types(values)))
        }
        Type::Any
        | Type::Alias(_)
        | Type::Function(_)
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => None,
    }
}

fn iterator_metamethod_pair_types(
    environment: &TypeEnvironment,
    ty: &Type,
    name: &str,
) -> Option<(Type, Type)> {
    match resolve_aliases(environment, ty, 0) {
        Type::Readonly(inner) => iterator_metamethod_pair_types(environment, &inner, name)
            .map(|(key, value)| (Type::readonly(key), Type::readonly(value))),
        Type::Table(table) => table
            .metatable_facts()
            .and_then(|facts| facts.metamethod(name))
            .and_then(pair_types_from_iterator_function),
        Type::Union(types) => {
            let pairs = types
                .iter()
                .filter_map(|ty| iterator_metamethod_pair_types(environment, ty, name))
                .collect::<Vec<_>>();
            let keys = pairs.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>();
            let values = pairs
                .into_iter()
                .map(|(_, value)| value)
                .collect::<Vec<_>>();

            (!keys.is_empty()).then(|| (union_types(keys), union_types(values)))
        }
        Type::Any
        | Type::Alias(_)
        | Type::Array(_)
        | Type::Dictionary { .. }
        | Type::Function(_)
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::Tuple(_)
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => None,
    }
}

fn pair_types_from_iterator_function(function: &FunctionType) -> Option<(Type, Type)> {
    let returns = function.return_types_or_any();

    match returns {
        [Type::Tuple(items)] if items.len() >= 2 => {
            Some((items.first()?.clone(), items.get(1)?.clone()))
        }
        [key, value, ..] => Some((key.clone(), value.clone())),
        _ => None,
    }
}

fn table_or_array_type(fields: Vec<(String, TableField)>, array_items: Vec<Type>) -> Type {
    let table = (!fields.is_empty()).then(|| Type::table(fields));
    let array = (!array_items.is_empty())
        .then(|| Type::array(union_types(crate::types::merge_record_rows(array_items))));

    match (table, array) {
        (Some(table), Some(array)) => Type::union([table, array]),
        (Some(table), None) => table,
        (None, Some(array)) => array,
        (None, None) => Type::empty_table(),
    }
}

fn union_types(types: Vec<Type>) -> Type {
    let unique = deduplicate_inferred_types(types);

    match unique.len() {
        0 => Type::Any,
        1 => unique.into_iter().next().unwrap_or(Type::Any),
        _ => Type::union(unique),
    }
}

fn union_types_optional(types: impl IntoIterator<Item = Type>) -> Option<Type> {
    let types = types.into_iter().collect::<Vec<_>>();

    (!types.is_empty()).then(|| union_types(types))
}

fn is_number_like(ty: &Type) -> bool {
    matches!(ty, Type::Primitive(PrimitiveType::Number))
}

fn key_accepts_index(expected: &Type, actual: &Type) -> bool {
    match (expected, actual) {
        (Type::Any, _) | (_, Type::Any) => true,
        (Type::Primitive(PrimitiveType::String), Type::Primitive(PrimitiveType::String))
        | (Type::Primitive(PrimitiveType::String), Type::StringLiteral(_))
        | (Type::Primitive(PrimitiveType::Number), Type::Primitive(PrimitiveType::Number)) => true,
        (Type::StringLiteral(expected), Type::StringLiteral(actual)) => expected == actual,
        (Type::Union(types), actual) => types.iter().any(|ty| key_accepts_index(ty, actual)),
        (expected, Type::Union(types)) => types.iter().any(|ty| key_accepts_index(expected, ty)),
        _ => false,
    }
}

pub(crate) fn resolve_aliases(environment: &TypeEnvironment, ty: &Type, depth: usize) -> Type {
    let _ = depth;
    environment.resolve_aliases(ty)
}

fn module_exports_table_type(exports: ModuleExports) -> Type {
    exports.value_type
}

fn local_assignment_value_in_block<'a>(
    block: &'a ast::Block,
    name: &str,
    position: SourcePosition,
    include_reassignments: bool,
) -> Option<LocalAssignmentValue<'a>> {
    let mut candidates = Vec::new();

    collect_local_assignment_values(
        block,
        name,
        position,
        include_reassignments,
        false,
        &mut candidates,
    );

    candidates
        .into_iter()
        .max_by_key(|candidate| position_key(candidate.span.start))
}

/// Where every value in an assignment is evaluated: just before the whole
/// statement, so all right-hand expressions see the bindings from before any
/// target is assigned, as in Lua.
fn value_position(statement: SourcePosition) -> SourcePosition {
    SourcePosition {
        line: statement.line,
        column: statement.column.saturating_sub(1),
    }
}

fn collect_local_assignment_values<'a>(
    block: &'a ast::Block,
    name: &str,
    position: SourcePosition,
    include_reassignments: bool,
    nested: bool,
    candidates: &mut Vec<LocalAssignmentValue<'a>>,
) {
    if nested && node_span(block).is_some_and(|span| !contains_position(span, position)) {
        return;
    }

    for stmt in block.stmts() {
        if !starts_before_or_at(node_start(stmt), position) {
            continue;
        }

        let evaluation_position = value_position(node_start(stmt));
        match stmt {
            ast::Stmt::FunctionCall(call) => {
                for expression in function_call_expression_arguments(call) {
                    if let Expression::Function(function) = expression {
                        collect_local_assignment_values(
                            function.body().block(),
                            name,
                            position,
                            include_reassignments,
                            true,
                            candidates,
                        );
                    }
                }
            }
            ast::Stmt::Assignment(assignment) if include_reassignments => {
                let expressions = assignment.expressions().iter().collect::<Vec<_>>();

                for (index, variable) in assignment.variables().iter().enumerate() {
                    let Some(span) = node_span(variable) else {
                        continue;
                    };

                    if directly_assigned_name(variable).as_deref() != Some(name)
                        || !starts_before_or_at(span.start, position)
                    {
                        continue;
                    }

                    let (expression, return_index) =
                        assignment_expression_for_local(&expressions, index)
                            .map(|(expression, return_index)| (Some(expression), return_index))
                            .unwrap_or((None, 0));

                    candidates.push(LocalAssignmentValue {
                        span,
                        evaluation_position,
                        expression,
                        return_index,
                        guard: None,
                    });
                }
            }
            ast::Stmt::LocalAssignment(local) => {
                let expressions = local.expressions().iter().collect::<Vec<_>>();

                for (index, local_name) in local.names().iter().enumerate() {
                    let Some(span) = node_span(local_name) else {
                        continue;
                    };

                    if token_text(local_name) != name || !starts_before_or_at(span.start, position)
                    {
                        continue;
                    }

                    let (expression, return_index) =
                        assignment_expression_for_local(&expressions, index)
                            .map(|(expression, return_index)| (Some(expression), return_index))
                            .unwrap_or((None, 0));

                    let guard = (index > 0 && expressions.len() == 1)
                        .then(|| local.names().iter().next())
                        .flatten();
                    candidates.push(LocalAssignmentValue {
                        span,
                        evaluation_position,
                        expression,
                        return_index,
                        guard,
                    });
                }
            }
            ast::Stmt::Do(block) => {
                collect_local_assignment_values(
                    block.block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );
            }
            ast::Stmt::FunctionDeclaration(function) => {
                collect_local_assignment_values(
                    function.body().block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );
            }
            ast::Stmt::GenericFor(for_stmt) => {
                collect_local_assignment_values(
                    for_stmt.block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );
            }
            ast::Stmt::If(if_stmt) => {
                collect_local_assignment_values(
                    if_stmt.block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );

                if let Some(else_ifs) = if_stmt.else_if() {
                    for else_if in else_ifs {
                        collect_local_assignment_values(
                            else_if.block(),
                            name,
                            position,
                            include_reassignments,
                            true,
                            candidates,
                        );
                    }
                }

                if let Some(else_block) = if_stmt.else_block() {
                    collect_local_assignment_values(
                        else_block,
                        name,
                        position,
                        include_reassignments,
                        true,
                        candidates,
                    );
                }
            }
            ast::Stmt::LocalFunction(function) => {
                collect_local_assignment_values(
                    function.body().block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );
            }
            ast::Stmt::NumericFor(for_stmt) => {
                collect_local_assignment_values(
                    for_stmt.block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );
            }
            ast::Stmt::Repeat(repeat) => {
                collect_local_assignment_values(
                    repeat.block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );
            }
            ast::Stmt::While(while_stmt) => {
                collect_local_assignment_values(
                    while_stmt.block(),
                    name,
                    position,
                    include_reassignments,
                    true,
                    candidates,
                );
            }
            _ => {}
        }
    }
}

fn index_type_from_expression(expression: &Expression) -> Option<Type> {
    let fields = index_fields_from_expression(expression);

    (!fields.is_empty()).then(|| Type::table(fields))
}

fn function_call_expression_arguments(call: &FunctionCall) -> impl Iterator<Item = &Expression> {
    call.suffixes()
        .find_map(
            |suffix| match (suffix, crate::ast_utils::anonymous_suffix_arguments(suffix)) {
                (_, Some(FunctionArgs::Parentheses { arguments, .. })) => {
                    Some(arguments.iter().collect::<Vec<_>>())
                }
                (Suffix::Call(Call::MethodCall(method)), _) => match method.args() {
                    FunctionArgs::Parentheses { arguments, .. } => {
                        Some(arguments.iter().collect::<Vec<_>>())
                    }
                    FunctionArgs::String(_) | FunctionArgs::TableConstructor(_) => Some(Vec::new()),
                    _ => Some(Vec::new()),
                },
                (_, _) => None,
            },
        )
        .unwrap_or_default()
        .into_iter()
}

fn function_call_is_method(call: &FunctionCall) -> bool {
    call.suffixes()
        .any(|suffix| matches!(suffix, Suffix::Call(Call::MethodCall(_))))
}

fn index_fields_from_expression(expression: &Expression) -> Vec<(String, TableField)> {
    let Expression::Function(function) = expression else {
        return Vec::new();
    };

    index_fields_from_block(function.body().block())
}

fn index_fields_from_block(block: &ast::Block) -> Vec<(String, TableField)> {
    let mut fields = Vec::new();

    for stmt in block.stmts() {
        if let ast::Stmt::If(if_stmt) = stmt {
            fields.extend(index_fields_from_if(if_stmt));
        }
    }

    fields
}

fn index_fields_from_if(if_stmt: &ast::If) -> Vec<(String, TableField)> {
    let Some(key) = string_key_comparison(if_stmt.condition()) else {
        return Vec::new();
    };
    let Some(LastStmt::Return(return_stmt)) = if_stmt.block().last_stmt() else {
        return Vec::new();
    };
    let Some(expression) = return_stmt.returns().iter().next() else {
        return Vec::new();
    };
    let ty = match expression {
        Expression::Number(_) => Type::number(),
        Expression::String(value) => Type::string_literal(unquote_string(&value.to_string())),
        Expression::Symbol(symbol) => infer_symbol_type(&token_text(symbol)).unwrap_or(Type::Any),
        Expression::TableConstructor(table) => {
            Type::table(table.fields().iter().filter_map(|field| {
                let Field::NameKey { key, .. } = field else {
                    return None;
                };

                Some((token_text(key), TableField::required(Type::Any)))
            }))
        }
        _ => Type::Any,
    };

    vec![(key, TableField::required(ty))]
}

fn string_key_comparison(expression: &Expression) -> Option<String> {
    let Expression::BinaryOperator { lhs, binop, rhs } = expression else {
        return None;
    };

    if !matches!(binop, ast::BinOp::TwoEqual(_)) {
        return None;
    }

    string_literal_expression(rhs).or_else(|| string_literal_expression(lhs))
}

fn string_literal_expression(expression: &Expression) -> Option<String> {
    match expression {
        Expression::String(value) => Some(unquote_string(&value.to_string())),
        _ => None,
    }
}

fn expression_is_number(expression: &Expression) -> bool {
    matches!(expression, Expression::Number(_))
}

fn iterator_call(function_call: &FunctionCall) -> Option<(String, &Expression)> {
    let Prefix::Name(name) = function_call.prefix() else {
        return None;
    };
    let Some(Suffix::Call(Call::AnonymousCall(boxed_arguments))) = function_call.suffixes().next()
    else {
        return None;
    };
    let FunctionArgs::Parentheses { arguments, .. } = boxed_arguments.as_ref() else {
        return None;
    };

    Some((token_text(name), arguments.iter().next()?))
}

fn unquote_string(value: &str) -> String {
    value
        .trim()
        .strip_prefix(['"', '\''])
        .and_then(|value| value.strip_suffix(['"', '\'']))
        .unwrap_or_else(|| value.trim())
        .to_owned()
}

fn contains_position(span: SourceSpan, position: SourcePosition) -> bool {
    let start = position_key(span.start);
    let end = position_key(span.end);
    let position = position_key(position);

    start <= position && position < end
}

fn expression_is_name(expression: &Expression, expected: &str) -> bool {
    matches!(expression, Expression::Var(Var::Name(name)) if token_text(name) == expected)
}

fn expression_name(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Var(Var::Name(name)) => Some(token_text(name)),
        _ => None,
    }
}

fn setmetatable_prototype_from_expression(expression: &Expression) -> Option<String> {
    let Expression::FunctionCall(function_call) = expression else {
        return None;
    };
    let (_, meta) = setmetatable_arguments(function_call)?;

    expression_name(meta)
}

fn function_declaration_table_field(
    function: &ast::FunctionDeclaration,
) -> Option<(String, String, bool)> {
    let name = function.name().to_string();
    let colon = name.rfind(':');
    let dot = name.rfind('.');
    let separator = match (colon, dot) {
        (Some(colon), Some(dot)) => Some((colon.max(dot), colon > dot)),
        (Some(colon), None) => Some((colon, true)),
        (None, Some(dot)) => Some((dot, false)),
        (None, None) => None,
    }?;
    let owner = name[..separator.0].trim();
    let field = name[separator.0 + 1..].trim();

    (!owner.is_empty() && !field.is_empty())
        .then(|| (owner.to_owned(), field.to_owned(), separator.1))
}

fn setmetatable_arguments(function_call: &FunctionCall) -> Option<(&Expression, &Expression)> {
    let Prefix::Name(name) = function_call.prefix() else {
        return None;
    };

    if token_text(name) != "setmetatable" {
        return None;
    }

    let Some(Suffix::Call(Call::AnonymousCall(boxed_arguments))) = function_call.suffixes().next()
    else {
        return None;
    };
    let FunctionArgs::Parentheses { arguments, .. } = boxed_arguments.as_ref() else {
        return None;
    };

    Some((arguments.iter().next()?, arguments.iter().nth(1)?))
}

fn first_parenthesized_call_argument(function_call: &FunctionCall) -> Option<&Expression> {
    let Some(Suffix::Call(Call::AnonymousCall(boxed_arguments))) = function_call.suffixes().next()
    else {
        return None;
    };
    let FunctionArgs::Parentheses { arguments, .. } = boxed_arguments.as_ref() else {
        return None;
    };

    arguments.iter().next()
}

fn rawget_collection_argument(function_call: &FunctionCall) -> Option<&Expression> {
    let Suffix::Call(Call::AnonymousCall(boxed_arguments)) = function_call.suffixes().next()?
    else {
        return None;
    };
    let FunctionArgs::Parentheses { arguments, .. } = boxed_arguments.as_ref() else {
        return None;
    };
    let mut arguments = arguments.iter();
    let collection = arguments.next()?;
    arguments.next()?;

    Some(collection)
}

fn function_type_from_body(body: &ast::FunctionBody) -> Type {
    crate::types::function_type_from_body(body)
}

fn function_type_from_body_with_receiver(body: &ast::FunctionBody, include_receiver: bool) -> Type {
    let Type::Function(mut function) = function_type_from_body(body) else {
        return Type::Any;
    };

    if include_receiver {
        function
            .parameters
            .insert(0, crate::types::FunctionParameter::anonymous(Type::Any));
    }

    Type::Function(function)
}

fn function_body_returns_setmetatable_self(body: &ast::FunctionBody) -> bool {
    let Some(LastStmt::Return(return_stmt)) = body.block().last_stmt() else {
        return false;
    };
    let Some(Expression::FunctionCall(function_call)) = return_stmt.returns().iter().next() else {
        return false;
    };
    let Some((_, meta)) = setmetatable_arguments(function_call) else {
        return false;
    };

    expression_is_name(meta, "self")
}

fn lua_type_field_item(environment: &TypeEnvironment, ty: &Type, field: &str) -> Option<LuaItem> {
    if object_pool::pool_item_type(environment, ty).is_some() {
        return lua::type_field_items(object_pool::TYPE_NAME, field)
            .into_iter()
            .find(|item| item.label == field);
    }

    if state_machine::type_is_state_machine(environment, ty) {
        if let Some(item) = lua::type_field_items(state_machine::TYPE_NAME, field)
            .into_iter()
            .find(|item| item.label == field)
        {
            return Some(item);
        }
    }

    if store::store_state_type(environment, ty).is_some() {
        if let Some(item) = lua::type_field_items(store::TYPE_NAME, field)
            .into_iter()
            .find(|item| item.label == field)
        {
            return Some(item);
        }
    }

    if input::type_is_input(environment, ty) {
        if let Some(item) = lua::type_field_items(input::TYPE_NAME, field)
            .into_iter()
            .find(|item| item.label == field)
        {
            return Some(item);
        }
    }

    if let Type::Alias(name) = ty {
        if let Some(item) = lua::type_field_items(name, field)
            .into_iter()
            .find(|item| item.label == field)
        {
            return Some(item);
        }
    }

    match resolve_aliases(environment, ty, 0) {
        Type::Readonly(inner) => lua_type_field_item(environment, &inner, field),
        Type::Alias(name) => lua::type_field_items(&name, field)
            .into_iter()
            .find(|item| item.label == field),
        Type::Union(types) => types
            .iter()
            .find_map(|ty| lua_type_field_item(environment, ty, field)),
        Type::Any
        | Type::Function(_)
        | Type::Primitive(_)
        | Type::Table(_)
        | Type::StringLiteral(_)
        | Type::Array(_)
        | Type::Tuple(_)
        | Type::Dictionary { .. }
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => None,
    }
}

fn signal_typed_method_for_receiver(
    environment: &TypeEnvironment,
    receiver_type: &Type,
    method: &str,
) -> Option<TypedFunction> {
    if signal::type_is_signal_bus(environment, receiver_type) {
        signal::typed_method(method)
    } else {
        None
    }
}

fn signal_handler_event(call: &FunctionCall) -> Option<(Vec<String>, String)> {
    let parts = field_chain_before_first_call(call)?;
    let method = parts.last()?;

    if !matches!(method.as_str(), "on" | "once" | "register") {
        return None;
    }

    Some((
        parts[..parts.len().checked_sub(1)?].to_vec(),
        signal::event_name_for_call(call)?,
    ))
}

fn typed_function_from_asset_loader(kind: AssetLoaderKind) -> TypedFunction {
    let return_type = kind.return_type();
    let parameter_types = kind.parameter_types();
    let parameter_names = kind.parameter_names();

    TypedFunction {
        generic_parameters: Vec::new(),
        name: Some(kind.name().to_owned()),
        parameters: parameter_types
            .into_iter()
            .enumerate()
            .map(|(index, ty)| TypedParameter {
                name: parameter_names.get(index).copied().unwrap_or("").to_owned(),
                ty,
                documentation: None,
            })
            .collect(),
        parameter_count: kind.required_argument_count(),
        required_parameter_count: kind.required_argument_count(),
        has_varargs: false,
        vararg_type: None,
        return_type: Some(return_type.clone()),
        guarded_return_types: None,
        return_types: vec![return_type],
        documentation: Some(kind.documentation().to_owned()),
        overloads: Vec::new(),
    }
}

fn typed_function_from_vector_constructor() -> TypedFunction {
    let return_type = Type::alias(vector::TYPE_NAME);

    TypedFunction {
        generic_parameters: Vec::new(),
        name: Some(vector::CONSTRUCTOR_NAME.to_owned()),
        parameters: vec![
            TypedParameter {
                name: "x".to_owned(),
                ty: Type::number(),
                documentation: None,
            },
            TypedParameter {
                name: "y".to_owned(),
                ty: Type::number(),
                documentation: None,
            },
        ],
        parameter_count: 2,
        required_parameter_count: 2,
        has_varargs: false,
        vararg_type: None,
        return_type: Some(return_type.clone()),
        guarded_return_types: None,
        return_types: vec![return_type],
        documentation: Some(vector::documentation().to_owned()),
        overloads: Vec::new(),
    }
}

pub(crate) fn typed_function_from_function_type(
    name: Option<String>,
    function: FunctionType,
) -> TypedFunction {
    let return_types = function.return_types_or_any().to_vec();
    let generic_parameters = function.generic_parameters.clone();
    let parameter_count = function.parameters.len();
    let overloads = function
        .overloads
        .into_iter()
        .map(|overload| {
            let typed = typed_function_from_function_type(None, overload);
            crate::types::TypedFunctionOverload {
                parameters: typed.parameters,
                has_varargs: typed.has_varargs,
                vararg_type: typed.vararg_type,
                return_types: typed.return_types,
                documentation: typed.documentation,
            }
        })
        .collect();
    TypedFunction {
        generic_parameters,
        name,
        parameters: function
            .parameters
            .into_iter()
            .map(|parameter| TypedParameter {
                name: parameter.name.unwrap_or_default(),
                ty: parameter.ty,
                documentation: parameter.documentation,
            })
            .collect(),
        parameter_count,
        required_parameter_count: function.required_parameter_count,
        has_varargs: function.vararg_type.is_some(),
        vararg_type: function.vararg_type.map(|ty| *ty),
        return_type: return_types.first().cloned(),
        guarded_return_types: function.guarded_return_types,
        return_types,
        documentation: None,
        overloads,
    }
}

fn contextual_callback_path(
    expression: &Expression,
    body_span: SourceSpan,
) -> Option<(&ast::FunctionBody, Vec<String>)> {
    match expression {
        Expression::Function(function) if node_span(function.body()) == Some(body_span) => {
            Some((function.body(), Vec::new()))
        }
        Expression::TableConstructor(table) => table.fields().iter().find_map(|field| {
            let Field::NameKey { key, value, .. } = field else {
                return None;
            };
            let (body, mut fields) = contextual_callback_path(value, body_span)?;
            fields.insert(0, token_text(key));
            Some((body, fields))
        }),
        _ => None,
    }
}

fn typed_function_from_module_export(
    name: Option<String>,
    export: ModuleExportField,
) -> Option<TypedFunction> {
    let Type::Function(function) = export.ty else {
        return None;
    };
    let mut function = typed_function_from_function_type(name, function);
    for (index, parameter) in function.parameters.iter_mut().enumerate() {
        if parameter.name.is_empty() {
            parameter.name = export
                .parameter_names
                .get(index)
                .cloned()
                .unwrap_or_default();
        }
        parameter.documentation = export.parameter_documentation.get(index).cloned().flatten();
    }
    function.documentation = export.documentation;
    Some(function)
}

pub(crate) fn typed_function_from_lua_item(item: LuaItem) -> Option<TypedFunction> {
    let parameters = parameters_from_function_detail(item.detail)?;
    let mut return_types = return_types_from_function_detail(item.detail);

    if return_types.is_empty() {
        return_types.push(Type::Any);
    }

    Some(TypedFunction {
        generic_parameters: Vec::new(),
        name: Some(item.label.to_owned()),
        parameters,
        parameter_count: 0,
        required_parameter_count: 0,
        has_varargs: false,
        vararg_type: None,
        return_type: return_types.first().cloned(),
        guarded_return_types: None,
        return_types,
        documentation: Some(item.documentation.to_owned()),
        overloads: Vec::new(),
    })
}

fn parameters_from_function_detail(detail: &str) -> Option<Vec<TypedParameter>> {
    let start = detail.find('(')? + 1;
    let end = detail[start..].find(')')? + start;
    let parameters = detail[start..end].trim();

    if parameters.is_empty() {
        return Some(Vec::new());
    }

    Some(
        parameters
            .split(',')
            .map(str::trim)
            .filter(|parameter| !parameter.is_empty())
            .map(|parameter| {
                let (name, ty) = parameter
                    .split_once(':')
                    .map(|(name, ty)| (name.trim().trim_end_matches('?'), ty.trim()))
                    .unwrap_or(("", parameter));

                TypedParameter {
                    name: name.to_owned(),
                    ty: type_from_label(ty),
                    documentation: None,
                }
            })
            .collect(),
    )
}

fn return_types_from_function_detail(detail: &str) -> Vec<Type> {
    let Some(start) = detail.rfind("): ").map(|index| index + "): ".len()) else {
        return Vec::new();
    };

    detail[start..]
        .split(',')
        .map(str::trim)
        .filter(|ty| !ty.is_empty())
        .map(type_from_label)
        .collect()
}

fn type_from_label(label: &str) -> Type {
    let label = label.trim();

    if label.contains('|') {
        let members = label.split('|').map(type_from_label).collect::<Vec<_>>();

        return match members.len() {
            0 => Type::Any,
            1 => members.into_iter().next().unwrap_or(Type::Any),
            _ => Type::union(members),
        };
    }

    match label {
        "any" => Type::Any,
        "boolean" => Type::boolean(),
        "nil" => Type::nil(),
        "number" => Type::number(),
        "string" => Type::string(),
        "table" => Type::empty_table(),
        other => Type::alias(other),
    }
}

fn infer_symbol_type(symbol: &str) -> Option<Type> {
    match symbol {
        "true" | "false" => Some(Type::boolean()),
        "nil" => Some(Type::nil()),
        _ => None,
    }
}

fn infer_binary_operator_type(
    environment: &TypeEnvironment,
    binop: &ast::BinOp,
    left: &Type,
    right: &Type,
) -> Option<Type> {
    if matches!(binop, ast::BinOp::Or(_)) {
        return Some(crate::types::infer_or_type(left, right));
    }
    if is_numeric_operator(binop)
        && is_number_type(environment, left)
        && is_number_type(environment, right)
    {
        return Some(Type::number());
    }

    if is_ordering_operator(binop)
        && ((is_number_type(environment, left) && is_number_type(environment, right))
            || (is_string_type(environment, left) && is_string_type(environment, right)))
    {
        return Some(Type::boolean());
    }

    if matches!(binop, ast::BinOp::TwoDots(_))
        && is_concat_operand_type(environment, left)
        && is_concat_operand_type(environment, right)
    {
        return Some(Type::string());
    }

    if let Some(name) = arithmetic_metamethod_name(binop) {
        if let Some(function) = binary_metamethod(environment, left, right, name) {
            return Some(metamethod_return_or(&function, left.clone()));
        }
    }

    if let Some(name) = comparison_metamethod_name(binop) {
        if let Some(function) = binary_metamethod(environment, left, right, name) {
            return Some(metamethod_return_or(&function, Type::boolean()));
        }
    }

    if matches!(left, Type::Any) || matches!(right, Type::Any) {
        return Some(Type::Any);
    }

    None
}

fn infer_unary_operator_type(
    environment: &TypeEnvironment,
    unop: &ast::UnOp,
    operand: &Type,
) -> Option<Type> {
    match unop {
        ast::UnOp::Hash(_) => {
            if let Some(function) =
                resolve_metatable_facts(environment, operand).and_then(|facts| facts.len)
            {
                return Some(metamethod_return_or(&function, Type::number()));
            }

            if matches!(operand, Type::Any) {
                Some(Type::Any)
            } else {
                Some(Type::number())
            }
        }
        ast::UnOp::Minus(_) => {
            if is_number_type(environment, operand) {
                Some(Type::number())
            } else if let Some(function) =
                resolve_metatable_facts(environment, operand).and_then(|facts| facts.unm)
            {
                Some(metamethod_return_or(&function, operand.clone()))
            } else if matches!(operand, Type::Any) {
                Some(Type::Any)
            } else {
                None
            }
        }
        ast::UnOp::Not(_) => Some(Type::boolean()),
        _ => {
            if matches!(operand, Type::Any) {
                Some(Type::Any)
            } else {
                Some(Type::number())
            }
        }
    }
}

fn binary_metamethod(
    environment: &TypeEnvironment,
    left: &Type,
    right: &Type,
    name: &str,
) -> Option<FunctionType> {
    resolve_metatable_facts(environment, left)
        .and_then(|facts| facts.metamethod(name).cloned())
        .or_else(|| {
            resolve_metatable_facts(environment, right)
                .and_then(|facts| facts.metamethod(name).cloned())
        })
}

fn resolve_metatable_facts(environment: &TypeEnvironment, ty: &Type) -> Option<MetatableFacts> {
    match resolve_aliases(environment, ty, 0) {
        Type::Table(table) => table.metatable_facts().cloned(),
        Type::Union(types) => {
            for ty in types {
                if let Some(facts) = resolve_metatable_facts(environment, &ty) {
                    return Some(facts);
                }
            }

            None
        }
        _ => None,
    }
}

fn call_metamethod_return_types(environment: &TypeEnvironment, ty: &Type) -> Option<Vec<Type>> {
    Some(
        call_metamethod_function(environment, ty)?
            .return_types_or_any()
            .to_vec(),
    )
}

fn call_metamethod_function(environment: &TypeEnvironment, ty: &Type) -> Option<FunctionType> {
    match resolve_aliases(environment, ty, 0) {
        Type::Readonly(inner) => call_metamethod_function(environment, &inner),
        Type::Function(function) => Some(function),
        Type::Table(table) => table.metatable_facts().and_then(|facts| {
            let mut function = facts.call.clone()?;

            if !function.parameters.is_empty() {
                function.parameters.remove(0);
            }

            Some(function)
        }),
        Type::Union(types) => {
            let mut functions = types
                .iter()
                .map(|ty| call_metamethod_function(environment, ty));
            let first = functions.next()??;

            functions
                .all(|function| function.as_ref() == Some(&first))
                .then_some(first)
        }
        Type::Any
        | Type::Alias(_)
        | Type::Primitive(_)
        | Type::StringLiteral(_)
        | Type::Array(_)
        | Type::Tuple(_)
        | Type::Dictionary { .. }
        | Type::GenericParameter { .. }
        | Type::GenericAliasApplication { .. }
        | Type::GenericClassApplication { .. } => None,
    }
}

fn metamethod_return_or(function: &FunctionType, fallback: Type) -> Type {
    let ty = function
        .return_types_or_any()
        .first()
        .cloned()
        .unwrap_or(Type::Any);

    if matches!(ty, Type::Any) {
        fallback
    } else {
        ty
    }
}

fn arithmetic_metamethod_name(binop: &ast::BinOp) -> Option<&'static str> {
    match binop {
        ast::BinOp::Plus(_) => Some("__add"),
        ast::BinOp::Minus(_) => Some("__sub"),
        ast::BinOp::Star(_) => Some("__mul"),
        ast::BinOp::Slash(_) => Some("__div"),
        _ => None,
    }
}

fn comparison_metamethod_name(binop: &ast::BinOp) -> Option<&'static str> {
    match binop {
        ast::BinOp::TwoEqual(_) | ast::BinOp::TildeEqual(_) => Some("__eq"),
        ast::BinOp::LessThan(_) | ast::BinOp::GreaterThan(_) => Some("__lt"),
        ast::BinOp::LessThanEqual(_) | ast::BinOp::GreaterThanEqual(_) => Some("__le"),
        _ => None,
    }
}

fn is_numeric_operator(binop: &ast::BinOp) -> bool {
    matches!(
        binop,
        ast::BinOp::Caret(_)
            | ast::BinOp::Minus(_)
            | ast::BinOp::Percent(_)
            | ast::BinOp::Plus(_)
            | ast::BinOp::Slash(_)
            | ast::BinOp::Star(_)
    )
}

fn is_ordering_operator(binop: &ast::BinOp) -> bool {
    matches!(
        binop,
        ast::BinOp::GreaterThan(_)
            | ast::BinOp::GreaterThanEqual(_)
            | ast::BinOp::LessThan(_)
            | ast::BinOp::LessThanEqual(_)
    )
}

fn is_number_type(environment: &TypeEnvironment, ty: &Type) -> bool {
    match resolve_aliases(environment, ty, 0) {
        Type::Primitive(PrimitiveType::Number) => true,
        Type::Union(types) => types.iter().all(|ty| is_number_type(environment, ty)),
        _ => false,
    }
}

fn is_string_type(environment: &TypeEnvironment, ty: &Type) -> bool {
    match resolve_aliases(environment, ty, 0) {
        Type::Primitive(PrimitiveType::String) | Type::StringLiteral(_) => true,
        Type::Union(types) => types.iter().all(|ty| is_string_type(environment, ty)),
        _ => false,
    }
}

fn is_concat_operand_type(environment: &TypeEnvironment, ty: &Type) -> bool {
    match resolve_aliases(environment, ty, 0) {
        Type::Primitive(PrimitiveType::Number | PrimitiveType::String) | Type::StringLiteral(_) => {
            true
        }
        Type::Union(types) => types
            .iter()
            .all(|ty| is_concat_operand_type(environment, ty)),
        _ => false,
    }
}

fn node_span(node: &impl Node) -> Option<SourceSpan> {
    let (start, end) = node.range()?;

    Some(SourceSpan {
        start: SourcePosition::from_full_moon(start),
        end: SourcePosition::from_full_moon(end),
    })
}

fn node_start(node: &impl Node) -> SourcePosition {
    node.range()
        .map(|(start, _)| SourcePosition::from_full_moon(start))
        .unwrap_or(SourcePosition { line: 1, column: 1 })
}

fn span_size(span: SourceSpan) -> (usize, usize) {
    (
        span.end.line.saturating_sub(span.start.line),
        span.end.column.saturating_sub(span.start.column),
    )
}

fn starts_before_or_at(left: SourcePosition, right: SourcePosition) -> bool {
    (left.line, left.column) <= (right.line, right.column)
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

fn token_text(token: &full_moon::tokenizer::TokenReference) -> String {
    token.token().to_string().trim().to_owned()
}

pub(crate) fn binding_at<'a>(
    scope: &'a crate::ScopeMap,
    name: &str,
    position: SourcePosition,
) -> Option<&'a crate::ScopeDeclaration> {
    scope
        .declarations()
        .iter()
        .filter(|binding| {
            binding.name == name
                && contains_position(binding.scope_span, position)
                && position_key(binding.name_span.start) <= position_key(position)
        })
        .max_by_key(|binding| position_key(binding.name_span.start))
}

fn is_nil_literal(expression: &Expression) -> bool {
    matches!(expression, Expression::Symbol(token) if token_text(token) == "nil")
}

/// Resolve a local shader loader through the shared lexical assignment resolver.
///
/// A local declared without a value (`local water` assigned in `love.load`)
/// resolves to its only loader assignment anywhere in the file; several or
/// non-loader assignments leave it unresolved.
pub(crate) fn shader_loader_for_local<'a>(
    parsed: &'a ParsedSource,
    scope: &crate::ScopeMap,
    name: &str,
    position: SourcePosition,
) -> Option<std::borrow::Cow<'a, FunctionCall>> {
    let binding = binding_at(scope, name, position);
    if binding.is_some_and(|binding| {
        matches!(
            binding.kind,
            crate::ScopeDeclarationKind::Parameter | crate::ScopeDeclarationKind::Function
        )
    }) {
        return None;
    }
    let local = local_assignment_value_in_block(parsed.ast.nodes(), name, position, true);
    let declared_without_value = match (&local, binding) {
        (None, _) => true,
        (Some(local), Some(binding)) => {
            local.span == binding.name_span && local.expression.is_none_or(is_nil_literal)
        }
        (Some(_), None) => false,
    };
    if declared_without_value {
        return sole_shader_loader_assignment(parsed, scope, name, binding.map(|b| b.name_span))
            .map(std::borrow::Cow::Owned);
    }
    let local = local?;
    if binding.is_some_and(|binding| {
        position_key(local.span.start) < position_key(binding.name_span.start)
    }) {
        return None;
    }
    if local.return_index != 0 {
        return None;
    }
    let Expression::FunctionCall(call) = local.expression? else {
        return None;
    };
    Some(std::borrow::Cow::Borrowed(call))
}

fn sole_shader_loader_assignment(
    parsed: &ParsedSource,
    scope: &crate::ScopeMap,
    name: &str,
    binding: Option<SourceSpan>,
) -> Option<FunctionCall> {
    struct Assignments<'s> {
        scope: &'s crate::ScopeMap,
        name: &'s str,
        binding: Option<SourceSpan>,
        calls: Vec<FunctionCall>,
        other: bool,
    }
    impl Visitor for Assignments<'_> {
        fn visit_assignment(&mut self, assignment: &ast::Assignment) {
            let expressions = assignment.expressions().iter().collect::<Vec<_>>();
            for (index, variable) in assignment.variables().iter().enumerate() {
                if directly_assigned_name(variable).as_deref() != Some(self.name) {
                    continue;
                }
                let Some(span) = node_span(variable) else {
                    self.other = true;
                    continue;
                };
                if binding_at(self.scope, self.name, span.start).map(|binding| binding.name_span)
                    != self.binding
                {
                    continue;
                }
                match assignment_expression_for_local(&expressions, index) {
                    Some((Expression::FunctionCall(call), 0)) => self.calls.push(call.clone()),
                    None => {}
                    Some((expression, 0)) if is_nil_literal(expression) => {}
                    Some(_) => self.other = true,
                }
            }
        }
    }
    let mut assignments = Assignments {
        scope,
        name,
        binding,
        calls: Vec::new(),
        other: false,
    };
    assignments.visit_ast(&parsed.ast);
    if assignments.other || assignments.calls.len() != 1 {
        return None;
    }
    assignments.calls.pop()
}

#[cfg(test)]
mod reassignment_tests {
    use super::*;

    fn lua_type_at(source: &str, name: &str, line: usize, column: usize) -> Option<Type> {
        let parsed = crate::parse_lua_source("src/strings.lua", source).expect("lua parses");
        let environment = crate::types::build_type_environment(&parsed).expect("environment");
        SemanticModel::new(&parsed, &environment)
            .type_of_name(name, SourcePosition { line, column })
    }

    #[test]
    fn a_reassignment_value_sees_the_binding_from_before_it() {
        // The right-hand side of `n = n + 1` is the earlier `n`, so the
        // reassigned value keeps its type instead of becoming unknown.
        assert_eq!(
            lua_type_at("local n = 1\nn = n + 1\nreturn n\n", "n", 3, 8),
            Some(Type::number())
        );
        assert_eq!(
            lua_type_at("local s = \"a\"\ns = s .. \"b\"\nreturn s\n", "s", 3, 8),
            Some(Type::string())
        );
    }

    #[test]
    fn every_value_in_a_multi_assignment_sees_the_old_bindings() {
        let source = "local x = 1\nlocal y = \"a\"\nx, y = y, x\nreturn x, y\n";
        assert_eq!(
            lua_type_at(source, "x", 4, 8),
            Some(Type::string()),
            "the first target takes the old value of y"
        );
        assert_eq!(
            lua_type_at(source, "y", 4, 11),
            Some(Type::number()),
            "the second target takes the old value of x"
        );
    }

    #[test]
    fn a_self_dependent_parameter_reassignment_terminates() {
        let source = "local function f(str)\n  str = str:upper()\n  return str\nend\nreturn f\n";
        let _ = lua_type_at(source, "str", 3, 10);
    }

    #[test]
    fn shared_access_resolvers_require_every_union_member() {
        let parsed = crate::parse_tua_source("src/empty.tua", "").expect("empty source parses");
        let environment = crate::types::build_type_environment(&parsed).expect("environment");
        let with_x = Type::table([("x", TableField::required(Type::number()))]);
        let without_x = Type::table([("y", TableField::required(Type::number()))]);

        assert_eq!(
            resolve_table_field_type(&environment, &Type::union([with_x.clone(), without_x]), "x"),
            None
        );
        assert_eq!(
            resolve_table_field_type(&environment, &Type::union([with_x, Type::nil()]), "x"),
            None
        );
        assert_eq!(
            resolve_index_type(
                &environment,
                &Type::union([Type::array(Type::number()), Type::nil()]),
                &Type::number()
            ),
            None
        );
    }
}
