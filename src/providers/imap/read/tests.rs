use super::*;
use std::fmt::Write as _;
#[test]
fn octet_literals_do_not_create_responses_or_fetch_fields() {
    let raw = b"Subject: test\r\n\r\n* 8 FETCH (UID 999)\r\n\xc3\xa9";
    let data=[format!("* 1 FETCH (UID 42 FLAGS (\\Seen) INTERNALDATE \"11-Sep-2026 12:00:00 +0000\" RFC822.SIZE 100 BODY[] {{{}}}\r\n",raw.len()).as_bytes(),raw,b")\r\nO1 OK done\r\n"].concat();
    let boxes = parse_folders(b"* LIST (\\Inbox) \"/\" INBOX\r\n").unwrap();
    let parsed = parse_messages(&data, "INBOX", true, &boxes).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0]["id"], "42:INBOX");
    assert_eq!(parsed[0]["labelIds"], json!(["INBOX"]));
    assert_eq!(parsed[0]["payload"]["headers"][0]["value"], "test");
    assert_eq!(
        fetched_dates(&data)
            .unwrap()
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [42]
    );
}
#[test]
fn list_handles_literals_noselect_special_use_and_modified_utf7() {
    let boxes=parse_folders(b"* CAPABILITY IMAP4rev1 ID MOVE\r\n* LIST (\\Noselect) \"/\" Root\r\n* LIST (\\Sent) \"/\" {10}\r\nSent Items\r\n* LIST () NIL &ZeVnLIqe-\r\n").unwrap();
    assert_eq!(resolve(&boxes, "\\Sent").unwrap(), "Sent Items");
    assert_eq!(resolve(&boxes, "\\Trash"), Err("imap_folder_unavailable"));
    let value = folders_value(&boxes);
    assert_eq!(value["labels"].as_array().unwrap().len(), 2);
    assert_eq!(value["labels"][1]["name"], "日本語");
    assert_eq!(value["labels"][1]["id"], "&ZeVnLIqe-");
    assert_eq!(value["labels"][1]["rawName"], "&ZeVnLIqe-");
}
#[test]
fn date_pages_are_descending_unique_with_uid_tiebreaker() {
    let dates = BTreeMap::from([(4, 100), (7, 200), (99, 300)]);
    let result = page(&[7, 4, 7, 99], &dates, "INBOX", 1, 2, true);
    assert_eq!(result["ids"], json!(["7:INBOX", "4:INBOX"]));
    assert_eq!(result["nextPageToken"], "3");
    assert_eq!(result["estimate"], 4);
    let dates = fetched_dates(b"* 1 FETCH (UID 1 INTERNALDATE \" 1-Sep-2026 12:00:00 +0200\")\r\n* 2 FETCH (INTERNALDATE \"01-Sep-2026 10:00:00 +0000\" UID 2)\r\n* 3 FETCH (UID 3 INTERNALDATE \"invalid\")\r\n").unwrap();
    assert_eq!(
        page(&[1, 2, 3, 4], &dates, "INBOX", 0, 10, false)["ids"],
        json!(["2:INBOX", "1:INBOX", "4:INBOX", "3:INBOX"])
    );
    assert_eq!(
        query("folder:\"Sent Items\" UNSEEN").unwrap(),
        ("Sent Items".into(), "UNSEEN".into())
    );
    assert!(query("folder:INBOX ALL\r\nEXPUNGE").is_err());
    assert_eq!(
        search_uids(b"* SEARCH 10 7 10\r\nO1 OK done\r\n").unwrap(),
        [7, 10]
    );
}
#[test]
fn parser_bounds_nesting_and_truncated_literals() {
    assert!(nodes(&[b'('; 100]).is_err());
    assert!(nodes(b"* LIST () NIL {20}\r\nshort").is_err());
}
async fn greeting(w: &mut Wire) {
    write(w, b"* OK ready\r\n").await.unwrap();
    assert!(line(w).await.unwrap().starts_with(b"O1 LOGIN"));
    write(w, b"O1 OK login\r\n").await.unwrap();
    for _ in 0..2 {
        assert_eq!(line(w).await.unwrap(), b"O1 CAPABILITY\r\n");
        write(w, b"* CAPABILITY IMAP4rev1\r\nO1 OK caps\r\n")
            .await
            .unwrap();
    }
    assert_eq!(line(w).await.unwrap(), b"O1 LIST \"\" \"*\"\r\n");
    write(w, b"* LIST () \"/\" INBOX\r\nO1 OK folders\r\n")
        .await
        .unwrap();
}
async fn select(w: &mut Wire) {
    assert_eq!(line(w).await.unwrap(), b"O1 SELECT \"INBOX\"\r\n");
    write(w, b"O1 OK selected\r\n").await.unwrap();
}
fn params(port: u16) -> Value {
    json!({"settings":{"imapHost":"127.0.0.1","imapPort":port,"username":"synthetic","insecure":true,"testPlaintext":true},"credential":"synthetic:secret","oauth":false,"query":"folder:INBOX UNSEEN","limit":3,"progressive":true,"requestToken":"request-1"})
}
#[tokio::test]
async fn sparse_search_orders_by_date_before_paging_even_when_progressive() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut w: Wire = BufReader::new(Box::new(stream));
        greeting(&mut w).await;
        select(&mut w).await;
        for page_index in 0..2 {
            assert_eq!(line(&mut w).await.unwrap(), b"O1 UID FETCH 1:* (UID)\r\n");
            write(&mut w, b"* 1 FETCH (UID 7)\r\n* 2 FETCH (UID 1000)\r\n* 3 FETCH (UID 50000)\r\nO1 OK snapshot\r\n").await.unwrap();
            assert_eq!(
                line(&mut w).await.unwrap(),
                b"O1 UID FETCH 7:50000 (UID INTERNALDATE)\r\n"
            );
            write(&mut w,b"* 1 FETCH (UID 7 INTERNALDATE \"23-Sep-2026 12:00:00 +0000\")\r\n* 2 FETCH (UID 1000 INTERNALDATE \"22-Sep-2026 12:00:00 +0000\")\r\n* 3 FETCH (UID 50000 INTERNALDATE \"21-Sep-2026 12:00:00 +0000\")\r\nO1 OK snapshot\r\n").await.unwrap();
            assert_eq!(
                line(&mut w).await.unwrap(),
                b"O1 UID SEARCH UID 7:50000 UNSEEN\r\n"
            );
            write(&mut w, b"* SEARCH 7 1000 50000\r\nO1 OK found\r\n")
                .await
                .unwrap();
            if page_index == 0 {
                select(&mut w).await;
            }
        }
    });
    let mut p = params(port);
    p["limit"] = json!(2);
    let first = super::super::call("imap.list", &p).await.unwrap();
    assert_eq!(first["page"]["ids"], json!(["7:INBOX", "1000:INBOX"]));
    assert!(first["continuation"].is_null());
    p["pageToken"] = first["page"]["nextPageToken"].clone();
    let second = super::super::call("imap.list", &p).await.unwrap();
    assert_eq!(second["page"]["ids"], json!(["50000:INBOX"]));
    assert_eq!(second["page"]["nextPageToken"], "");
    peer.await.unwrap();
}
#[test]
fn unsolicited_flags_preserve_snapshot_dates() {
    let dates = fetched_dates(b"* 1 FETCH (UID 7 INTERNALDATE \"23-Sep-2026 12:00:00 +0000\")\r\n* 2 FETCH (UID 8 FLAGS ())\r\n* 2 FETCH (UID 8 INTERNALDATE \"22-Sep-2026 12:00:00 +0000\")\r\n* 1 FETCH (UID 7 FLAGS (\\Seen))\r\n").unwrap();
    assert_eq!(
        page(&[7, 8], &dates, "INBOX", 0, 1, false)["ids"],
        json!(["7:INBOX"])
    );
}

#[tokio::test]
async fn date_scan_fits_a_server_capping_each_argument_at_4096_bytes() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut w: Wire = BufReader::new(Box::new(stream));
        greeting(&mut w).await;
        // A sparse four-digit inbox: as a comma list its UIDs need ~9 KB.
        let inbox: Vec<u32> = (4..=2300).filter(|uid| uid % 7 != 0).collect();
        while let Ok(raw) = line(&mut w).await {
            let request = String::from_utf8(raw).unwrap();
            let request = request.trim_end();
            // Stalwart refuses any single argument longer than 4096 bytes.
            if request.split(' ').any(|arg| arg.len() > 4096) {
                write(
                    &mut w,
                    b"O1 BAD [PARSE] Argument exceeds maximum length of 4096 bytes.\r\n",
                )
                .await
                .unwrap();
                continue;
            }
            let mut response = String::new();
            if request == "O1 SELECT \"INBOX\"" {
                response.push_str("O1 OK selected\r\n");
            } else if let Some(fetch) = request.strip_prefix("O1 UID FETCH ") {
                let (set, fields) = fetch.split_once(' ').unwrap();
                let wanted = |uid: u32| {
                    set.split(',').any(|part| match part.split_once(':') {
                        Some((first, "*")) => uid >= first.parse().unwrap(),
                        Some((first, last)) => {
                            (first.parse().unwrap()..=last.parse().unwrap()).contains(&uid)
                        }
                        None => uid == part.parse::<u32>().unwrap(),
                    })
                };
                let dated = fields.contains("INTERNALDATE");
                for uid in inbox.iter().copied().filter(|uid| wanted(*uid)) {
                    let _ = if dated {
                        write!(
                            response,
                            "* {uid} FETCH (UID {uid} INTERNALDATE \"21-Sep-2026 12:00:00 +0000\")\r\n"
                        )
                    } else {
                        write!(response, "* {uid} FETCH (UID {uid})\r\n")
                    };
                }
                response.push_str("O1 OK fetched\r\n");
            } else {
                panic!("unexpected command: {request}");
            }
            write(&mut w, response.as_bytes()).await.unwrap();
        }
    });
    let mut p = params(port);
    p["query"] = json!("folder:INBOX");
    let page = super::super::call("imap.list", &p).await.unwrap();
    assert_eq!(
        page["page"]["ids"],
        json!(["2300:INBOX", "2299:INBOX", "2298:INBOX"])
    );
    peer.abort();
}

#[tokio::test]
async fn multi_window_dates_settle_before_paging_and_ignore_unsolicited_flags() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut w: Wire = BufReader::new(Box::new(stream));
        greeting(&mut w).await;
        let mut searches = 0;
        let mut batches = Vec::new();
        loop {
            let request = String::from_utf8(line(&mut w).await.unwrap()).unwrap();
            let mut response = String::new();
            if request == "O1 SELECT \"INBOX\"\r\n" {
                response.push_str("O1 OK selected\r\n");
            } else if let Some(fetch) = request.strip_prefix("O1 UID FETCH ") {
                let (set, fields) = fetch.split_once(' ').unwrap();
                let ids: Vec<u32> = if set == "1:*" {
                    (1..=4100).collect()
                } else {
                    let (first, last) = set.split_once(':').unwrap_or((set, set));
                    (first.parse().unwrap()..=last.parse().unwrap()).collect()
                };
                let dated = fields.contains("INTERNALDATE");
                if dated {
                    assert!(ids.len() <= 4096, "date response must be bounded");
                    batches.push(ids.len());
                }
                for uid in ids {
                    // Date order deliberately crosses the 4096-message boundary.
                    let day = match uid {
                        1 => 24,
                        4097 => 23,
                        2 => 22,
                        _ => 21,
                    };
                    let _ = if dated {
                        write!(
                            response,
                            "* {uid} FETCH (UID {uid} INTERNALDATE \"{day}-Sep-2026 12:00:00 +0000\")\r\n"
                        )
                    } else {
                        write!(response, "* {uid} FETCH (UID {uid})\r\n")
                    };
                }
                // Both within and outside the current batch: neither may erase
                // UID 1's date or add a post-snapshot arrival to the page.
                if dated {
                    response.push_str(
                        "* 1 FETCH (UID 1 FLAGS (\\Seen))\r\n* 4101 FETCH (UID 4101 FLAGS ())\r\n",
                    );
                }
                response.push_str("O1 OK fetched\r\n");
            } else if let Some(search) = request.strip_prefix("O1 UID SEARCH UID ") {
                let (range, _) = search.split_once(' ').unwrap();
                let (first, last) = range.split_once(':').unwrap();
                let first: u32 = first.parse().unwrap();
                let last: u32 = last.parse().unwrap();
                response.push_str("* SEARCH");
                for uid in first..=last.min(4100) {
                    let _ = write!(response, " {uid}");
                }
                response.push_str("\r\nO1 OK searched\r\n");
                searches += 1;
            } else {
                panic!("unexpected command: {request}");
            }
            write(&mut w, response.as_bytes()).await.unwrap();
            if searches == 4 {
                break;
            }
        }
        assert_eq!(batches, [4096, 4, 4096, 4]);
    });
    let mut p = params(port);
    p["limit"] = json!(2);
    // Also usable as a runtime regression on the old UID-only implementation:
    // it understands the same snapshot/search commands but chooses the wrong page.
    p["progressive"] = json!(false);
    let first = super::super::call("imap.list", &p).await.unwrap();
    assert_eq!(first["page"]["ids"], json!(["1:INBOX", "4097:INBOX"]));
    assert!(first["continuation"].is_null());
    p["pageToken"] = first["page"]["nextPageToken"].clone();
    let second = super::super::call("imap.list", &p).await.unwrap();
    assert_eq!(second["page"]["ids"], json!(["2:INBOX", "4100:INBOX"]));
    peer.await.unwrap();
}

#[tokio::test]
async fn native_metadata_fetch_and_mime_parse_stay_in_backend() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut w: Wire = BufReader::new(Box::new(stream));
        greeting(&mut w).await;
        select(&mut w).await;
        assert_eq!(line(&mut w).await.unwrap(),b"O1 UID FETCH 7,8 (UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER.FIELDS (FROM TO CC SUBJECT DATE MESSAGE-ID REPLY-TO LIST-UNSUBSCRIBE CONTENT-TYPE)])\r\n");
        for uid in [8, 7] {
            let raw = format!("From: Test <test@example.org>\r\nSubject: Message {uid}\r\n\r\n");
            write(&mut w,format!("* {uid} FETCH (UID {uid} FLAGS (\\Flagged) RFC822.SIZE 88 BODY[HEADER.FIELDS (FROM SUBJECT)] {{{}}}\r\n{raw})\r\n",raw.len()).as_bytes()).await.unwrap();
        }
        write(&mut w, b"O1 OK fetched\r\n").await.unwrap();
    });
    let mut p = params(port);
    p["ids"] = json!(["7:INBOX", "8:INBOX"]);
    let result = super::super::call("imap.messages", &p).await.unwrap();
    assert_eq!(result["messages"][0]["id"], "7:INBOX");
    assert_eq!(result["messages"][1]["id"], "8:INBOX");
    assert_eq!(
        result["messages"][0]["labelIds"],
        json!(["UNREAD", "STARRED", "INBOX"])
    );
    assert_eq!(
        result["messages"][0]["payload"]["headers"][1]["value"],
        "Message 7"
    );
    peer.await.unwrap();
}
#[test]
fn an_account_search_reads_real_folders_first_and_leaves_repeats_out() {
    let listed = |rows: &str| searched_folders(&parse_folders(rows.as_bytes()).unwrap());
    // Proton Bridge: archived mail has its folder, "All Mail" would only repeat (and hold the trash)
    assert_eq!(
        listed(
            "* LIST () \"/\" \"Labels/Work\"\r\n* LIST (\\All) \"/\" \"All Mail\"\r\n* LIST (\\Noselect) \"/\" Labels\r\n* LIST (\\Flagged) \"/\" Starred\r\n* LIST (\\Trash) \"/\" Trash\r\n* LIST (\\Junk) \"/\" Spam\r\n* LIST () \"/\" \"Folders/Jobs\"\r\n* LIST (\\Archive) \"/\" Archive\r\n* LIST () \"/\" INBOX\r\n"
        ),
        ["INBOX", "Archive", "Folders/Jobs", "Labels/Work"]
    );
    // Without an archive folder, archived mail is only in "All Mail"
    assert_eq!(
        listed(
            "* LIST (\\All) \"/\" \"All Mail\"\r\n* LIST () \"/\" INBOX\r\n* LIST () \"/\" Work\r\n"
        ),
        ["INBOX", "Work", "All Mail"]
    );
}
#[test]
fn a_message_filed_in_two_folders_is_found_once() {
    let scan = |rows: &[(u32, i64, u64)]| Scan {
        found: rows.iter().map(|r| r.0).collect(),
        dates: rows.iter().map(|r| (r.0, r.1)).collect(),
        keys: rows.iter().map(|r| (r.0, r.2)).collect(),
    };
    let scans = [
        // UIDs 1 and 2 look alike but are two messages of one folder
        (0, scan(&[(1, 100, 9), (2, 100, 9), (3, 300, 8)])),
        // 7 is the message 3 under a label; 8 looks like it at another date
        (3, scan(&[(7, 300, 8), (8, 200, 8)])),
    ];
    assert_eq!(
        newest_first(&scans),
        [(300, 0, 3), (200, 3, 8), (100, 0, 2), (100, 0, 1)]
    );
}
#[tokio::test]
async fn a_header_search_of_the_account_goes_through_every_folder() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let words = r#"SUBJECT "invoice""#;
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut w: Wire = BufReader::new(Box::new(stream));
        write(&mut w, b"* OK ready\r\n").await.unwrap();
        let mut folder = String::new();
        while let Ok(request) = line(&mut w).await {
            let request = String::from_utf8(request).unwrap();
            if request.is_empty() {
                break;
            }
            let day = if folder == "INBOX" { 10 } else { 20 };
            let answer = if request.starts_with("O1 CAPABILITY") {
                "* CAPABILITY IMAP4rev1\r\nO1 OK\r\n".to_owned()
            } else if request.starts_with("O1 LIST") {
                "* LIST () \"/\" INBOX\r\n* LIST () \"/\" Gone\r\n* LIST () \"/\" Work\r\n* LIST (\\Trash) \"/\" Trash\r\nO1 OK\r\n".to_owned()
            } else if let Some(name) = request.strip_prefix("O1 SELECT ") {
                name.trim().trim_matches('"').clone_into(&mut folder);
                assert_ne!(folder, "Trash");
                if folder == "Gone" {
                    "O1 NO no such folder\r\n".to_owned()
                } else {
                    "O1 OK selected\r\n".to_owned()
                }
            } else if request.contains("INTERNALDATE") {
                format!(
                    "* 1 FETCH (UID 5 INTERNALDATE \"{day}-Sep-2026 12:00:00 +0000\")\r\nO1 OK\r\n"
                )
            } else if request.starts_with("O1 UID FETCH") {
                "* 1 FETCH (UID 5)\r\nO1 OK\r\n".to_owned()
            } else if request.starts_with("O1 UID SEARCH") {
                assert!(request.contains(words), "{request}");
                "* SEARCH 5\r\nO1 OK\r\n".to_owned()
            } else {
                "O1 OK\r\n".to_owned()
            };
            write(&mut w, answer.as_bytes()).await.unwrap();
        }
    });
    let mut p = params(port);
    p["query"] = json!(format!("headers:{words}"));
    let result = super::super::call("imap.list", &p).await.unwrap();
    assert_eq!(result["page"]["ids"], json!(["5:Work", "5:INBOX"]));
    assert_eq!(result["page"]["estimate"], 2);
    peer.abort();
}
#[tokio::test]
async fn original_query_controls_are_rejected_before_connecting() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    for suffix in ["\r", "\n", "\r\n", "\0", "\t", "\x7f"] {
        for query in ["folder:INBOX UNSEEN", "search:TEXT \"1Password\""] {
            let mut p = params(port);
            p["query"] = json!(format!("{query}{suffix}"));
            assert_eq!(
                super::super::call("imap.list", &p).await,
                Err("invalid_params")
            );
        }
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(20), listener.accept())
            .await
            .is_err()
    );
}
/// A 10 000-message INBOX on a server that answers every command in three
/// seconds: nine replies, twenty-seven seconds, and nothing wrong with either
/// side. The call budget has to clear that, because what it exists to stop is a
/// call that never ends rather than one that is merely slow. Real seconds, on
/// purpose: the budget this replaces is a wall-clock 22 s, and there is no way
/// to spend more than that without spending it.
#[tokio::test]
async fn a_slow_server_that_answers_every_command_still_pages() {
    const SLOW: Duration = Duration::from_secs(3);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut w: Wire = BufReader::new(Box::new(stream));
        write(&mut w, b"* OK ready\r\n").await.unwrap();
        let mut replies = 0u32;
        loop {
            let request = String::from_utf8(line(&mut w).await.unwrap()).unwrap();
            replies += 1;
            // Well inside one command's budget, and well outside the call's
            // old one once the conversation has run its length.
            tokio::time::sleep(SLOW).await;
            let mut response = String::new();
            let last = if request.starts_with("O1 LOGIN") {
                response.push_str("O1 OK login\r\n");
                false
            } else if request.starts_with("O1 CAPABILITY") {
                response.push_str("* CAPABILITY IMAP4rev1\r\nO1 OK caps\r\n");
                false
            } else if request.starts_with("O1 LIST") {
                response.push_str("* LIST () \"/\" INBOX\r\nO1 OK folders\r\n");
                false
            } else if request == "O1 SELECT \"INBOX\"\r\n" {
                response.push_str("O1 OK selected\r\n");
                false
            } else if let Some(fetch) = request.strip_prefix("O1 UID FETCH ") {
                let (set, fields) = fetch.trim_end().split_once(' ').unwrap();
                let dated = fields.contains("INTERNALDATE");
                let ids: Vec<u32> = if set == "1:*" {
                    (1..=9000).collect()
                } else {
                    let (first, last) = set.split_once(':').unwrap_or((set, set));
                    (first.parse().unwrap()..=last.parse().unwrap()).collect()
                };
                for uid in &ids {
                    let _ = if dated {
                        write!(
                            response,
                            "* {uid} FETCH (UID {uid} INTERNALDATE \"21-Sep-2026 12:00:00 +0000\")\r\n"
                        )
                    } else {
                        write!(response, "* {uid} FETCH (UID {uid})\r\n")
                    };
                }
                response.push_str("O1 OK fetched\r\n");
                // The snapshot, then one date window per 4 096 UIDs.
                dated && ids.last() == Some(&9000)
            } else {
                panic!("unexpected command: {request}");
            };
            write(&mut w, response.as_bytes()).await.unwrap();
            if last {
                break;
            }
        }
        replies
    });
    let mut p = params(port);
    p["query"] = json!("folder:INBOX");
    p["limit"] = json!(3);
    let listed = super::super::call("imap.list", &p).await.unwrap();
    assert_eq!(
        listed["page"]["ids"],
        json!(["9000:INBOX", "8999:INBOX", "8998:INBOX"])
    );
    let replies = peer.await.unwrap();
    assert!(replies >= 9, "the conversation has to be the long one");
    assert!(
        SLOW * replies > Duration::from_secs(22),
        "the test only means something while the conversation outlasts the budget it replaced"
    );
}
/// The other half of the same budget: a server that takes a command and then
/// says nothing is a hang, and it has to end the call long before the whole
/// conversation's allowance would. Thirty real seconds, for the reason above.
#[tokio::test]
async fn a_command_that_is_never_answered_ends_the_call() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut w: Wire = BufReader::new(Box::new(stream));
        write(&mut w, b"* OK ready\r\n").await.unwrap();
        assert!(line(&mut w).await.unwrap().starts_with(b"O1 LOGIN"));
        tokio::time::sleep(Duration::from_secs(3600)).await;
    });
    assert_eq!(
        super::super::call("imap.list", &params(port)).await,
        Err("request_timed_out")
    );
    peer.abort();
}

#[test]
fn select_state_reads_validity_next_and_exists() {
    let data = b"* FLAGS (\\Seen)\r\n* 17319 EXISTS\r\n* 0 RECENT\r\n* OK [UIDVALIDITY 1700000000] ok\r\n* OK [UIDNEXT 20001] ok\r\nO1 OK [READ-WRITE] done\r\n";
    assert_eq!(
        super::select_state(data),
        Some((1_700_000_000, 20001, 17319))
    );
    // A server that leaves one out is never reused
    assert_eq!(
        super::select_state(b"* 3 EXISTS\r\n* OK [UIDNEXT 4] ok\r\n"),
        None
    );
    assert_eq!(
        super::select_state(b"* OK [UIDVALIDITY 1] ok\r\n* OK [UIDNEXT 4] ok\r\n"),
        None
    );
}
#[test]
fn a_kept_message_counts_only_while_its_folder_keeps_its_uidvalidity() {
    let kept = json!({"uidValidity": 7});
    assert!(same_folder(&kept, Some(7)));
    // The bridge was set up again: the UID is another message
    assert!(!same_folder(&kept, Some(8)));
    // Never listed, or kept by a version that did not write the number down
    assert!(!same_folder(&kept, None));
    assert!(!same_folder(&json!({}), Some(7)));
    assert!(!same_folder(&json!({}), None));
}

#[test]
fn a_message_over_sixteen_mib_can_be_read_back() {
    let raw = [
        b"Subject: large\r\n\r\n".as_slice(),
        &b"0123456789\r\n".repeat(17 * 1024 * 1024 / 12),
    ]
    .concat();
    let data = [
        format!(
            "* 1 FETCH (UID 42 RFC822.SIZE {0} BODY[] {{{0}}}\r\n",
            raw.len()
        )
        .as_bytes(),
        &raw,
        b")\r\nO1 OK done\r\n",
    ]
    .concat();
    let boxes = parse_folders(b"* LIST (\\Inbox) \"/\" INBOX\r\n").unwrap();
    let parsed = parse_messages(&data, "INBOX", true, &boxes).unwrap();
    assert_eq!(parsed[0]["id"], "42:INBOX");
}
