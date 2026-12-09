use assert_cmd::Command;
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn mock_session(server: &MockServer) -> Value {
    json!({
        "capabilities": {
            "urn:ietf:params:jmap:core": {
                "maxSizeUpload": 1000000,
                "maxConcurrentUpload": 4,
                "maxSizeRequest": 1000000,
                "maxConcurrentRequests": 4,
                "maxCallsInRequest": 16,
                "maxObjectsInGet": 256,
                "maxObjectsInSet": 256,
                "collationAlgorithms": ["i;unicode-casemap"]
            },
            "urn:ietf:params:jmap:mail": {},
            "urn:ietf:params:jmap:submission": {}
        },
        "accounts": {
            "A": {
                "name": "mock",
                "isPersonal": true,
                "isReadOnly": false,
                "accountCapabilities": {
                    "urn:ietf:params:jmap:mail": {},
                    "urn:ietf:params:jmap:core": {},
                    "urn:ietf:params:jmap:submission": {}
                }
            }
        },
        "primaryAccounts": {
            "urn:ietf:params:jmap:mail": "A",
            "urn:ietf:params:jmap:core": "A",
            "urn:ietf:params:jmap:submission": "A"
        },
        "username": "me",
        "apiUrl": format!("{}/jmap", server.uri()),
        "downloadUrl": format!("{}/download/{{accountId}}/{{blobId}}/{{name}}?type={{type}}", server.uri()),
        "uploadUrl": format!("{}/upload/{{accountId}}", server.uri()),
        "eventSourceUrl": format!("{}/events", server.uri()),
        "state": "s"
    })
}

/// Mounts session, Drafts mailbox and identities. The wildcard identity is listed first on
/// purpose: Fastmail may return it before concrete identities.
async fn mount_base(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/.well-known/jmap"))
        .respond_with(ResponseTemplate::new(200).set_body_json(mock_session(server)))
        .mount(server)
        .await;

    Mock::given(method("POST"))
        .and(path("/jmap"))
        .and(body_string_contains("Mailbox/get"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sessionState": "s",
            "methodResponses": [
                ["Mailbox/get", {
                    "accountId": "A",
                    "state": "s",
                    "list": [{"id": "mb1", "name": "Drafts", "role": "drafts"}],
                    "notFound": []
                }, "m0"]
            ]
        })))
        .mount(server)
        .await;

    Mock::given(method("POST"))
        .and(path("/jmap"))
        .and(body_string_contains("Identity/get"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sessionState": "s",
            "methodResponses": [
                ["Identity/get", {
                    "accountId": "A",
                    "state": "s",
                    "list": [
                        {"id": "iw", "name": "Example", "email": "*@example.com"},
                        {"id": "i1", "name": "Me", "email": "me@example.com"}
                    ],
                    "notFound": []
                }, "i0"]
            ]
        })))
        .mount(server)
        .await;
}

async fn mount_original(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/jmap"))
        .and(body_string_contains("Email/get"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sessionState": "s",
            "methodResponses": [
                ["Email/get", {
                    "accountId": "A",
                    "state": "s",
                    "list": [{
                        "id": "orig1",
                        "threadId": "t1",
                        "messageId": ["orig@example.org"],
                        "references": ["r0@example.org"],
                        "subject": "Feedback",
                        "from": [{"name": "Alice", "email": "alice@example.org"}],
                        "to": [{"name": null, "email": "support@example.com"}]
                    }],
                    "notFound": []
                }, "g0"]
            ]
        })))
        .mount(server)
        .await;
}

/// Any write (draft creation, submission, upload) is a failure for dry-run / rejected calls.
async fn forbid_writes(server: &MockServer) {
    for needle in ["Email/set", "EmailSubmission/set", "Mailbox/set"] {
        Mock::given(method("POST"))
            .and(path("/jmap"))
            .and(body_string_contains(needle))
            .respond_with(ResponseTemplate::new(500))
            .expect(0)
            .named(needle)
            .mount(server)
            .await;
    }
    Mock::given(method("POST"))
        .and(path("/upload/A"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .named("upload")
        .mount(server)
        .await;
}

fn run(server: &MockServer, args: &[&str]) -> (bool, Value) {
    let output = Command::new(assert_cmd::cargo::cargo_bin!("xin"))
        .env("XIN_BASE_URL", server.uri())
        .env("XIN_TOKEN", "test-token")
        .args(args)
        .output()
        .expect("run");
    let v: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "invalid json ({e}). stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output.status.success(), v)
}

fn method_args<'a>(body: &'a Value, name: &str) -> Option<&'a Value> {
    body.get("methodCalls")?
        .as_array()?
        .iter()
        .find(|c| c.get(0).and_then(|m| m.as_str()) == Some(name))
        .and_then(|c| c.get(1))
}

fn json_body(req: &Request) -> Option<Value> {
    serde_json::from_slice(&req.body).ok()
}

#[tokio::test]
async fn reply_with_address_under_wildcard_identity_sends_from_that_address() {
    let server = MockServer::start().await;
    mount_base(&server).await;
    mount_original(&server).await;

    Mock::given(method("POST"))
        .and(path("/jmap"))
        .and(|req: &Request| {
            let Some(body) = json_body(req) else {
                return false;
            };
            let Some(create) = method_args(&body, "Email/set")
                .and_then(|a| a.get("create"))
                .and_then(|c| c.as_object())
            else {
                return false;
            };
            create.values().next().and_then(|e| e.get("from"))
                == Some(&json!([{"name": "Example", "email": "support@Example.COM"}]))
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sessionState": "s",
            "methodResponses": [
                ["Email/set", {
                    "accountId": "A", "oldState": "s", "newState": "s",
                    "created": {"c0": {"id": "m1", "threadId": "t1"}}
                }, "e0"]
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/jmap"))
        .and(|req: &Request| {
            let Some(body) = json_body(req) else {
                return false;
            };
            method_args(&body, "EmailSubmission/set")
                .and_then(|a| a.get("create"))
                .and_then(|c| c.as_object())
                .and_then(|c| c.values().next())
                .and_then(|s| s.get("identityId"))
                == Some(&json!("iw"))
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sessionState": "s",
            "methodResponses": [
                ["EmailSubmission/set", {
                    "accountId": "A", "oldState": "s", "newState": "s",
                    "created": {"c0": {"id": "s1", "emailId": "m1"}}
                }, "s0"]
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let (ok, v) = run(
        &server,
        &[
            "reply",
            "orig1",
            "--text",
            "Thanks",
            "--identity",
            "support@Example.COM",
        ],
    );
    assert!(ok, "{v}");
    assert_eq!(v["data"]["dryRun"], json!(false));
}

#[tokio::test]
async fn wildcard_identity_itself_is_rejected_before_any_side_effects() {
    for selector in ["*@example.com", "iw"] {
        let server = MockServer::start().await;
        mount_base(&server).await;
        mount_original(&server).await;
        forbid_writes(&server).await;

        let (ok, v) = run(
            &server,
            &["reply", "orig1", "--text", "Thanks", "--identity", selector],
        );
        assert!(!ok, "{v}");
        assert_eq!(v["error"]["kind"], json!("xinUsageError"));
        let msg = v["error"]["message"].as_str().unwrap_or("");
        assert!(msg.contains("wildcard identity"), "message={msg}");
        assert!(msg.contains("name@example.com"), "message={msg}");
    }
}

#[tokio::test]
async fn address_outside_wildcard_domain_is_unknown() {
    let server = MockServer::start().await;
    mount_base(&server).await;
    forbid_writes(&server).await;

    let (ok, v) = run(
        &server,
        &[
            "--dry-run",
            "send",
            "--to",
            "bob@example.org",
            "--subject",
            "Hi",
            "--text",
            "Hello",
            "--identity",
            "support@other.example.com",
        ],
    );
    assert!(!ok, "{v}");
    let msg = v["error"]["message"].as_str().unwrap_or("");
    assert!(msg.contains("unknown identity"), "message={msg}");
}

#[tokio::test]
async fn reply_dry_run_reports_the_message_and_does_not_send() {
    let server = MockServer::start().await;
    mount_base(&server).await;
    mount_original(&server).await;
    forbid_writes(&server).await;

    let (ok, v) = run(
        &server,
        &[
            "reply",
            "orig1",
            "--text",
            "Thanks",
            "--identity",
            "support@example.com",
            "--dry-run",
        ],
    );
    assert!(ok, "{v}");
    let data = &v["data"];
    assert_eq!(data["dryRun"], json!(true));
    assert_eq!(data["identityId"], json!("iw"));
    assert_eq!(data["email"]["from"]["email"], json!("support@example.com"));
    assert_eq!(data["email"]["to"], json!(["alice@example.org"]));
    assert_eq!(data["email"]["subject"], json!("Re: Feedback"));
    assert_eq!(data["email"]["text"], json!("Thanks"));
    assert_eq!(data["email"]["inReplyTo"], json!(["orig@example.org"]));
    assert_eq!(
        data["email"]["references"],
        json!(["r0@example.org", "orig@example.org"])
    );
}

#[tokio::test]
async fn send_dry_run_defaults_to_first_concrete_identity_and_does_not_upload() {
    let server = MockServer::start().await;
    mount_base(&server).await;
    forbid_writes(&server).await;

    let dir = tempfile::tempdir().expect("tempdir");
    let attachment = dir.path().join("note.txt");
    std::fs::write(&attachment, b"hello").expect("write attachment");
    let attachment = attachment.to_str().expect("utf8 path");

    let (ok, v) = run(
        &server,
        &[
            "--dry-run",
            "send",
            "--to",
            "bob@example.org",
            "--subject",
            "Hi",
            "--text",
            "Hello",
            "--attach",
            attachment,
        ],
    );
    assert!(ok, "{v}");
    let data = &v["data"];
    assert_eq!(data["dryRun"], json!(true));
    assert_eq!(data["identityId"], json!("i1"));
    assert_eq!(data["email"]["from"]["email"], json!("me@example.com"));
    assert_eq!(data["attachments"][0]["name"], json!("note.txt"));
    assert_eq!(data["attachments"][0]["type"], json!("text/plain"));
    assert_eq!(data["attachments"][0]["size"], json!(5));
}

#[tokio::test]
async fn drafts_send_dry_run_does_not_submit() {
    let server = MockServer::start().await;
    mount_base(&server).await;
    forbid_writes(&server).await;

    Mock::given(method("POST"))
        .and(path("/jmap"))
        .and(body_string_contains("Email/get"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sessionState": "s",
            "methodResponses": [
                ["Email/get", {
                    "accountId": "A",
                    "state": "s",
                    "list": [{
                        "id": "d1",
                        "threadId": "t9",
                        "subject": "Draft",
                        "from": [{"name": "Me", "email": "me@example.com"}],
                        "to": [{"name": null, "email": "bob@example.org"}]
                    }],
                    "notFound": []
                }, "g0"]
            ]
        })))
        .mount(&server)
        .await;

    let (ok, v) = run(&server, &["--dry-run", "drafts", "send", "d1"]);
    assert!(ok, "{v}");
    let data = &v["data"];
    assert_eq!(data["dryRun"], json!(true));
    assert_eq!(data["identityId"], json!("i1"));
    assert_eq!(data["draft"]["to"], json!(["bob@example.org"]));
    assert_eq!(data["draft"]["threadId"], json!("t9"));
}

#[tokio::test]
async fn dry_run_is_refused_by_commands_that_do_not_support_it() {
    let server = MockServer::start().await;
    mount_base(&server).await;
    forbid_writes(&server).await;

    let (ok, v) = run(&server, &["--dry-run", "labels", "create", "Receipts"]);
    assert!(!ok, "{v}");
    assert_eq!(v["command"], json!("labels.create"));
    assert_eq!(v["error"]["kind"], json!("xinUsageError"));
    let msg = v["error"]["message"].as_str().unwrap_or("");
    assert!(msg.contains("--dry-run is not supported"), "message={msg}");
}
