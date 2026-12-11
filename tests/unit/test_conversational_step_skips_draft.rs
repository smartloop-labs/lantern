//! A conversational step drafts no reply; it passes its context through.
//!
//! The chat handler writes the final answer from the step's context,
//! streaming it token by token and closing with the cited sources.  A draft
//! from the step would hold the client until a whole reply was written, and
//! that reply would only feed a second generation.

use std::sync::Arc;

use parking_lot::{Mutex, RwLock};

use lantern::agents::mcp::argument_extractor::MCPArgumentExtractor;
use lantern::agents::mcp::dependency_analyzer::MCPDependencyAnalyzer;
use lantern::agents::mcp::explorer::Explorer;
use lantern::agents::mcp::mcp_agent::MCPAgent;
use lantern::agents::mcp::mcp_tool_caller::MCPToolCaller;
use lantern::agents::mcp::result_mapper::MCPResultMapper;
use lantern::agents::orchestration::context::OrchestratorContext;
use lantern::agents::orchestration::response_builder::ResponseBuilder;
use lantern::agents::orchestration::step_executor::StepExecutor;
use lantern::agents::planner::{PlanStep, StepType};
use lantern::llms::BaseLLM;
use lantern::utils::mcp_result_formatter::ResultFormatter;

use crate::shared::orch_exec::StubLLM;

fn executor() -> StepExecutor {
    let llm = StubLLM::shared("");
    let arg_extractor = Arc::new(MCPArgumentExtractor::new(llm.clone()));
    let tool_caller = Arc::new(MCPToolCaller::new(
        arg_extractor.clone(),
        Arc::new(Mutex::new(MCPResultMapper::new())),
        None,
    ));
    StepExecutor::new(
        llm.clone(),
        tool_caller.clone(),
        arg_extractor.clone(),
        Arc::new(MCPDependencyAnalyzer::new()),
        Arc::new(ResultFormatter::new(llm.clone())),
        Arc::new(Explorer::new(llm.clone(), Some(tool_caller), Some(arg_extractor), false)),
        Arc::new(MCPAgent::new(llm.clone())),
        Arc::new(ResponseBuilder::new(llm)),
    )
}

/// Run one conversational step on `answer`; returns the step's output.
fn converse(answer: Arc<StubLLM>) -> Option<(String, String)> {
    let ctx = Arc::new(RwLock::new(OrchestratorContext::new("hello there", Vec::new(), Vec::new(), "/tmp")));
    let step = PlanStep {
        step: 1,
        step_type: StepType::Conversational,
        instruction: "hello there".into(),
        capability: Some("general".into()),
        ..Default::default()
    };
    let llm: Arc<dyn BaseLLM> = answer;
    executor().execute(&ctx, &step, None, None, Some(llm))
}

#[test]
fn test_the_step_passes_its_context_through_without_drafting() {
    let answer = Arc::new(StubLLM::new("Hi!"));
    let out = converse(answer.clone());
    assert!(answer.prompts.lock().is_empty(), "the step must not call the answer model");
    let (text, _) = out.expect("the step still passes its context through");
    assert!(text.contains("hello there"), "context: {text}");
}
