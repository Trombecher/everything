mod context;
mod evaluator;
#[cfg(test)]
mod tests;

pub use context::{Argument, EvaluationContext, FunctionContext, Thunk};
pub(crate) use evaluator::evaluate_stratified;
pub use evaluator::{Evaluator, RunOutcome, evaluate};
