use crate::{
    context::{create_indent_trivia, create_newline_trivia, Context},
    fmt_symbol,
    formatters::{
        assignment::hang_at_equals_due_to_comments,
        expression::{format_expression, format_var},
        trivia::{
            strip_leading_trivia, FormatTriviaType, UpdateLeadingTrivia, UpdateTrailingTrivia,
        },
        trivia_util::{
            prepend_newline_indent, token_contains_comments, CommentSearch, GetLeadingTrivia,
            GetTrailingTrivia,
        },
    },
    shape::Shape,
};
use full_moon::{
    ast::{CompoundAssignment, CompoundOp},
    tokenizer::TokenReference,
};

pub fn format_compound_op(ctx: &Context, compound_op: &CompoundOp, shape: Shape) -> CompoundOp {
    fmt_op!(ctx, CompoundOp, compound_op, shape, {
        PlusEqual = " += ",
        MinusEqual = " -= ",
        StarEqual = " *= ",
        SlashEqual = " /= ",
        #[cfg(feature = "luau")]
        PercentEqual = " %= ",
        CaretEqual = " ^= ",
        #[cfg(feature = "luau")]
        TwoDotsEqual = " ..= ",
        #[cfg(feature = "luau")]
        DoubleSlashEqual = " //= ",
        #[cfg(feature = "cfxlua")]
        DoubleLessThanEqual = " <<= ",
        #[cfg(feature = "cfxlua")]
        DoubleGreaterThanEqual = " >>= ",
        #[cfg(feature = "cfxlua")]
        AmpersandEqual = " &= ",
        #[cfg(feature = "cfxlua")]
        PipeEqual = " |= ",
    }, |other| panic!("unknown node {:?}", other))
}

fn with_operator_token(operator: CompoundOp, token: TokenReference) -> CompoundOp {
    match operator {
        CompoundOp::PlusEqual(_) => CompoundOp::PlusEqual(token),
        CompoundOp::MinusEqual(_) => CompoundOp::MinusEqual(token),
        CompoundOp::StarEqual(_) => CompoundOp::StarEqual(token),
        CompoundOp::SlashEqual(_) => CompoundOp::SlashEqual(token),
        CompoundOp::CaretEqual(_) => CompoundOp::CaretEqual(token),
        #[cfg(feature = "luau")]
        CompoundOp::PercentEqual(_) => CompoundOp::PercentEqual(token),
        #[cfg(feature = "luau")]
        CompoundOp::TwoDotsEqual(_) => CompoundOp::TwoDotsEqual(token),
        #[cfg(feature = "luau")]
        CompoundOp::DoubleSlashEqual(_) => CompoundOp::DoubleSlashEqual(token),
        #[cfg(feature = "cfxlua")]
        CompoundOp::DoubleLessThanEqual(_) => CompoundOp::DoubleLessThanEqual(token),
        #[cfg(feature = "cfxlua")]
        CompoundOp::DoubleGreaterThanEqual(_) => CompoundOp::DoubleGreaterThanEqual(token),
        #[cfg(feature = "cfxlua")]
        CompoundOp::AmpersandEqual(_) => CompoundOp::AmpersandEqual(token),
        #[cfg(feature = "cfxlua")]
        CompoundOp::PipeEqual(_) => CompoundOp::PipeEqual(token),
        other => panic!("unknown node {:?}", other),
    }
}

pub fn format_compound_assignment(
    ctx: &Context,
    compound_assignment: &CompoundAssignment,
    shape: Shape,
) -> CompoundAssignment {
    // Calculate trivia
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    let lhs = format_var(ctx, compound_assignment.lhs(), shape)
        .update_leading_trivia(FormatTriviaType::Append(leading_trivia));
    let compound_operator = format_compound_op(ctx, compound_assignment.compound_operator(), shape);
    let mut operator_token = compound_operator.token().to_owned();
    // The ordinary assignment formatter already hangs the equals token
    // and RHS around comments. Compound assignment has the same trivia
    // obligation; putting the RHS immediately after a line comment
    // otherwise comments out the operand (or the operator itself).
    let shape = if lhs.has_trailing_comments(CommentSearch::Single) {
        let shape = shape
            .reset()
            .increment_additional_indent()
            .add_width(operator_token.token().to_string().len() + 1);
        operator_token = prepend_newline_indent(ctx, &operator_token, shape);
        shape
    } else {
        shape + (strip_leading_trivia(&lhs).to_string().len() + compound_operator.to_string().len())
    };

    let rhs = compound_assignment.rhs();
    let rhs = if token_contains_comments(&operator_token)
        || rhs.has_leading_comments(CommentSearch::Single)
    {
        let (op, expression) = hang_at_equals_due_to_comments(ctx, &operator_token, rhs, shape);
        operator_token = op;
        expression
    } else {
        format_expression(ctx, rhs, shape)
    }
    .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia));

    CompoundAssignment::new(
        lhs,
        with_operator_token(compound_operator, operator_token),
        rhs,
    )
}
