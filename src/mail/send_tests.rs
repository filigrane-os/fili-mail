use super::*;
use serde_json::{Value, json};

fn request() -> SendRequest {
    SendRequest {
        account: Account {
            id: "a@example.org".into(),
            provider: Provider::Gmail,
        },
        from: String::new(),
        to: vec!["one@example.org".into()],
        cc: vec![],
        bcc: vec![],
        subject: "Plan".into(),
        body: "Line one\nLine two\n".into(),
        html: String::new(),
        attachments: vec![],
        inline: Vec::new(),
        execute: false,
        send_id: None,
        draft_id: String::new(),
        in_reply_to: String::new(),
        references: String::new(),
    }
}

fn identities() -> Value {
    json!([
        {"email":"a@example.org","displayName":"Primary","isPrimary":true},
        {"email":"alias@example.org","displayName":"Alias","isDefault":true}
    ])
}

#[test]
fn preview_normalizes_repeated_recipients_and_default_identity_without_files() {
    let mut request = request();
    request.to = vec![
        " one@example.org, two@example.org ".into(),
        "ONE@example.org".into(),
    ];
    request.cc = vec!["two@example.org".into(), "three@example.org".into()];
    let prepared = send::prepare(&request, &identities()).unwrap();
    assert_eq!(
        prepared.preview(),
        json!({
            "dryRun":true,"executed":false,"accountId":"a@example.org",
            "from":"Alias <alias@example.org>","to":["one@example.org","two@example.org"],
            "cc":["three@example.org"],"bcc":[],"subject":"Plan","body":"Line one\nLine two\n",
            "attachments":[]
        })
    );
}

#[test]
fn invalid_headers_recipients_and_unapproved_sender_are_rejected() {
    for invalid in [
        "bad",
        "a@@example.org",
        "x@example.org\rBcc: victim@example.org",
        "x@example.org\n",
        "x@example.org\0",
        "x@example.org\r\n",
        "group: x@example.org;",
    ] {
        let mut request = request();
        request.to = vec![invalid.into()];
        assert!(
            send::prepare(&request, &identities()).is_err(),
            "{invalid:?}"
        );
    }
    for invalid in ["\r", "\n", "\r\n", "\0"] {
        let mut request = request();
        request.subject.push_str(invalid);
        assert!(send::prepare(&request, &identities()).is_err());
        request.subject = "Plan".into();
        request.from = format!("alias@example.org{invalid}");
        assert!(send::prepare(&request, &identities()).is_err());
    }
    let mut request = request();
    request.to.clear();
    assert!(send::prepare(&request, &identities()).is_err());
    request.bcc = vec!["private@example.org".into()];
    assert!(send::prepare(&request, &identities()).is_ok());
    request.from = "unapproved@example.org".into();
    assert!(send::prepare(&request, &identities()).is_err());
}

#[test]
fn encoded_header_words_cannot_change_the_previewed_envelope() {
    let mut request = request();
    request.to = vec!["=?UTF-8?B?eCIgPHZpY3RpbUBleGFtcGxlLm9yZz4sICJ5?= <one@example.org>".into()];
    assert!(send::prepare(&request, &identities()).is_err());
    request.to = vec!["one@example.org".into()];
    request.subject = "=?UTF-8?B?DQpCY2M6IHZpY3RpbUBleGFtcGxlLm9yZw==?=".into();
    assert!(send::prepare(&request, &identities()).is_err());
}

#[test]
fn preview_quotes_names_with_the_composers_rule() {
    let mut request = request();
    request.to = vec![
        "\"Dr. Jane\" <jane@example.org>, \"Team: eve@example.net;\" <dave@example.org>, Ann Lee <ann@example.org>"
            .into(),
    ];
    let preview = send::prepare(&request, &identities()).unwrap().preview();
    assert_eq!(
        preview["to"],
        json!([
            "\"Dr. Jane\" <jane@example.org>",
            "\"Team: eve@example.net;\" <dave@example.org>",
            "Ann Lee <ann@example.org>"
        ])
    );
}

#[test]
fn actual_composed_sender_and_recipients_must_match_the_authorized_plan() {
    let fields = json!({"from":"alias@example.org","to":"to@example.org","cc":"cc@example.org","bcc":"bcc@example.org"});
    let good = b"From: alias@example.org\r\nTo: to@example.org\r\nCc: cc@example.org\r\nBcc: bcc@example.org\r\n\r\nbody";
    assert!(send::verify_envelope(good, &fields).is_ok());
    for bad in [
        "From: victim@example.org\r\nTo: to@example.org\r\nCc: cc@example.org\r\nBcc: bcc@example.org\r\n\r\nbody",
        "From: alias@example.org\r\nFrom: victim@example.org\r\nTo: to@example.org\r\nCc: cc@example.org\r\nBcc: bcc@example.org\r\n\r\nbody",
        "From: alias@example.org\r\nTo: to@example.org, victim@example.org\r\nCc: cc@example.org\r\nBcc: bcc@example.org\r\n\r\nbody",
        "From: alias@example.org\r\nTo: to@example.org\r\nCc: cc@example.org\r\nBcc: bcc@example.org, victim@example.org\r\n\r\nbody",
    ] {
        assert!(send::verify_envelope(bad.as_bytes(), &fields).is_err());
    }
}

#[test]
fn every_provider_keeps_unicode_display_text_out_of_the_planned_envelope() {
    for provider in [
        Provider::Gmail,
        Provider::Imap,
        Provider::Outlook,
        Provider::Jmap,
        Provider::Hey,
    ] {
        for name in ["工 <victim@example.org>, Alias", "工, Lee"] {
            use base64::Engine;
            let mut request = request();
            request.account.provider = provider;
            request.to = vec![format!("\"{name}\" <to@example.org>")];
            request.cc = vec![format!("\"{name}\" <cc@example.org>")];
            request.bcc = vec![format!("\"{name}\" <bcc@example.org>")];
            let prepared = send::prepare(
                &request,
                &json!([{"email":"alias@example.org","displayName":name,"isDefault":true}]),
            )
            .unwrap();
            let payload = prepared.payload(0, "unicode").unwrap();
            let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(payload["raw"].as_str().unwrap())
                .unwrap();
            let (headers, _) = mailparse::parse_headers(&bytes).unwrap();
            assert_eq!(
                crate::message::envelope::sender(&headers)
                    .unwrap()
                    .as_deref(),
                Some("alias@example.org")
            );
            for (header, expected) in [
                ("To", "to@example.org"),
                ("Cc", "cc@example.org"),
                ("Bcc", "bcc@example.org"),
            ] {
                assert_eq!(
                    crate::message::envelope::addresses(&headers, header).unwrap(),
                    vec![expected]
                );
            }
        }
    }
}

#[test]
fn provider_decoded_mime_limits_accept_the_boundary_and_refuse_the_next_byte() {
    let imap = crate::message::MAX_IMAP_MESSAGE;
    assert!(send::validate_size(Provider::Imap, imap, imap * 4 / 3).is_ok());
    assert_eq!(
        send::validate_size(Provider::Imap, imap + 1, imap * 4 / 3 + 2),
        Err("message_too_large")
    );
    for provider in [Provider::Outlook, Provider::M365] {
        assert!(send::validate_size(provider, 16 * 1024 * 1024, 22_369_622).is_ok());
        assert_eq!(
            send::validate_size(provider, 16 * 1024 * 1024 + 1, 22_369_623),
            Err("message_too_large")
        );
    }
    assert!(send::validate_size(Provider::Gmail, 17 * 1024 * 1024, 23 * 1024 * 1024).is_ok());
    assert!(send::validate_size(Provider::Jmap, 18 * 1024 * 1024, 24 * 1024 * 1024).is_ok());
    assert!(send::validate_size(Provider::Jmap, 18 * 1024 * 1024, 24 * 1024 * 1024 + 1).is_err());
    assert!(send::validate_size(Provider::Hey, 16 * 1024 * 1024, 16 * 1024 * 1024 * 4 / 3).is_ok());
    assert!(
        send::validate_size(
            Provider::Hey,
            16 * 1024 * 1024,
            16 * 1024 * 1024 * 4 / 3 + 1
        )
        .is_err()
    );
}

#[tokio::test]
async fn thirteen_mib_body_fails_outlook_preview_before_enqueue() {
    if tests::isolated() {
        return;
    }
    let fixture = tests::account_fixture(
        json!({"version":1,"activeId":"outlook:a@example.org","accounts":[{"provider":"outlook","email":"a@example.org"}]}),
    );
    let before = tests::fixture_tree(&fixture.root);
    let session = crate::backend::Session::default();
    let mut params = json!({"body":"x".repeat(13*1024*1024),"to":["to@example.org"]});
    params["account"] = json!("outlook:a@example.org");
    for execute in [false, true] {
        params["execute"] = json!(execute);
        assert!(
            matches!(
                session.dispatch("mail.send", &params).await,
                Err("message_too_large")
            ),
            "oversized MIME was accepted (execute={execute})"
        );
        assert_eq!(tests::fixture_tree(&fixture.root), before);
    }
}

#[test]
fn attachment_bytes_are_pinned_and_preview_never_changes_the_fixture() {
    use base64::Engine;
    if tests::isolated() {
        return;
    }
    let fixture = tests::account_fixture(
        json!({"version":1,"activeId":"a@example.org","accounts":[{"email":"a@example.org"}]}),
    );
    let path = fixture.root.join("brief.txt");
    std::fs::write(&path, "hello").unwrap();
    let mut request = request();
    request.attachments.push(AttachmentInput {
        path: path.clone(),
        name: "brief.txt".into(),
        size: 5,
    });
    let before = tests::fixture_tree(&fixture.root);
    let prepared = send::prepare(&request, &identities()).unwrap();
    assert_eq!(
        prepared.preview()["attachments"],
        json!([{"name":"brief.txt","size":5}])
    );
    let payload = prepared.payload(1_000, "test").unwrap();
    assert_eq!(tests::fixture_tree(&fixture.root), before);
    std::fs::rename(&path, fixture.root.join("original")).unwrap();
    std::fs::write(&path, "replacement secret").unwrap();
    assert_eq!(prepared.payload(1_000, "test").unwrap(), payload);
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload["raw"].as_str().unwrap())
        .unwrap();
    let parsed = mailparse::parse_mail(&bytes).unwrap();
    assert_eq!(parsed.subparts[1].get_body_raw().unwrap(), b"hello");
    assert!(payload.get("attachments").is_none());
}

#[cfg(unix)]
#[test]
fn attachment_paths_types_metadata_counts_and_sizes_are_validated_before_read() {
    if tests::isolated() {
        return;
    }
    let fixture = tests::account_fixture(
        json!({"version":1,"activeId":"a@example.org","accounts":[{"email":"a@example.org"}]}),
    );
    let path = fixture.root.join("file");
    std::fs::write(&path, "hello").unwrap();
    let link = fixture.root.join("link");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let ancestor = fixture.root.join("ancestor");
    std::os::unix::fs::symlink(&fixture.root, &ancestor).unwrap();
    let fifo = fixture.root.join("fifo");
    let name = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    // SAFETY: a NUL-terminated path that outlives the call
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    let mut request = request();
    for invalid in [
        std::path::PathBuf::from("relative"),
        link,
        ancestor.join("file"),
        fifo,
        fixture.root.clone(),
        fixture.root.join("../outside"),
        fixture.root.join("file\n"),
    ] {
        request.attachments = vec![AttachmentInput {
            path: invalid,
            name: "file".into(),
            size: 5,
        }];
        assert!(send::prepare(&request, &identities()).is_err());
    }
    for (name, size) in [("../file", 5), ("file\0", 5), ("file\n", 5), ("file", 6)] {
        request.attachments = vec![AttachmentInput {
            path: path.clone(),
            name: name.into(),
            size,
        }];
        assert!(send::prepare(&request, &identities()).is_err());
    }
    request.attachments = (0..33)
        .map(|_| AttachmentInput {
            path: path.clone(),
            name: "file".into(),
            size: 5,
        })
        .collect();
    assert!(send::prepare(&request, &identities()).is_err());
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(20 * 1024 * 1024 + 1)
        .unwrap();
    request.attachments = vec![AttachmentInput {
        path: path.clone(),
        name: "file".into(),
        size: 20 * 1024 * 1024 + 1,
    }];
    assert!(send::prepare(&request, &identities()).is_err());
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(11 * 1024 * 1024)
        .unwrap();
    request.attachments = (0..2)
        .map(|_| AttachmentInput {
            path: path.clone(),
            name: "file".into(),
            size: 11 * 1024 * 1024,
        })
        .collect();
    assert!(send::prepare(&request, &identities()).is_err());
}

#[test]
fn unicode_names_quotes_backslashes_and_rtl_body_survive_composition() {
    use base64::Engine;
    let mut request = request();
    request.from = "alias@example.org".into();
    request.to = vec!["\"Lee, \\\"J\\\" \\\\ 工\" <one@example.org>".into()];
    request.subject = "خطة \\\"".into();
    request.body = "مرحبا\nSecond line\n".into();
    let prepared = send::prepare(&request, &identities()).unwrap();
    let payload = prepared.payload(1_000, "test").unwrap();
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload["raw"].as_str().unwrap())
        .unwrap();
    let parsed = mailparse::parse_mail(&bytes).unwrap();
    assert_eq!(parsed.ctype.mimetype, "multipart/alternative");
    assert_eq!(parsed.subparts[0].get_body().unwrap(), request.body);
    assert!(
        parsed.subparts[1]
            .get_body()
            .unwrap()
            .contains("dir=\"rtl\"")
    );
}

#[test]
fn body_and_combined_wire_limits_are_enforced() {
    let mut request = request();
    request.body = "\0".into();
    assert!(send::prepare(&request, &identities()).is_err());
    request.body = "x".repeat(16 * 1024 * 1024 + 1);
    assert!(send::prepare(&request, &identities()).is_err());
}

#[test]
fn combined_mime_limit_is_checked_even_when_body_and_attachments_each_fit() {
    if tests::isolated() {
        return;
    }
    let fixture = tests::account_fixture(
        json!({"version":1,"activeId":"a@example.org","accounts":[{"email":"a@example.org"}]}),
    );
    let path = fixture.root.join("large.bin");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(10 * 1024 * 1024)
        .unwrap();
    let mut request = request();
    request.body = "x".repeat(16 * 1024 * 1024);
    request.attachments = vec![AttachmentInput {
        path,
        name: "large.bin".into(),
        size: 10 * 1024 * 1024,
    }];
    let prepared = send::prepare(&request, &identities()).unwrap();
    assert_eq!(prepared.payload(0, "preview"), Err("message_too_large"));
}

#[tokio::test]
async fn public_rpc_preview_uses_configured_imap_identity_without_writes() {
    if tests::isolated() {
        return;
    }
    let fixture = tests::account_fixture(
        json!({"version":1,"activeId":"imap:a@example.org","accounts":[{"provider":"imap","email":"a@example.org","imap":{"username":"a@example.org","aliases":[{"email":"alias@example.org","displayName":"Alias","isDefault":true}]}}]}),
    );
    let before = tests::fixture_tree(&fixture.root);
    let session = crate::backend::Session::default();
    let result = session.dispatch("mail.send", &json!({"to":["one@example.org"],"subject":"Plan","body":"Line one\nLine two\n","sendId":"explicit"})).await.unwrap();
    assert_eq!(result["from"], "Alias <alias@example.org>");
    assert_eq!(result["accountId"], "imap:a@example.org");
    assert_eq!(result["dryRun"], true);
    assert_eq!(tests::fixture_tree(&fixture.root), before);
    for id in [json!(""), json!("trailing\n"), json!(42)] {
        assert!(
            session
                .dispatch("mail.send", &json!({"to":["one@example.org"],"sendId":id}))
                .await
                .is_err()
        );
    }
    assert_eq!(tests::fixture_tree(&fixture.root), before);
}

#[cfg(unix)]
#[tokio::test]
async fn hey_delivery_uses_the_validated_bytes_and_keeps_the_body_off_argv() {
    use std::os::unix::fs::PermissionsExt;
    if tests::isolated() {
        return;
    }
    let fixture = tests::account_fixture(
        json!({"version":1,"activeId":"hey:a@example.org","accounts":[{"provider":"hey","email":"a@example.org"}]}),
    );
    let program = fixture.root.join("hey");
    std::fs::write(&program, r"#!/usr/bin/python3
import json, os, sys
if sys.argv[1:] == ['accounts', 'list', '--json']:
    print(json.dumps({'ok': True, 'data': [{'id':'one','email':'a@example.org'}]}))
elif sys.argv[1] == 'compose':
    files = [sys.argv[i+1] for i, value in enumerate(sys.argv) if value == '--attach']
    report = {'argv':sys.argv[1:], 'body':sys.stdin.read(), 'files': [open(p).read() for p in files], 'paths':files}
    with open(os.environ['OMAMAIL_SEND_TEST_REPORT'], 'w') as f: json.dump(report,f)
    print(json.dumps({'ok':True}))
else:
    sys.exit(9)
").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    let report = fixture.root.join("report.json");
    // SAFETY: the test runs alone in its own single-threaded process (`isolated`) or holds the ENVIRONMENT lock, so nothing reads the environment meanwhile
    unsafe {
        std::env::set_var("PATH", &fixture.root);
        std::env::set_var("OMAMAIL_SEND_TEST_REPORT", &report);
    }
    let path = fixture.root.join("original.txt");
    std::fs::write(&path, "validated attachment").unwrap();
    let mut request = request();
    request.account = Account {
        id: "hey:a@example.org".into(),
        provider: Provider::Hey,
    };
    request.body = "private body\nمتن\n".into();
    request.attachments = vec![AttachmentInput {
        path: path.clone(),
        name: "original.txt".into(),
        size: 20,
    }];
    let prepared = send::prepare(&request, &json!([{"email":"a@example.org"}])).unwrap();
    let payload = prepared.payload(1_000, "delivery").unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, "REPLACEMENT SECRET").unwrap();
    let result = crate::outbox::delivery::send(
        &json!({"accountId":"hey:a@example.org","provider":"hey","payload":payload}),
        &crate::providers::gmail::Session::default(),
        &crate::providers::jmap::Session::default(),
    )
    .await
    .unwrap();
    assert_eq!(result, json!({"ok":true}));
    let recorded: Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    assert_eq!(recorded["body"], request.body);
    assert_eq!(recorded["files"], json!(["validated attachment"]));
    assert!(!recorded["argv"].to_string().contains("private body"));
    assert!(!recorded.to_string().contains("REPLACEMENT SECRET"));
    for path in recorded["paths"].as_array().unwrap() {
        assert!(!std::path::Path::new(path.as_str().unwrap()).exists());
    }
}

#[test]
fn a_reply_carries_its_threading_headers_into_the_message() {
    let mut reply = request();
    reply.in_reply_to = "<b@example.org>".into();
    reply.references = "<a@example.org> <b@example.org>".into();
    let prepared = send::prepare(&reply, &identities()).unwrap();
    let raw = crate::message::compose::build(&prepared.fields).unwrap();
    let bytes = base64::Engine::decode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        raw["raw"].as_str().unwrap(),
    )
    .unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("In-Reply-To: <b@example.org>"), "{text}");
    assert!(
        text.contains("References: <a@example.org> <b@example.org>"),
        "{text}"
    );
}

#[test]
fn a_server_draft_needs_no_recipient_and_a_sent_message_names_the_draft_it_replaces() {
    let mut request = request();
    request.to = vec!["half-typed".into()];
    assert!(send::prepare(&request, &identities()).is_err());
    let draft = send::prepare_as(&request, &identities(), true).unwrap();
    assert!(draft.draft_raw("key", 0).is_ok());

    request.to = vec!["one@example.org".into()];
    request.draft_id = "message-id".into();
    let sent = send::prepare(&request, &identities()).unwrap();
    assert_eq!(sent.payload(0, "seed").unwrap()["draftId"], "message-id");
}

#[test]
fn pictures_of_the_text_go_out_under_their_content_id() {
    use base64::Engine;
    use mailparse::MailHeaderMap;
    if tests::isolated() {
        return;
    }
    let fixture = tests::account_fixture(
        json!({"version":1,"activeId":"a@example.org","accounts":[{"email":"a@example.org"}]}),
    );
    let picture = fixture.root.join("plan.png");
    std::fs::write(&picture, "pixels").unwrap();
    let file = |path: &std::path::Path, name: &str| AttachmentInput {
        path: path.to_path_buf(),
        name: name.into(),
        size: 6,
    };
    let mut request = request();
    request.html = "<p>See <img src=\"cid:image1@filigrane\"></p>".into();
    request.inline = vec![("image1@filigrane".into(), file(&picture, "plan.png"))];
    for attached in [false, true] {
        if attached {
            request.attachments = vec![file(&picture, "copy.png")];
        }
        let payload = send::prepare(&request, &identities())
            .unwrap()
            .payload(0, "test")
            .unwrap();
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(payload["raw"].as_str().unwrap())
            .unwrap();
        let mail = mailparse::parse_mail(&bytes).unwrap();
        let related = if attached { &mail.subparts[0] } else { &mail };
        assert_eq!(related.ctype.mimetype, "multipart/related");
        assert_eq!(related.subparts.len(), 2);
        let text = &related.subparts[0];
        assert_eq!(text.ctype.mimetype, "multipart/alternative");
        assert_eq!(text.subparts.len(), 2);
        assert!(text.subparts[1].get_body().unwrap().contains("cid:image1"));
        let image = &related.subparts[1];
        assert_eq!(image.ctype.mimetype, "image/png");
        assert_eq!(
            image.headers.get_first_value("Content-ID").unwrap(),
            "<image1@filigrane>"
        );
        assert_eq!(image.get_body_raw().unwrap(), b"pixels");
    }
    // The reader gives no type to a file that is not a picture, nor a header to a name
    request.attachments.clear();
    request.inline = vec![("image1@filigrane".into(), file(&picture, "plan.svg"))];
    assert!(send::prepare(&request, &identities()).is_err());
    for cid in ["", "a b", "a>\r\nBcc: x", "é"] {
        request.inline = vec![(cid.into(), file(&picture, "plan.png"))];
        assert!(send::prepare(&request, &identities()).is_err(), "{cid:?}");
    }
}
