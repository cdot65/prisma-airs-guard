//! Strict camelCase protojson wire types for Google Antigravity PreInvocation hooks.

use serde::{Deserialize, Serialize};

/// Input payload delivered by Antigravity on `stdin` for `PreInvocation`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreInvocationInput {
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub invocation_num: u64,
    #[serde(default)]
    pub initial_num_steps: u64,
    #[serde(default)]
    pub last_user_input: Option<String>,
    #[serde(default)]
    pub model_name: Option<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub artifact_directory_path: Option<String>,
    #[serde(default)]
    pub hook_event_name: Option<String>,
}

/// Output payload returned on `stdout` matching Antigravity's strict
/// `PreInvocationHookResult` protojson schema.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreInvocationOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inject_steps: Option<Vec<InjectedStep>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub termination_behavior: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InjectedStep {
    ErrorMessage(ErrorMessageStep),
    SystemMessage(SystemMessageStep),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorMessageStep {
    pub user_message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMessageStep {
    pub system_message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<SystemMessageMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemMessageMetadata {
    /// Rendered inline to the user without exposing text to the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_markdown: Option<String>,
}

impl PreInvocationOutput {
    /// Allow the model invocation to proceed without injecting steps.
    pub fn allow() -> Self {
        Self::default()
    }

    /// Halt execution before the model is called and show `user_message` to the user.
    pub fn terminate(user_message: impl Into<String>) -> Self {
        Self {
            inject_steps: Some(vec![InjectedStep::ErrorMessage(ErrorMessageStep {
                user_message: user_message.into(),
            })]),
            termination_behavior: Some("terminate".to_string()),
        }
    }

    /// Allow execution while showing a non-blocking inline markdown alert to the user
    /// (invisible to the LLM).
    pub fn alert(user_markdown: impl Into<String>) -> Self {
        Self {
            inject_steps: Some(vec![InjectedStep::SystemMessage(SystemMessageStep {
                system_message: String::new(),
                metadata: Some(SystemMessageMetadata {
                    user_markdown: Some(user_markdown.into()),
                }),
            })]),
            termination_behavior: None,
        }
    }

    /// Serialize to compact single-line JSON for `stdout`.
    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_serializes_to_empty_object() {
        assert_eq!(PreInvocationOutput::allow().to_json_line(), "{}");
    }

    #[test]
    fn terminate_serializes_strict_camel_case_schema() {
        let out = PreInvocationOutput::terminate("Blocked by Prisma AIRS");
        let val: serde_json::Value = serde_json::to_value(&out).unwrap();
        assert_eq!(
            val,
            serde_json::json!({
                "injectSteps": [
                    {
                        "errorMessage": {
                            "userMessage": "Blocked by Prisma AIRS"
                        }
                    }
                ],
                "terminationBehavior": "terminate"
            })
        );
    }

    #[test]
    fn alert_serializes_user_markdown_with_empty_system_message() {
        let out = PreInvocationOutput::alert("> **Prisma AIRS Alert**");
        let val: serde_json::Value = serde_json::to_value(&out).unwrap();
        assert_eq!(
            val,
            serde_json::json!({
                "injectSteps": [
                    {
                        "systemMessage": {
                            "systemMessage": "",
                            "metadata": {
                                "user_markdown": "> **Prisma AIRS Alert**"
                            }
                        }
                    }
                ]
            })
        );
    }

    #[test]
    fn input_deserializes_with_unknown_fields_ignored() {
        let raw = r#"{
            "conversationId": "conv-123",
            "invocationNum": 0,
            "initialNumSteps": 2,
            "lastUserInput": "hello world",
            "hookEventName": "PreInvocation",
            "futureUnknownField": true
        }"#;
        let parsed: PreInvocationInput = serde_json::from_str(raw).unwrap();
        assert_eq!(parsed.conversation_id, "conv-123");
        assert_eq!(parsed.invocation_num, 0);
        assert_eq!(parsed.last_user_input.as_deref(), Some("hello world"));
    }
}
