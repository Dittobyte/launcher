// SPDX-License-Identifier: GPL-3.0-or-later
//! The way of a report to GitHub, against a stand-in for its API on 127.0.0.1.

use super::*;
use crate::report::tests::{item, noise};
use crate::report::{pack, Ask};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

type Seen = Arc<Mutex<Vec<(String, serde_json::Value)>>>;

/// Answers one request after another with `answers` (status, extra header), then with 201. Issues get number 41, 42, ...
fn github(answers: &[(u16, &str)]) -> (Target, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let api = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Default::default();
    let (log, mut answers) = (seen.clone(), answers.iter().map(|(c, h)| (*c, h.to_string())).collect::<Vec<_>>().into_iter());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut r = BufReader::new(stream.unwrap());
            let (mut head, mut len) = (String::new(), 0);
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
                head.push_str(&line);
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            assert!(head.contains("Authorization: Bearer secret-token"), "{head}");
            let path = head.split(' ').nth(1).unwrap().to_string();
            let (code, header) = answers.next().unwrap_or((201, String::new()));
            let mut log = log.lock().unwrap();
            let number = 41 + log.iter().filter(|(p, _)| p.ends_with("/issues")).count();
            if code == 201 {
                log.push((path, serde_json::from_slice(&body).unwrap()));
            }
            let text = format!("{{\"number\":{number},\"id\":1,\"message\":\"x\"}}");
            write!(r.get_mut(), "HTTP/1.1 {code} X\r\n{header}Content-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
        }
    });
    (Target { api, repo: "someone/reports".into(), token: "secret-token".into() }, seen)
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("report-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

fn report(text: &str, log: usize) -> Packed {
    pack(&Ask { text: text.into(), ..Default::default() }, &[item("logs/pkp.log", &noise(log), Duration::ZERO)], "os").unwrap()
}

fn left(dir: &Path) -> usize {
    waiting(dir).len()
}

#[test]
fn a_report_opens_an_issue_and_its_logs_follow() {
    let (target, seen) = github(&[]);
    let dir = temp("sent");
    let r = report("the roof is gone", 400_000);
    let parts = r.parts.len();
    assert!(parts > 1);
    assert_eq!(send(&target, &dir, r).unwrap(), Outcome::Sent(41));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1 + parts);
    assert_eq!((seen[0].0.as_str(), seen[0].1["title"].as_str()), ("/repos/someone/reports/issues", Some("report")));
    assert!(seen[1..].iter().all(|(p, _)| p == "/repos/someone/reports/issues/41/comments"));
    assert_eq!(left(&dir), 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn without_a_connection_it_waits_and_goes_out_later() {
    let dir = temp("offline");
    let gone = Target { api: "http://127.0.0.1:1".into(), repo: "someone/reports".into(), token: "secret-token".into() };
    assert_eq!(send(&gone, &dir, report("first", 1000)).unwrap(), Outcome::Kept);
    drain(&gone, &dir);
    assert_eq!(left(&dir), 1);
    let (target, seen) = github(&[]);
    drain(&target, &dir);
    assert_eq!((left(&dir), seen.lock().unwrap().len()), (0, 2));
    drain(&target, &dir);
    assert_eq!(seen.lock().unwrap().len(), 2, "nothing is sent twice");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_break_between_the_logs_goes_on_where_it_stopped() {
    let dir = temp("break");
    let (target, seen) = github(&[(201, ""), (201, ""), (502, "")]);
    let r = report("half", 400_000);
    let parts = r.parts.len();
    assert_eq!(send(&target, &dir, r).unwrap(), Outcome::Sent(41), "the player has the number");
    assert_eq!(left(&dir), 1);
    drain(&target, &dir);
    let seen = seen.lock().unwrap();
    let issues = seen.iter().filter(|(p, _)| p.ends_with("/issues")).count();
    let numbers: Vec<u64> = seen[1..].iter().map(|(_, b)| serde_json::from_str::<serde_json::Value>(b["body"].as_str().unwrap()).unwrap()["part"].as_u64().unwrap()).collect();
    assert_eq!((issues, numbers), (1, (1..=parts as u64).collect()));
    assert_eq!(left(&dir), 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_limit_waits_and_a_refusal_goes_the_other_way() {
    let dir = temp("refused");
    for (code, header) in [(429, ""), (403, "Retry-After: 60\r\n"), (403, "X-RateLimit-Remaining: 0\r\n"), (500, "")] {
        let (target, _) = github(&[(code, header)]);
        assert_eq!(send(&target, &dir, report("limit", 100)).unwrap(), Outcome::Kept, "{code} {header}");
    }
    let kept = left(&dir);
    for code in [401, 403, 404, 410, 422] {
        let (target, _) = github(&[(code, "")]);
        assert_eq!(send(&target, &dir, report("no", 100)).unwrap(), Outcome::Refused(code));
        assert_eq!(left(&dir), kept, "a refused one is not kept");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn few_reports_wait_and_none_for_long() {
    let dir = temp("many");
    fs::create_dir_all(&dir).unwrap();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    for i in 0..MOST as u64 + 3 {
        fs::write(dir.join(format!("{}-{i:02}.json", now - 100 + i)), "{}").unwrap();
    }
    fs::write(dir.join(format!("{}-old.json", now - KEEP.as_secs() - 9)), "{}").unwrap();
    assert_eq!(left(&dir), MOST);
    assert!(!dir.join(format!("{}-00.json", now - 100)).exists(), "the oldest go first");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_hour_takes_only_so_many() {
    let dir = temp("hour");
    let (target, _) = github(&[]);
    for i in 0..PER_HOUR as u64 {
        assert_eq!(send(&target, &dir, report("again", 100)).unwrap(), Outcome::Sent(41 + i));
    }
    assert_eq!(send(&target, &dir, report("again", 100)).unwrap(), Outcome::Kept);
    let _ = fs::remove_dir_all(&dir);
}

/// Sends to the stand-in that services/report-intake/test_route.py starts, which then runs the Action's script on what arrived.
#[test]
#[ignore = "started by services/report-intake/test_route.py"]
fn the_whole_route() {
    let target = Target { api: std::env::var("REPORT_ROUTE_API").unwrap(), repo: "test/reports".into(), token: "test-token".into() };
    let dir = temp("route");
    let crash = "HOST EXCEPTION 0xC0000005 at host address 0x7ff6aa15b07d on thread main (tid 1)\n  in pkp.exe+0x105b07d (f_71004908e0+0x7bb)\nhost call stack (innermost first):\n  pkp.exe+0x105b07d (f_71004908e0+0x7bb)\n  pkp.exe+0x100a325 (f_710047e3e0+0x9c1)\n";
    let log = format!("[  0.001 I t1 -] runtime: start\n{}[ 99.500 E t1 main] fs: \"quoted\" ```error``` @someone\n", noise(500_000));
    let items = || vec![item("logs/pkp.log", &log, Duration::ZERO), item("logs/pkp_crash.txt", crash, Duration::ZERO)];
    let picture = Some(vec![0xff, 0xd8, 1, 2, 0xff, 0xd9]);
    for ask in [
        Ask { text: "``` </details> @someone $(touch x) ![x](http://x) \u{1F600}".into(), from_game: true, picture, ..Default::default() },
        Ask { text: "it crashed".into(), crash: true, ..Default::default() },
        Ask { text: "it crashed again".into(), crash: true, ..Default::default() },
    ] {
        assert!(matches!(send(&target, &dir, pack(&ask, &items(), "Recompia 0.27.0\nOS: test").unwrap()).unwrap(), Outcome::Sent(_)));
    }
    assert_eq!(left(&dir), 0);
    let _ = fs::remove_dir_all(&dir);
}
