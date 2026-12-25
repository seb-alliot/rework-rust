//! The automatic answers and the workflows.

// `model!` looks for the tables it refers to beside its own.
use entities_community_life::giveaway_template;
use entities_servers::guild;

#[path = "automation/auto_response.rs"]
pub mod auto_response;
#[path = "automation/scheduled_task.rs"]
pub mod scheduled_task;
#[path = "workflows/workflow.rs"]
pub mod workflow;
#[path = "workflows/workflow_cooldown.rs"]
pub mod workflow_cooldown;
#[path = "workflows/workflow_execution.rs"]
pub mod workflow_execution;
#[path = "workflows/workflow_execution_step.rs"]
pub mod workflow_execution_step;
#[path = "workflows/workflow_kept_message.rs"]
pub mod workflow_kept_message;
#[path = "workflows/workflow_member_run.rs"]
pub mod workflow_member_run;
#[path = "workflows/workflow_sweep.rs"]
pub mod workflow_sweep;
#[path = "workflows/workflow_temporary_role.rs"]
pub mod workflow_temporary_role;
#[path = "workflows/workflow_variable.rs"]
pub mod workflow_variable;
