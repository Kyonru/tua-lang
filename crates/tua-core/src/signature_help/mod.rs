use std::path::Path;

use full_moon::ast::{Call, Expression, FunctionArgs, FunctionCall, Suffix};
use full_moon::node::Node;
use full_moon::visitors::Visitor;

use crate::ast_utils::field_chain_before_first_call;
use crate::lua::{self, LuaItem, LuaItemKind};
use crate::module_index::required_module_export_for_fields;
use crate::semantic::{resolve_aliases, resolve_field_chain_type, SemanticModel};
use crate::signal::{self, SignalEventIndex};
use crate::source_text::{byte_for_column, is_identifier_continue, is_identifier_start};
use crate::types::{
    build_type_environment_with_diagnostics, instantiate_generic_function, FunctionType, Type,
    TypeEnvironment, TypedFunction, TypedFunctionOverload, TypedParameter,
};
use crate::{ecs, input, object_pool, state_machine, store};
use crate::{parse_tua_source, Diagnostic, ParsedSource, SourcePosition};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignatureHelp {
    pub signatures: Vec<SignatureInformation>,
    pub active_signature: usize,
    pub active_parameter: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignatureInformation {
    pub label: String,
    pub parameters: Vec<ParameterInformation>,
    pub documentation: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParameterInformation {
    pub label: String,
    pub documentation: Option<String>,
}

pub fn signature_help_tua_source(
    path: impl AsRef<Path>,
    source: impl Into<String>,
    position: SourcePosition,
) -> Result<Option<SignatureHelp>, Vec<Diagnostic>> {
    let path = path.as_ref().to_path_buf();
    let source = source.into();
    let Some(context) = call_context(&source, position) else {
        return Ok(None);
    };

    let parsed = match parse_signature_help_source(&path, &source, position) {
        Ok(parsed) => parsed,
        Err(diagnostics) => {
            return lua_signature_help(&context).map(Some).ok_or(diagnostics);
        }
    };
    let (environment, diagnostics) = build_type_environment_with_diagnostics(&parsed);
    let environment = ecs::augment_environment(environment);

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    Ok(signature_help_parsed_source_with_context(
        &parsed,
        context,
        &environment,
        None,
    ))
}

pub fn signature_help_parsed_source(
    parsed: &ParsedSource,
    position: SourcePosition,
) -> Result<Option<SignatureHelp>, Vec<Diagnostic>> {
    let (environment, diagnostics) = build_type_environment_with_diagnostics(parsed);
    let environment = ecs::augment_environment(environment);

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    Ok(signature_help_parsed_source_with_environment(
        parsed,
        position,
        &environment,
    ))
}

pub(crate) fn signature_help_parsed_source_with_environment(
    parsed: &ParsedSource,
    position: SourcePosition,
    environment: &TypeEnvironment,
) -> Option<SignatureHelp> {
    signature_help_parsed_source_with_environment_and_signal_index(
        parsed,
        position,
        environment,
        None,
    )
}

pub(crate) fn signature_help_parsed_source_with_environment_and_signal_index(
    parsed: &ParsedSource,
    position: SourcePosition,
    environment: &TypeEnvironment,
    signal_index: Option<&SignalEventIndex>,
) -> Option<SignatureHelp> {
    signature_help_in_source_with_environment_and_signal_index(
        &parsed.source,
        parsed,
        position,
        environment,
        signal_index,
    )
}

pub(crate) fn signature_help_in_source_with_environment_and_signal_index(
    source: &str,
    parsed: &ParsedSource,
    position: SourcePosition,
    environment: &TypeEnvironment,
    signal_index: Option<&SignalEventIndex>,
) -> Option<SignatureHelp> {
    let context = call_context(source, position)?;
    signature_help_parsed_source_with_context(parsed, context, environment, signal_index)
}

fn signature_help_parsed_source_with_context(
    parsed: &ParsedSource,
    context: CallContext,
    environment: &TypeEnvironment,
    signal_index: Option<&SignalEventIndex>,
) -> Option<SignatureHelp> {
    let resolver = SignatureResolver {
        parsed,
        environment,
        semantic: SemanticModel::new(parsed, environment),
        signal_index,
    };
    let mut signatures = resolver.signatures_for_context(&context)?;
    if context.is_method_call {
        let receiver_type = resolver.method_receiver_type(&context);
        for signature in &mut signatures {
            strip_method_receiver(
                signature,
                &context,
                receiver_type.as_ref(),
                resolver.environment,
            );
        }
    }
    let save_documentation = match context.callee_parts.as_slice() {
        [root, member]
            if root == crate::save::MODULE_NAME
                && environment
                    .local(crate::save::MODULE_NAME)
                    .is_some_and(crate::save::is_builtin) =>
        {
            crate::save::builder_documentation(member)
        }
        parts
            if context.is_method_call
                && parts.len() >= 2
                && resolver
                    .method_receiver_type(&context)
                    .is_some_and(|ty| crate::save::is_contract(&ty)) =>
        {
            parts
                .last()
                .and_then(|member| crate::save::contract_method_documentation(member))
        }
        _ => None,
    };
    if let Some(documentation) = save_documentation {
        for signature in &mut signatures {
            signature
                .documentation
                .get_or_insert_with(|| documentation.to_owned());
        }
    }
    let active_signature = active_signature_for_literal_argument(
        &signatures,
        context.argument_count,
        context.first_string_argument.as_deref(),
        environment,
    )
    .unwrap_or_else(|| active_signature_for_argument_count(&signatures, context.argument_count));
    let active_parameter =
        active_parameter_for_signature(context.active_parameter, &signatures[active_signature]);

    Some(SignatureHelp {
        signatures,
        active_signature,
        active_parameter,
    })
}

struct SignatureResolver<'a> {
    parsed: &'a ParsedSource,
    environment: &'a TypeEnvironment,
    semantic: SemanticModel<'a>,
    signal_index: Option<&'a SignalEventIndex>,
}

impl<'a> SignatureResolver<'a> {
    fn signatures_for_typed_function(
        &self,
        function: &TypedFunction,
        name: Option<&str>,
        context: &CallContext,
    ) -> Vec<SignatureInformation> {
        let specialized = self.specialize_generic_function(function, context);
        signatures_from_typed_function(&specialized, name)
    }

    fn specialize_generic_function(
        &self,
        function: &TypedFunction,
        context: &CallContext,
    ) -> TypedFunction {
        if function.generic_parameters.is_empty() {
            return function.clone();
        }
        let Some(Type::Function(scheme)) = function.as_type() else {
            return function.clone();
        };
        let Some(mut arguments) = self.generic_call_arguments(context) else {
            return function.clone();
        };
        if context.is_method_call {
            arguments.insert(0, self.method_receiver_type(context));
        }
        let Ok(instantiated) =
            instantiate_generic_function(&scheme, &arguments, &self.environment.to_type_context())
        else {
            return function.clone();
        };
        if instantiated.generic_parameters.len() == scheme.generic_parameters.len() {
            return function.clone();
        }

        let mut specialized = function.clone();
        specialized.generic_parameters = instantiated.generic_parameters.clone();
        for (parameter, inferred) in specialized
            .parameters
            .iter_mut()
            .zip(&instantiated.parameters)
        {
            parameter.ty = inferred.ty.clone();
        }
        specialized.vararg_type = instantiated.vararg_type.as_deref().cloned();
        specialized.return_types = instantiated.return_types_or_any().to_vec();
        specialized.return_type = specialized.return_types.first().cloned();
        specialized.guarded_return_types = instantiated.guarded_return_types.clone();
        specialized
    }

    fn generic_call_arguments(&self, context: &CallContext) -> Option<Vec<Option<Type>>> {
        if context.expression_receiver.is_some() {
            return None;
        }
        let position = self
            .parsed
            .raw
            .parser_position_for_source(context.position)
            .unwrap_or(context.position);
        let generated_class_constructor = match context.callee_parts.as_slice() {
            [class_name, method]
                if method == "new"
                    && self.parsed.class_declarations.iter().any(|class| {
                        class.name == *class_name && !class.generic_parameters.is_empty()
                    }) =>
            {
                Some(format!("{class_name}_new"))
            }
            _ => None,
        };
        let mut finder = FunctionCallAtPosition {
            parts: &context.callee_parts,
            generated_class_constructor,
            position,
            found: None,
        };
        finder.visit_ast(&self.parsed.ast);
        let (_, call) = finder.found?;
        let mut arguments = function_call_arguments(&call)?;
        let mut types = Vec::with_capacity(arguments.len());
        for argument in arguments.drain(..) {
            let ended_before_cursor = argument
                .range()
                .map(|(_, end)| crate::parser::SourcePosition::from_full_moon(end))
                .is_some_and(|end| position_key(end) <= position_key(position));
            types.push(
                ended_before_cursor
                    .then(|| {
                        self.semantic
                            .type_of_expression_return(&argument, context.position, 0)
                    })
                    .flatten(),
            );
        }
        Some(types)
    }

    fn signature_for_type(
        &self,
        name: &str,
        ty: &Type,
        context: &CallContext,
    ) -> Option<SignatureInformation> {
        match resolve_aliases(self.environment, ty, 0) {
            Type::Function(function) if !function.generic_parameters.is_empty() => {
                let typed = crate::semantic::typed_function_from_function_type(
                    Some(name.to_owned()),
                    function,
                );
                self.signatures_for_typed_function(&typed, Some(name), context)
                    .into_iter()
                    .next()
            }
            resolved => signature_from_type(name, &resolved, self.environment),
        }
    }

    fn signatures_for_context(&self, context: &CallContext) -> Option<Vec<SignatureInformation>> {
        if let Some(expression) = &context.expression_receiver {
            let receiver = self
                .semantic
                .type_of_receiver_expression(expression, context.position)?;
            let member = context.callee_parts.last()?;
            let label = format!(
                "{expression}{}{member}",
                if context.is_method_call { ':' } else { '.' }
            );
            if let Some(item) = self.semantic.lua_type_field_item(&receiver, member) {
                return signatures_from_lua_item(item);
            }
            let ty =
                crate::semantic::resolve_table_field_type(self.environment, &receiver, member)?;
            return self
                .signature_for_type(&label, &ty, context)
                .map(|signature| vec![signature]);
        }
        self.signatures_for_parts(context)
    }

    fn method_receiver_type(&self, context: &CallContext) -> Option<Type> {
        if let Some(expression) = &context.expression_receiver {
            return self
                .semantic
                .type_of_receiver_expression(expression, context.position);
        }
        if !context.is_method_call || context.callee_parts.len() < 2 {
            return None;
        }

        self.semantic.type_of_field_chain(
            &context.callee_parts[..context.callee_parts.len() - 1],
            context.position,
        )
    }

    fn signatures_for_parts(&self, context: &CallContext) -> Option<Vec<SignatureInformation>> {
        let parts = &context.callee_parts;
        let position = context.position;
        let (root, fields) = parts.split_first()?;
        let qualified_name = parts.join(".");

        if let Some(function) = self.signal_emit_payload_function(context) {
            return Some(self.signatures_for_typed_function(
                &function,
                Some(&qualified_name),
                context,
            ));
        }

        if let Some(function) = self.semantic.project_module_signature(parts, position) {
            return Some(self.signatures_for_typed_function(
                function,
                Some(&qualified_name),
                context,
            ));
        }

        if (!fields.is_empty() && self.environment.exact_module_binding(root).is_some())
            || self
                .semantic
                .function_at_source_position(&qualified_name, context.position)
                .is_some()
        {
            let function = self
                .semantic
                .typed_function_for_call_parts(parts, position)?;
            return Some(self.signatures_for_typed_function(
                &function,
                Some(&qualified_name),
                context,
            ));
        }

        if fields.is_empty() {
            if let Some(ty) = self.environment.local(root) {
                return self
                    .signature_for_type(root, ty, context)
                    .map(|signature| vec![signature]);
            }

            if let Some(function) = self
                .semantic
                .function_at_source_position(root, context.position)
            {
                return Some(self.signatures_for_typed_function(function, Some(root), context));
            }

            if self.environment.has_busted_globals() {
                if let Some(item) = self
                    .semantic
                    .lua_function_item_for_call_parts(parts, position)
                {
                    return signatures_from_lua_item(item);
                }
            }
        }

        if !fields.is_empty() {
            if let Some(export) = required_module_export_for_fields(self.parsed, root, fields) {
                if let Some(mut signature) =
                    self.signature_for_type(&qualified_name, &export.ty, context)
                {
                    if signature.documentation.is_none() {
                        signature.documentation = export.documentation;
                    }
                    apply_parameter_documentation(&mut signature, export.parameter_documentation);

                    return Some(vec![signature]);
                }
            }

            if let Some(function) = self.object_pool_typed_function(parts, position) {
                return Some(self.signatures_for_typed_function(
                    &function,
                    Some(&qualified_name),
                    context,
                ));
            }

            if let Some(function) = self.state_machine_typed_function(parts, position) {
                return Some(self.signatures_for_typed_function(
                    &function,
                    Some(&qualified_name),
                    context,
                ));
            }

            if let Some(function) = self.store_typed_function(parts, position) {
                return Some(self.signatures_for_typed_function(
                    &function,
                    Some(&qualified_name),
                    context,
                ));
            }

            if let Some(function) = self.input_typed_function(parts, position) {
                return Some(self.signatures_for_typed_function(
                    &function,
                    Some(&qualified_name),
                    context,
                ));
            }

            if let Some(item) = self
                .semantic
                .lua_function_item_for_call_parts(parts, position)
            {
                return signatures_from_lua_item(item);
            }

            if let Some(function) = self.semantic.typed_function_for_call_parts(parts, position) {
                return Some(self.signatures_for_typed_function(
                    &function,
                    Some(&qualified_name),
                    context,
                ));
            }

            if let Some(ty) = resolve_field_chain_type(self.environment, parts) {
                if let Some(signature) = self.signature_for_type(&qualified_name, &ty, context) {
                    return Some(vec![signature]);
                }
            }

            if self.environment.local(root).is_some() {
                return None;
            }
        }

        if let Some(signatures) = lua_signatures_for_parts(parts) {
            return Some(signatures);
        }

        self.semantic
            .typed_function_for_call_parts(parts, position)
            .map(|function| {
                self.signatures_for_typed_function(&function, Some(&qualified_name), context)
            })
    }

    fn signal_emit_payload_function(&self, context: &CallContext) -> Option<TypedFunction> {
        if !context.is_method_call || context.callee_parts.len() < 2 {
            return None;
        }

        let method = context.callee_parts.last()?;

        if method != "emit" {
            return None;
        }

        let receiver_parts = &context.callee_parts[..context.callee_parts.len() - 1];
        let event_name = context.first_string_argument.as_ref()?;
        let indexed_event = self.signal_index.and_then(|index| {
            index
                .event_for_receiver(
                    &self.parsed.path,
                    receiver_parts,
                    event_name,
                    context.position,
                )
                .map(|event| (index, event))
        });
        let schema = if let Some((index, event)) = indexed_event {
            // The project index includes only receivers confirmed as signal
            // buses, including exported module fields whose local type may be
            // less precise than their canonical project identity.
            // A conflicting project schema must remain generic; do not fall
            // back to one file's locally inferred payload.
            index.schema_for_event(event)?
        } else {
            let receiver_type = self
                .semantic
                .type_of_field_chain(receiver_parts, context.position)?;
            if !signal::type_is_signal_bus(self.environment, &receiver_type) {
                return None;
            }
            signal::event_schema_for_receiver(
                self.parsed,
                self.environment,
                receiver_parts,
                event_name,
                context.position,
            )?
        };

        Some(signal::event_emit_typed_function(
            &schema.name,
            &schema.payload,
        ))
    }

    fn object_pool_typed_function(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let (_, receiver_parts) = parts.split_last()?;
        let receiver_type = self
            .semantic
            .type_of_field_chain(receiver_parts, position)?;

        object_pool::pool_item_type(self.environment, &receiver_type)?;
        self.semantic.typed_function_for_call_parts(parts, position)
    }

    fn state_machine_typed_function(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let (_, receiver_parts) = parts.split_last()?;
        let receiver_type = self
            .semantic
            .type_of_field_chain(receiver_parts, position)?;

        if !state_machine::type_is_state_machine(self.environment, &receiver_type) {
            return None;
        }

        self.semantic.typed_function_for_call_parts(parts, position)
    }

    fn store_typed_function(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let (method, receiver_parts) = parts.split_last()?;
        let receiver_type = self
            .semantic
            .type_of_field_chain(receiver_parts, position)?;

        store::typed_member(self.environment, &receiver_type, method)
    }

    fn input_typed_function(
        &self,
        parts: &[String],
        position: SourcePosition,
    ) -> Option<TypedFunction> {
        let (method, receiver_parts) = parts.split_last()?;
        let receiver_type = self
            .semantic
            .type_of_field_chain(receiver_parts, position)?;

        input::typed_member(self.environment, &receiver_type, method)
    }
}

struct FunctionCallAtPosition<'a> {
    parts: &'a [String],
    generated_class_constructor: Option<String>,
    position: SourcePosition,
    found: Option<((usize, usize), FunctionCall)>,
}

impl Visitor for FunctionCallAtPosition<'_> {
    fn visit_function_call(&mut self, call: &FunctionCall) {
        let call_parts = field_chain_before_first_call(call);
        let matches_source = call_parts.as_deref() == Some(self.parts);
        let matches_generated_class_constructor = self
            .generated_class_constructor
            .as_ref()
            .is_some_and(|constructor| {
                call_parts
                    .as_ref()
                    .is_some_and(|parts| parts.len() == 1 && parts[0] == *constructor)
            });
        if !matches_source && !matches_generated_class_constructor {
            return;
        }
        let Some((start, end)) = call.range() else {
            return;
        };
        let start = SourcePosition::from_full_moon(start);
        let end = SourcePosition::from_full_moon(end);
        if position_key(start) > position_key(self.position)
            || position_key(self.position) > position_key(end)
        {
            return;
        }
        let span_size = (
            end.line - start.line,
            end.column.saturating_sub(start.column),
        );
        if self
            .found
            .as_ref()
            .is_none_or(|(current_size, _)| span_size < *current_size)
        {
            self.found = Some((span_size, call.clone()));
        }
    }
}

fn function_call_arguments(call: &FunctionCall) -> Option<Vec<Expression>> {
    let suffix = call.suffixes().find_map(|suffix| match suffix {
        Suffix::Call(call) => Some(call),
        _ => None,
    })?;
    let arguments = match (suffix, crate::ast_utils::anonymous_call_arguments(suffix)) {
        (_, Some(FunctionArgs::Parentheses { arguments, .. })) => {
            arguments.iter().cloned().collect()
        }
        (_, Some(FunctionArgs::String(value))) => {
            vec![Expression::String(value.clone())]
        }
        (_, Some(FunctionArgs::TableConstructor(value))) => {
            vec![Expression::TableConstructor(value.clone())]
        }
        (Call::MethodCall(method), _) => match method.args() {
            FunctionArgs::Parentheses { arguments, .. } => arguments.iter().cloned().collect(),
            FunctionArgs::String(value) => vec![Expression::String(value.clone())],
            FunctionArgs::TableConstructor(value) => {
                vec![Expression::TableConstructor(value.clone())]
            }
            _ => return None,
        },
        (_, _) => return None,
    };
    Some(arguments)
}

fn position_key(position: SourcePosition) -> (usize, usize) {
    (position.line, position.column)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CallContext {
    callee_parts: Vec<String>,
    active_parameter: usize,
    argument_count: usize,
    position: SourcePosition,
    is_method_call: bool,
    first_string_argument: Option<String>,
    expression_receiver: Option<String>,
}

fn call_context(source: &str, position: SourcePosition) -> Option<CallContext> {
    let cursor = byte_offset_for_position(source, position)?;
    let open = active_call_open(source, cursor)?;
    let (callee_parts, is_method_call, expression_receiver) = match callee_info_before(source, open)
    {
        Some((parts, method)) => (parts, method, None),
        None => {
            let (receiver, member, method) = expression_callee_before(source, open)?;
            (vec![member], method, Some(receiver))
        }
    };
    let (active_parameter, argument_count) = argument_context(source, open + 1, cursor);
    let first_string_argument = first_string_argument_after_open(&source[..cursor], open);

    Some(CallContext {
        callee_parts,
        active_parameter,
        argument_count,
        position,
        is_method_call,
        first_string_argument,
        expression_receiver,
    })
}

fn active_call_open(source: &str, cursor: usize) -> Option<usize> {
    let mut stack = Vec::new();
    let mut scanner = Scanner::new(source, cursor);

    while let Some((index, byte)) = scanner.next_code_byte() {
        match byte {
            b'(' => stack.push(index),
            b')' => {
                stack.pop();
            }
            _ => {}
        }
    }

    stack.into_iter().rev().find(|open| {
        callee_info_before(source, *open).is_some()
            || expression_callee_before(source, *open).is_some()
    })
}

fn expression_callee_before(source: &str, open: usize) -> Option<(String, String, bool)> {
    let bytes = source.as_bytes();
    let end = trim_ascii_whitespace_before(bytes, open);
    let start = reverse_identifier_start(bytes, end)?;
    let separator = trim_ascii_whitespace_before(bytes, start).checked_sub(1)?;
    if !matches!(bytes[separator], b'.' | b':') {
        return None;
    }
    let receiver = crate::source_text::receiver_before(source, separator)?;
    Some((
        receiver.to_owned(),
        source[start..end].to_owned(),
        bytes[separator] == b':',
    ))
}

fn callee_info_before(source: &str, open: usize) -> Option<(Vec<String>, bool)> {
    let bytes = source.as_bytes();
    let mut end = trim_ascii_whitespace_before(bytes, open);
    let mut parts = Vec::new();
    let mut is_method_call = false;

    loop {
        let start = reverse_identifier_start(bytes, end)?;

        parts.push(source[start..end].to_owned());
        end = trim_ascii_whitespace_before(bytes, start);

        if end == 0 || !matches!(bytes[end - 1], b'.' | b':') {
            break;
        }

        if parts.len() == 1 && bytes[end - 1] == b':' {
            is_method_call = true;
        }

        end = trim_ascii_whitespace_before(bytes, end - 1);
    }

    parts.reverse();
    (!parts.is_empty()).then_some((parts, is_method_call))
}

fn argument_context(source: &str, start: usize, cursor: usize) -> (usize, usize) {
    let mut has_argument = false;
    let mut active = 0;
    let mut depth = 0usize;
    let mut scanner = Scanner::new(
        &source[start.min(source.len())..],
        cursor.saturating_sub(start),
    );

    while let Some((_, byte)) = scanner.next_code_byte() {
        has_argument |= !byte.is_ascii_whitespace();
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => active += 1,
            _ => {}
        }
    }

    (active, if has_argument { active + 1 } else { 0 })
}

fn first_string_argument_after_open(source: &str, open: usize) -> Option<String> {
    let bytes = source.as_bytes();
    let mut index = open.checked_add(1)?.min(bytes.len());

    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }

    let quote = *bytes.get(index)?;

    if quote != b'"' && quote != b'\'' {
        return None;
    }

    let start = index + 1;
    index = start;

    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index = index.saturating_add(2),
            byte if byte == quote => return Some(source[start..index].to_owned()),
            _ => index += 1,
        }
    }

    None
}

struct Scanner<'a> {
    source: &'a str,
    cursor: usize,
    index: usize,
    quote: Option<u8>,
    escaped: bool,
    line_comment: bool,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str, cursor: usize) -> Self {
        Self {
            source,
            cursor: cursor.min(source.len()),
            index: 0,
            quote: None,
            escaped: false,
            line_comment: false,
        }
    }

    /// Skip a Lua long string/comment, including a partially typed closing delimiter.
    fn skip_long_bracket(&mut self, start: usize) -> bool {
        let bytes = self.source.as_bytes();
        if bytes.get(start) != Some(&b'[') {
            return false;
        }
        let mut open_end = start + 1;
        while open_end < self.cursor && bytes[open_end] == b'=' {
            open_end += 1;
        }
        if open_end >= self.cursor || bytes[open_end] != b'[' {
            return false;
        }
        let closing = format!("]{}]", "=".repeat(open_end - start - 1));
        self.index = self.source[open_end + 1..self.cursor]
            .find(&closing)
            .map(|offset| open_end + 1 + offset + closing.len())
            .unwrap_or(self.cursor);
        true
    }

    fn next_code_byte(&mut self) -> Option<(usize, u8)> {
        let bytes = self.source.as_bytes();

        while self.index < self.cursor {
            let index = self.index;
            let byte = bytes[index];

            self.index += 1;

            if self.line_comment {
                if byte == b'\n' {
                    self.line_comment = false;
                }
                continue;
            }

            if let Some(quote) = self.quote {
                if self.escaped {
                    self.escaped = false;
                } else if byte == b'\\' {
                    self.escaped = true;
                } else if byte == quote {
                    self.quote = None;
                }
                continue;
            }

            if byte == b'-' && self.index < self.cursor && bytes[self.index] == b'-' {
                self.index += 1;
                if self.skip_long_bracket(self.index) {
                    continue;
                }
                self.line_comment = true;
                continue;
            }

            if byte == b'[' && self.skip_long_bracket(index) {
                return Some((index, b'"'));
            }

            if byte == b'"' || byte == b'\'' {
                self.quote = Some(byte);
                // The literal is an argument even when its contents are empty.
                return Some((index, byte));
            }

            return Some((index, byte));
        }

        None
    }
}

fn signature_from_typed_function(
    function: &TypedFunction,
    name: Option<&str>,
) -> SignatureInformation {
    let name = format!(
        "{}{}",
        name.or(function.name.as_deref()).unwrap_or("<anonymous>"),
        generic_parameter_suffix(&function.generic_parameters)
    );
    let mut parameter_labels = function
        .parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            typed_parameter_label_with_optional(
                parameter,
                index >= function.required_parameter_count,
            )
        })
        .collect::<Vec<_>>();
    let mut parameters = function
        .parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| ParameterInformation {
            label: typed_parameter_label_with_optional(
                parameter,
                index >= function.required_parameter_count,
            ),
            documentation: parameter.documentation.clone(),
        })
        .collect::<Vec<_>>();

    if function.has_varargs {
        parameter_labels.push(typed_vararg_label(function.vararg_type.as_ref()));
        parameters.push(ParameterInformation {
            label: typed_vararg_label(function.vararg_type.as_ref()),
            documentation: None,
        });
    }

    signature_from_parameter_information(
        parameters,
        format!(
            "function {name}({}): {}",
            parameter_labels.join(", "),
            format_type_list(&function.return_types_or_any())
        ),
        function.documentation.clone(),
    )
}

fn generic_parameter_suffix(parameters: &[crate::parser::GenericParameter]) -> String {
    if parameters.is_empty() {
        return String::new();
    }

    format!(
        "<{}>",
        parameters
            .iter()
            .map(|parameter| {
                parameter.protocol_bound.as_ref().map_or_else(
                    || parameter.name.clone(),
                    |bound| format!("{}: {}", parameter.name, bound.name),
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn signatures_from_typed_function(
    function: &TypedFunction,
    name: Option<&str>,
) -> Vec<SignatureInformation> {
    let mut signatures = Vec::new();
    let name = name.or(function.name.as_deref()).unwrap_or("<anonymous>");

    if should_show_primary_typed_signature(function) {
        signatures.push(signature_from_typed_function(function, Some(name)));
    }

    signatures.extend(
        function
            .overloads
            .iter()
            .map(|overload| signature_from_typed_overload(name, overload)),
    );

    signatures
}

fn should_show_primary_typed_signature(function: &TypedFunction) -> bool {
    function.overloads.is_empty()
        || function
            .parameters
            .iter()
            .any(|parameter| parameter.ty != Type::Any)
        || function.vararg_type.is_some()
}

fn signature_from_typed_overload(
    name: &str,
    overload: &TypedFunctionOverload,
) -> SignatureInformation {
    let mut parameter_labels = overload
        .parameters
        .iter()
        .map(typed_parameter_label)
        .collect::<Vec<_>>();
    let mut parameters = overload
        .parameters
        .iter()
        .map(|parameter| ParameterInformation {
            label: typed_parameter_label(parameter),
            documentation: parameter.documentation.clone(),
        })
        .collect::<Vec<_>>();

    if overload.has_varargs {
        parameter_labels.push(typed_vararg_label(overload.vararg_type.as_ref()));
        parameters.push(ParameterInformation {
            label: typed_vararg_label(overload.vararg_type.as_ref()),
            documentation: None,
        });
    }

    signature_from_parameter_information(
        parameters,
        format!(
            "function {name}({}): {}",
            parameter_labels.join(", "),
            format_type_list(&overload.return_types_or_any())
        ),
        overload.documentation.clone(),
    )
}

fn typed_parameter_label_with_optional(parameter: &TypedParameter, optional: bool) -> String {
    if optional && !parameter.name.is_empty() {
        format!("{}?: {}", parameter.name, parameter.ty)
    } else {
        typed_parameter_label(parameter)
    }
}

fn typed_parameter_label(parameter: &TypedParameter) -> String {
    if parameter.name.is_empty() {
        parameter.ty.to_string()
    } else {
        format!("{}: {}", parameter.name, parameter.ty)
    }
}

fn typed_vararg_label(ty: Option<&Type>) -> String {
    ty.map(|ty| format!("...: {ty}"))
        .unwrap_or_else(|| "...".to_owned())
}

fn strip_method_receiver(
    signature: &mut SignatureInformation,
    context: &CallContext,
    receiver_type: Option<&Type>,
    environment: &TypeEnvironment,
) {
    let Some(first) = signature.parameters.first() else {
        return;
    };

    if !is_synthetic_method_receiver(&first.label, receiver_type, environment) {
        return;
    }

    signature.parameters.remove(0);

    let parameter_labels = signature
        .parameters
        .iter()
        .map(|parameter| parameter.label.clone())
        .collect::<Vec<_>>();
    let return_label = signature
        .label
        .rsplit_once("): ")
        .map(|(_, return_label)| return_label)
        .unwrap_or("any");

    signature.label = format!(
        "function {}({}): {}",
        method_display_name(&context.callee_parts),
        parameter_labels.join(", "),
        return_label
    );
}

pub(crate) fn is_synthetic_method_receiver(
    label: &str,
    receiver_type: Option<&Type>,
    environment: &TypeEnvironment,
) -> bool {
    label.starts_with("self:")
        || label == "any"
        || receiver_type.is_some_and(|ty| {
            label == ty.to_string()
                || environment
                    .to_type_context()
                    .is_assignable(ty, &Type::named(label))
        })
}

fn method_display_name(parts: &[String]) -> String {
    let Some((method, receiver_parts)) = parts.split_last() else {
        return "<anonymous>".to_owned();
    };

    if receiver_parts.is_empty() {
        method.clone()
    } else {
        format!("{}:{method}", receiver_parts.join("."))
    }
}

fn signature_from_type(
    name: &str,
    ty: &Type,
    environment: &TypeEnvironment,
) -> Option<SignatureInformation> {
    match resolve_aliases(environment, ty, 0) {
        Type::Readonly(inner) => signature_from_type(name, &inner, environment),
        Type::Function(function) => Some(signature_from_function_type(name, &function)),
        Type::Union(types) => types
            .iter()
            .find_map(|ty| signature_from_type(name, ty, environment)),
        Type::Any
        | Type::Alias(_)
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

fn signature_from_function_type(name: &str, function: &FunctionType) -> SignatureInformation {
    let mut parameters = function
        .parameters
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    if let Some(vararg_type) = function.vararg_type.as_deref() {
        parameters.push(format!("...: {vararg_type}"));
    }

    let mut signature = signature_from_parts(
        format!(
            "function {name}{}({}): {}",
            generic_parameter_suffix(&function.generic_parameters),
            parameters.join(", "),
            format_type_list(function.return_types_or_any())
        ),
        parameters,
        None,
    );
    for (hint, parameter) in signature.parameters.iter_mut().zip(&function.parameters) {
        hint.documentation.clone_from(&parameter.documentation);
    }
    signature
}

fn format_type_list(types: &[Type]) -> String {
    types
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn lua_signature_help(context: &CallContext) -> Option<SignatureHelp> {
    let signatures = lua_signatures_for_parts(&context.callee_parts)?;
    let active_signature = active_signature_for_argument_count(&signatures, context.argument_count);
    let active_parameter =
        active_parameter_for_signature(context.active_parameter, &signatures[active_signature]);

    Some(SignatureHelp {
        signatures,
        active_signature,
        active_parameter,
    })
}

fn lua_signatures_for_parts(parts: &[String]) -> Option<Vec<SignatureInformation>> {
    let item = lua::hover_item(parts)?;

    if item.kind != LuaItemKind::Function {
        return None;
    }

    signatures_from_lua_item(item)
}

fn signatures_from_lua_item(item: LuaItem) -> Option<Vec<SignatureInformation>> {
    if let Some(signatures) = lua::signature_variants(item) {
        let signatures = signatures
            .iter()
            .map(signature_from_lua_signature)
            .collect::<Vec<_>>();

        if !signatures.is_empty() {
            return Some(signatures);
        }
    }

    let parameters = parameters_from_function_label(item.detail)?;

    Some(vec![signature_from_parts(
        item.detail.to_owned(),
        parameters,
        Some(item.documentation.to_owned()),
    )])
}

fn signature_from_lua_signature(signature: &lua::LuaSignature) -> SignatureInformation {
    signature_from_parameter_information(
        signature
            .parameters
            .iter()
            .map(|parameter| ParameterInformation {
                label: parameter.label.to_owned(),
                documentation: non_empty_documentation(parameter.documentation),
            })
            .collect(),
        signature.label.to_owned(),
        non_empty_documentation(signature.documentation),
    )
}

fn parameters_from_function_label(label: &str) -> Option<Vec<String>> {
    let start = label.find('(')? + 1;
    let end = label[start..].find(')')? + start;
    let parameters = label[start..end].trim();

    if parameters.is_empty() {
        return Some(Vec::new());
    }

    Some(
        parameters
            .split(',')
            .map(str::trim)
            .filter(|parameter| !parameter.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

fn signature_from_parts(
    label: String,
    parameters: Vec<String>,
    documentation: Option<String>,
) -> SignatureInformation {
    signature_from_parameter_information(
        parameters
            .into_iter()
            .map(|label| ParameterInformation {
                label,
                documentation: None,
            })
            .collect(),
        label,
        documentation,
    )
}

fn signature_from_parameter_information(
    parameters: Vec<ParameterInformation>,
    label: String,
    documentation: Option<String>,
) -> SignatureInformation {
    SignatureInformation {
        label,
        parameters,
        documentation,
    }
}

fn non_empty_documentation(documentation: &str) -> Option<String> {
    (!documentation.trim().is_empty()).then(|| documentation.to_owned())
}

fn apply_parameter_documentation(
    signature: &mut SignatureInformation,
    documentation: Vec<Option<String>>,
) {
    for (parameter, documentation) in signature.parameters.iter_mut().zip(documentation) {
        if parameter.documentation.is_none() {
            parameter.documentation = documentation;
        }
    }
}

fn active_parameter_for_signature(active: usize, signature: &SignatureInformation) -> usize {
    signature
        .parameters
        .len()
        .checked_sub(1)
        .map(|last| active.min(last))
        .unwrap_or(0)
}

fn active_signature_for_literal_argument(
    signatures: &[SignatureInformation],
    argument_count: usize,
    first_string: Option<&str>,
    environment: &TypeEnvironment,
) -> Option<usize> {
    let value = first_string?;
    // Escape decoding is handled by the parser/checker; do not guess from an
    // incomplete or escaped source spelling in this recovery context.
    if value.contains('\\') {
        return None;
    }
    let actual = Type::string_literal(value);
    let context = environment.to_type_context();
    // Prefer the narrowest literal contract; preserve declaration order on ties.
    signatures
        .iter()
        .enumerate()
        .filter_map(|(index, signature)| {
            if argument_count > signature.parameters.len() {
                return None;
            }
            let first = signature.parameters.first()?;
            let label = first
                .label
                .split_once(": ")
                .map_or(first.label.as_str(), |(_, ty)| ty);
            let ty = crate::types::type_from_tua_type(&crate::parser::parse_tua_type_text(label));
            let ty = resolve_aliases(environment, &ty, 0);
            let alternatives = match &ty {
                Type::StringLiteral(_) => 1,
                Type::Union(types)
                    if types.iter().all(|ty| matches!(ty, Type::StringLiteral(_))) =>
                {
                    types.len()
                }
                _ => return None,
            };
            context
                .is_assignable(&actual, &ty)
                .then_some((alternatives, index))
        })
        .min()
        .map(|(_, index)| index)
}

fn active_signature_for_argument_count(
    signatures: &[SignatureInformation],
    argument_count: usize,
) -> usize {
    if argument_count == 0 {
        return signatures
            .iter()
            .position(|signature| signature.parameters.is_empty())
            .unwrap_or(0);
    }
    signatures
        .iter()
        .position(|signature| argument_count <= signature.parameters.len())
        .unwrap_or(0)
}

fn parse_signature_help_source(
    path: &Path,
    source: &str,
    position: SourcePosition,
) -> Result<ParsedSource, Vec<Diagnostic>> {
    parse_tua_source(path, source.to_owned()).or_else(|_| {
        let source = source_with_line_removed(source, position.line);
        let recovered =
            crate::classes::source_with_closed_editor_declarations(&source).unwrap_or(source);
        parse_tua_source(path, recovered)
    })
}

fn source_with_line_removed(source: &str, line_to_remove: usize) -> String {
    let mut output = String::with_capacity(source.len());
    let mut current_line = 1;
    let mut line_start = 0;

    for (index, character) in source.char_indices() {
        if character != '\n' {
            continue;
        }

        if current_line == line_to_remove {
            output.push('\n');
        } else {
            output.push_str(&source[line_start..=index]);
        }

        current_line += 1;
        line_start = index + 1;
    }

    if line_start < source.len() {
        if current_line == line_to_remove {
            output.push('\n');
        } else {
            output.push_str(&source[line_start..]);
        }
    }

    output
}

fn byte_offset_for_position(source: &str, position: SourcePosition) -> Option<usize> {
    let mut offset = 0;

    for (line_index, segment) in source.split_inclusive('\n').enumerate() {
        let line_number = line_index + 1;
        let line = segment
            .strip_suffix('\n')
            .unwrap_or(segment)
            .strip_suffix('\r')
            .unwrap_or_else(|| segment.strip_suffix('\n').unwrap_or(segment));

        if line_number == position.line {
            return Some(offset + byte_for_column(line, position.column).min(line.len()));
        }

        offset += segment.len();
    }

    if position.line == source.split('\n').count() {
        let line = source
            .rsplit_once('\n')
            .map(|(_, line)| line)
            .unwrap_or(source);

        return Some(offset + byte_for_column(line, position.column).min(line.len()));
    }

    None
}

fn trim_ascii_whitespace_before(bytes: &[u8], mut end: usize) -> usize {
    end = end.min(bytes.len());

    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }

    end
}

fn reverse_identifier_start(bytes: &[u8], end: usize) -> Option<usize> {
    if end == 0 || !is_identifier_continue(*bytes.get(end - 1)?) {
        return None;
    }

    let mut start = end - 1;

    while start > 0 && is_identifier_continue(bytes[start - 1]) {
        start -= 1;
    }

    is_identifier_start(bytes[start]).then_some(start)
}

#[cfg(test)]
mod tests;
