use domovoi_core::ports::{
    LlmCapability, LlmError, LlmMessage, Part, Role, StopReason, ToolSpec, UsageSource,
};
use domovoi_llm::{Price, build};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::support::{KEY, ask, openai};

fn tool_call_response(arguments: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "id": "chatcmpl-1",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": {"name": "docker_ps", "arguments": arguments}
                }]
            },
            "finish_reason": "tool_calls"
        }],
        "usage": {"prompt_tokens": 80, "completion_tokens": 12, "total_tokens": 92}
    }))
}

#[tokio::test]
async fn openai_tool_calls_parse_arguments_and_reject_invalid_json() {
    let good = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(tool_call_response(r#"{"all": true}"#))
        .mount(&good)
        .await;

    let mut req = ask("Which containers are down?");
    req.messages.push(LlmMessage {
        role: Role::Assistant,
        parts: vec![Part::ToolCall {
            id: "call_0".to_owned(),
            name: "host_overview".to_owned(),
            input: json!({"verbose": false}),
        }],
    });
    req.messages.push(LlmMessage {
        role: Role::User,
        parts: vec![Part::ToolResult {
            id: "call_0".to_owned(),
            content: "agent offline".to_owned(),
            is_error: true,
        }],
    });
    let provider = build(&openai(&good.uri(), true), None).unwrap();
    assert_eq!(provider.id(), "openai_compatible");
    let response = provider.complete(req).await.unwrap();
    assert_eq!(response.stop, StopReason::ToolUse);
    assert_eq!(
        response.parts,
        vec![Part::ToolCall {
            id: "call_1".to_owned(),
            name: "docker_ps".to_owned(),
            input: json!({"all": true}),
        }]
    );
    assert_eq!(response.usage.input_tokens, 80);
    assert_eq!(response.usage.output_tokens, 12);

    let received = good.received_requests().await.unwrap();
    let body: Value = serde_json::from_slice(&received[0].body).unwrap();
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(
        messages[2]["tool_calls"][0]["function"]["arguments"], r#"{"verbose":false}"#,
        "arguments go out as a JSON string"
    );
    assert_eq!(messages[3]["role"], "tool");
    assert_eq!(messages[3]["tool_call_id"], "call_0");
    assert_eq!(messages[3]["content"], "error: agent offline");

    let bad = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(tool_call_response(r#"{"all": tru"#))
        .mount(&bad)
        .await;
    let provider = build(&openai(&bad.uri(), true), None).unwrap();
    let err = provider.complete(ask("again")).await.unwrap_err();
    assert!(
        matches!(&err, LlmError::InvalidResponse(m) if m.contains("docker_ps")),
        "{err:?}"
    );
}

#[tokio::test]
async fn openai_works_without_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": {"role": "assistant", "content": "All good."},
                "finish_reason": "length"
            }]
        })))
        .mount(&server)
        .await;

    let provider = build(&openai(&server.uri(), false), None).unwrap();
    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.parts, vec![Part::Text("All good.".to_owned())]);
    assert_eq!(response.stop, StopReason::MaxTokens);
    assert_eq!(
        response.usage.source,
        UsageSource::Estimated,
        "a response without usage is estimated, not counted as free"
    );

    let received = server.received_requests().await.unwrap();
    assert!(received[0].headers.get("authorization").is_none());
    let body: Value = serde_json::from_slice(&received[0].body).unwrap();
    assert_eq!(body["model"], "llama3");
    assert!(body.get("tools").is_none());
}

/// The body of every request `server` received, oldest first.
async fn bodies(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect()
}

fn body_of(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

fn tools_request(text: &str) -> domovoi_core::ports::LlmRequest {
    let mut req = ask(text);
    req.tools = vec![ToolSpec {
        name: "host_overview".to_owned(),
        description: "Summarise the host.".to_owned(),
        input_schema: json!({"type": "object", "properties": {}}),
    }];
    req
}

fn answer(content: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "choices": [{
            "message": {"role": "assistant", "content": content},
            "finish_reason": "stop"
        }]
    }))
}

/// A server that refuses `stream_options`: the adapter reports the capability once, stops
/// sending the field, and the next call works.
#[tokio::test]
async fn a_refused_stream_usage_capability_is_reported_and_dropped() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(|request: &Request| {
            if body_of(request).get("stream_options").is_some() {
                ResponseTemplate::new(400).set_body_string("unknown field: stream_options")
            } else {
                answer("All good.")
            }
        })
        .mount(&server)
        .await;

    let provider = build(&openai(&server.uri(), false), None).unwrap();
    let err = provider.complete(ask("Status?")).await.unwrap_err();
    assert!(
        matches!(
            &err,
            LlmError::CapabilityRejected {
                capability: LlmCapability::StreamUsage,
                ..
            }
        ),
        "{err:?}"
    );

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.parts, vec![Part::Text("All good.".to_owned())]);

    let bodies = bodies(&server).await;
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0]["stream_options"]["include_usage"], true);
    assert!(
        bodies[1].get("stream_options").is_none(),
        "the refused field is not sent again"
    );
    assert_eq!(
        bodies[1]["stream"], false,
        "a whole answer is requested instead, which carries usage"
    );
}

/// A server that refuses tools: the adapter reports it and `supports_tools` turns false, so
/// the caller builds the next request without tools.
#[tokio::test]
async fn a_refused_tool_capability_is_reported_and_kept_off() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(|request: &Request| {
            if body_of(request).get("tools").is_some() {
                ResponseTemplate::new(400).set_body_string("tools are not supported by this model")
            } else {
                answer("All good.")
            }
        })
        .mount(&server)
        .await;

    let provider = build(&openai(&server.uri(), false), None).unwrap();
    assert!(provider.supports_tools());
    let err = provider
        .complete(tools_request("Status?"))
        .await
        .unwrap_err();
    assert!(
        matches!(
            &err,
            LlmError::CapabilityRejected {
                capability: LlmCapability::Tools,
                ..
            }
        ),
        "{err:?}"
    );
    assert!(
        !provider.supports_tools(),
        "the refusal is remembered for later calls"
    );

    let response = provider.complete(tools_request("Status?")).await.unwrap();
    assert_eq!(response.parts, vec![Part::Text("All good.".to_owned())]);

    let bodies = bodies(&server).await;
    assert_eq!(bodies.len(), 2);
    assert!(bodies[0].get("tools").is_some());
    assert!(
        bodies[1].get("tools").is_none(),
        "a later request does not offer tools the server refused"
    );
}

/// A 400 about anything else stays an ordinary error and changes no capability. An invalid
/// model, a context overflow, a bad tool schema, bad parameters and a bad history are not
/// evidence that tools or streamed usage are unsupported.
#[tokio::test]
async fn unrelated_400_errors_do_not_drop_capabilities() {
    for detail in [
        "model gpt-nope does not exist",
        "this model's maximum context length is 8192 tokens",
        "tools[0].function.parameters is invalid",
        "temperature must be between 0 and 2",
        "messages[1] role is invalid",
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(400).set_body_string(detail))
            .mount(&server)
            .await;
        let provider = build(&openai(&server.uri(), false), None).unwrap();

        let err = provider
            .complete(tools_request("Status?"))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, LlmError::InvalidResponse(m) if m.contains("HTTP 400")),
            "{detail}: {err:?}"
        );
        assert!(provider.supports_tools(), "{detail}: tools stay available");

        let err = provider
            .complete(tools_request("Again?"))
            .await
            .unwrap_err();
        assert!(
            matches!(err, LlmError::InvalidResponse(_)),
            "{detail}: {err:?}"
        );
        let bodies = bodies(&server).await;
        assert!(
            bodies[1].get("stream_options").is_some(),
            "{detail}: streamed usage stays available"
        );
        assert!(
            bodies[1].get("tools").is_some(),
            "{detail}: tools stay in the request"
        );
    }
}

/// Two requests that both carried tools both report the refusal, even though the first one
/// already withdrew the capability from the shared state. A later request leaves the field
/// out and is not told again.
#[tokio::test]
async fn concurrent_capability_rejections_are_all_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(|request: &Request| {
            if body_of(request).get("tools").is_some() {
                ResponseTemplate::new(400).set_body_string("tools are not supported by this model")
            } else {
                answer("All good.")
            }
        })
        .mount(&server)
        .await;
    let provider = build(&openai(&server.uri(), false), None).unwrap();

    let (first, second) = tokio::join!(
        provider.complete(tools_request("First?")),
        provider.complete(tools_request("Second?")),
    );
    for (label, result) in [("first", first), ("second", second)] {
        assert!(
            matches!(
                &result,
                Err(LlmError::CapabilityRejected {
                    capability: LlmCapability::Tools,
                    ..
                })
            ),
            "{label}: {result:?}"
        );
    }
    assert!(!provider.supports_tools());

    let response = provider.complete(tools_request("Third?")).await.unwrap();
    assert_eq!(response.parts, vec![Part::Text("All good.".to_owned())]);

    let bodies = bodies(&server).await;
    assert_eq!(bodies.len(), 3);
    assert!(
        bodies[0].get("tools").is_some() && bodies[1].get("tools").is_some(),
        "both concurrent requests actually carried tools"
    );
    assert!(
        bodies[2].get("tools").is_none(),
        "a request built after the withdrawal stops offering tools"
    );
}

/// A streamed answer without usage totals is estimated and priced, never recorded as free.
#[tokio::test]
async fn a_stream_without_usage_is_estimated_and_priced() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            "data: {\"choices\":[{\"delta\":{\"content\":\"All good.\"},\"finish_reason\":\"stop\"}]}\n\n\
             data: [DONE]\n\n",
            "text/event-stream",
        ))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert!(
        response.usage.input_tokens > 0,
        "the prompt is estimated: {:?}",
        response.usage
    );
    assert!(response.usage.output_tokens > 0);
    assert!(
        response.usage.cost_micros.is_some_and(|cost| cost > 0),
        "the estimate is priced: {:?}",
        response.usage
    );
}

/// A whole answer without a usage object is estimated the same way.
#[tokio::test]
async fn a_whole_answer_without_usage_is_estimated_and_priced() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": {"role": "assistant", "content": "All good."},
                "finish_reason": "stop"
            }]
        })))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert!(response.usage.output_tokens > 0);
    assert!(response.usage.cost_micros.is_some_and(|cost| cost > 0));
}

/// Usage the provider reports is marked as reported and priced, not replaced by an estimate.
#[tokio::test]
async fn reported_usage_is_marked_and_priced() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": {"role": "assistant", "content": "All good."},
                "finish_reason": "stop"
            }],
            "usage": {"prompt_tokens": 100, "completion_tokens": 20}
        })))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.usage.source, UsageSource::Reported);
    assert_eq!(response.usage.input_tokens, 100);
    assert_eq!(response.usage.output_tokens, 20);
    assert_eq!(
        response.usage.cost_micros,
        Some(100 * 3 + 20 * 15),
        "a dollar per million tokens is one micro-dollar per token"
    );
}

const PRICE: Price = Price {
    input_per_mtok_usd: 3.0,
    output_per_mtok_usd: 15.0,
    cache_read_per_mtok_usd: None,
    cache_write_per_mtok_usd: None,
};

fn stream(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_owned(), "text/event-stream")
}

/// A reasoning model that streams only reasoning and reports no usage must still be
/// estimated, never recorded as free.
#[tokio::test]
async fn a_reasoning_only_stream_without_usage_is_estimated_and_priced() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(stream(
            "data: {\"choices\":[{\"delta\":{\"reasoning\":\"weighing the disk evidence\"},\"finish_reason\":null}]}\n\n\
             data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
             data: [DONE]\n\n",
        ))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert!(response.parts.is_empty(), "no visible answer was returned");
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert!(
        response.usage.output_tokens > 0,
        "the reasoning is output: {:?}",
        response.usage
    );
    assert!(response.usage.cost_micros.is_some_and(|cost| cost > 0));
}

/// A reasoning-only turn that ran out of room used its whole allowance; the estimate says so
/// even though the answer is empty.
#[tokio::test]
async fn a_reasoning_only_stream_at_the_allowance_estimates_the_allowance() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(stream(
            "data: {\"choices\":[{\"delta\":{\"reasoning\":\"thinking until the budget ends\"},\"finish_reason\":null}]}\n\n\
             data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\n\
             data: [DONE]\n\n",
        ))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();
    let mut req = ask("Status?");
    req.max_output_tokens = 2000;

    let response = provider.complete(req).await.unwrap();
    assert_eq!(response.stop, StopReason::MaxTokens);
    assert_eq!(response.usage.output_tokens, 2000);
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert!(response.usage.cost_micros.is_some_and(|cost| cost > 0));
}

/// Visible content and reasoning are both output, and both are counted when usage is missing.
#[tokio::test]
async fn content_and_reasoning_are_both_estimated() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(stream(&format!(
            "data: {{\"choices\":[{{\"delta\":{{\"reasoning\":\"{}\"}},\"finish_reason\":null}}]}}\n\n\
             data: {{\"choices\":[{{\"delta\":{{\"content\":\"All good.\"}},\"finish_reason\":\"stop\"}}]}}\n\n\
             data: [DONE]\n\n",
            "reason ".repeat(80)
        )))
        .mount(&server)
        .await;
    let provider = build(&openai(&server.uri(), false), None).unwrap();

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert!(
        response.usage.output_tokens >= 100,
        "350 characters of reasoning plus the answer: {:?}",
        response.usage
    );
    assert_eq!(response.usage.cost_micros, None, "no price, no known cost");
}

/// A reported total already includes reasoning tokens: it is used as reported, not added to
/// the reasoning text a second time.
#[tokio::test]
async fn reported_usage_wins_over_reasoning_content() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(stream(
            "data: {\"choices\":[{\"delta\":{\"reasoning\":\"a long stretch of thinking\"},\"finish_reason\":null}]}\n\n\
             data: {\"choices\":[{\"delta\":{\"content\":\"All good.\"},\"finish_reason\":null}]}\n\n\
             data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
             data: {\"choices\":[],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":20}}\n\n\
             data: [DONE]\n\n",
        ))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.usage.source, UsageSource::Reported);
    assert_eq!(response.usage.input_tokens, 100);
    assert_eq!(response.usage.output_tokens, 20, "not doubled by reasoning");
    assert_eq!(response.usage.cost_micros, Some(100 * 3 + 20 * 15));
}

/// The GLM-style case from the field: a long reasoning stream ending at the allowance with
/// no usage chunk. The estimate is the allowance, priced, not zero.
#[tokio::test]
async fn a_glm_style_reasoning_stream_is_not_recorded_as_free() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(stream(&format!(
            "data: {{\"choices\":[{{\"delta\":{{\"reasoning\":\"{}\"}},\"finish_reason\":null}}]}}\n\n\
             data: {{\"choices\":[{{\"delta\":{{\"reasoning\":null,\"content\":\"\"}},\"finish_reason\":\"length\"}}]}}\n\n\
             data: [DONE]\n\n",
            "step ".repeat(400)
        )))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();
    let mut req = ask("Triage this incident.");
    req.max_output_tokens = 2000;

    let response = provider.complete(req).await.unwrap();
    assert_eq!(response.stop, StopReason::MaxTokens);
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert_eq!(response.usage.output_tokens, 2000);
    assert!(
        response.usage.cost_micros.is_some_and(|cost| cost > 0),
        "a hidden reasoning budget is not free: {:?}",
        response.usage
    );
}

/// An empty answer with no usage is not free: the whole authorised allowance is charged as a
/// conservative bound, with the source still marked unknown.
#[tokio::test]
async fn an_empty_answer_without_usage_is_billed_conservatively() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": {"role": "assistant", "content": ""},
                "finish_reason": "stop"
            }]
        })))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let provider = build(&settings, None).unwrap();

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert!(response.parts.is_empty());
    assert_eq!(response.usage.source, UsageSource::Unknown);
    assert_eq!(
        response.usage.output_tokens, 512,
        "nothing countable, so the whole allowance is the conservative bound"
    );
    assert!(response.usage.input_tokens > 0);
    assert!(
        response.usage.cost_micros.is_some_and(|cost| cost > 0),
        "a billable request is not free: {:?}",
        response.usage
    );
}
/// A provider configured as explicitly free has a price — zero — so a monthly budget can
/// count it.
#[tokio::test]
async fn an_explicitly_free_provider_is_priced_at_zero() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": {"role": "assistant", "content": "All good."},
                "finish_reason": "stop"
            }],
            "usage": {"prompt_tokens": 100, "completion_tokens": 20}
        })))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(Price {
        input_per_mtok_usd: 0.0,
        output_per_mtok_usd: 0.0,
        cache_read_per_mtok_usd: None,
        cache_write_per_mtok_usd: None,
    });
    let provider = build(&settings, None).unwrap();
    assert!(provider.prices_usage());

    let response = provider.complete(ask("Status?")).await.unwrap();
    assert_eq!(response.usage.cost_micros, Some(0));
}

/// Without a price the adapter says so, instead of pretending turns are free.
#[tokio::test]
async fn an_unpriced_provider_reports_that_it_cannot_be_priced() {
    let provider = build(&openai("http://localhost:1", false), None).unwrap();
    assert!(!provider.prices_usage());
}

fn priced_openai(base: &str) -> domovoi_llm::ProviderSettings {
    let mut settings = openai(base, false);
    settings.price = Some(PRICE);
    settings
}

async fn whole_with_usage(usage: Value) -> domovoi_core::ports::LlmResponse {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": {"role": "assistant", "content": "All good."},
                "finish_reason": "stop"
            }],
            "usage": usage
        })))
        .mount(&server)
        .await;
    let provider = build(&priced_openai(&server.uri()), None).unwrap();
    provider.complete(ask("Status?")).await.unwrap()
}

/// Both fields present — including two explicit zeros — is a complete report.
#[tokio::test]
async fn complete_usage_with_zero_totals_is_reported() {
    let response = whole_with_usage(json!({"prompt_tokens": 0, "completion_tokens": 0})).await;
    assert_eq!(response.usage.source, UsageSource::Reported);
    assert_eq!(response.usage.input_tokens, 0);
    assert_eq!(response.usage.output_tokens, 0);
    assert_eq!(response.usage.cost_micros, Some(0), "known to be free");
}

/// Only the prompt total: keep it, estimate the output from the visible answer.
#[tokio::test]
async fn input_only_usage_estimates_the_output() {
    let response = whole_with_usage(json!({"prompt_tokens": 100})).await;
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert_eq!(
        response.usage.input_tokens, 100,
        "the reported input is kept"
    );
    assert!(
        response.usage.output_tokens > 0,
        "the output is estimated: {:?}",
        response.usage
    );
    assert_eq!(
        response.usage.cost_micros,
        Some(100 * 3 + u64::from(response.usage.output_tokens) * 15)
    );
}

/// Only the completion total: keep it, estimate the input from the request.
#[tokio::test]
async fn output_only_usage_estimates_the_input() {
    let response = whole_with_usage(json!({"completion_tokens": 20})).await;
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert_eq!(response.usage.output_tokens, 20);
    assert!(
        response.usage.input_tokens > 0,
        "the input is estimated: {:?}",
        response.usage
    );
    assert_eq!(
        response.usage.cost_micros,
        Some(u64::from(response.usage.input_tokens) * 3 + 20 * 15)
    );
}

/// An empty usage object is not a reported zero: both totals are estimated.
#[tokio::test]
async fn an_empty_usage_object_estimates_both_totals() {
    let response = whole_with_usage(json!({})).await;
    assert_eq!(response.usage.source, UsageSource::Estimated);
    assert!(response.usage.input_tokens > 0);
    assert!(response.usage.output_tokens > 0);
    assert!(response.usage.cost_micros.is_some_and(|cost| cost > 0));
}

/// A whole answer that ran out of room and reported no output total is charged the
/// authorised allowance.
#[tokio::test]
async fn a_whole_answer_at_the_allowance_without_usage_uses_the_allowance() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": {"role": "assistant", "content": "partial answer"},
                "finish_reason": "length"
            }]
        })))
        .mount(&server)
        .await;
    let provider = build(&priced_openai(&server.uri()), None).unwrap();
    let mut req = ask("Status?");
    req.max_output_tokens = 2000;

    let response = provider.complete(req).await.unwrap();
    assert_eq!(response.stop, StopReason::MaxTokens);
    assert_eq!(response.usage.output_tokens, 2000);
    assert_eq!(response.usage.source, UsageSource::Estimated);
}
