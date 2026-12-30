#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Turns the launcher's raw reports into issues a person can read. Runs in .github/workflows/report-intake.yml, or by hand.

The launcher (launcher/src-tauri/src/report.rs) opens an issue titled "report" whose body is one JSON object, and adds the zip of the
logs as comments, base64 in one JSON object each.

  intake.py prepare <folder>   checks every raw report, writes its zip into <folder> and what to do next into <folder>/../plan.json
  intake.py finish <folder>    attaches each zip to a release, rewrites the issues, closes known crashes, deletes the log comments
  intake.py settle <report> issue <n>        closes a written report: it is what the game's issue <n> is about
  intake.py settle <report> closed <reason>  closes a written report that needs no issue

Nothing a report holds is trusted: anyone can take the token from the launcher. Sizes, names and shapes are checked, the zip is read in
memory and packed anew, nothing of it is run or unpacked to the disk, and the player's words are shown as text only.

Environment: GITHUB_TOKEN, GITHUB_REPOSITORY (the reports), GITHUB_API_URL, TRACKER (the game's repository, public).
"""
import base64
import binascii
import datetime
import hashlib
import io
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request
import zipfile
import zlib

TITLE = "report"
MARK = "<!-- report-intake"          # the first line of an issue this script wrote
TEXT_MAX = 300
PARTS_MAX = 4
PART_MAX = 48_000                    # bytes of one comment's piece
ZIP_MAX = PART_MAX * PARTS_MAX
FILES_MAX = 60
UNPACKED_MAX = 64 << 20              # all files of one zip together
PATIENCE = 90                        # seconds a new report's comments get to arrive in this run
GIVE_UP = datetime.timedelta(hours=24)   # after that a report is written with the logs that came
KEEP = datetime.timedelta(days=90)   # the logs
LOGS_TAG = "logs-"                   # a release per month holds the zips: GitHub allows 1000 files in one
WAITS = "needs triage"               # the label of a report nobody has settled
NAMES = re.compile(r"(?:(?:logs|settings)/[A-Za-z0-9][A-Za-z0-9._-]{0,79}|system\.txt|screenshot\.jpg)")
HEX32 = re.compile(r"[0-9a-f]{32}")
HEX64 = re.compile(r"[0-9a-f]{64}")
VERSION = re.compile(r"[0-9A-Za-z.+-]{1,40}")


class Bad(Exception):
    """The report is not one of the launcher's."""


# ---- GitHub ---------------------------------------------------------------------------------------------------------------------

def tracker():
    return os.environ.get("TRACKER") or "Dittobyte/Recompia"


def api(method, path, data=None, repo=None, raw=None):
    """One call; None for a thing that is gone. `raw` sends a file to a full address."""
    request = urllib.request.Request(
        path if raw is not None else f"{os.environ['GITHUB_API_URL']}/repos/{repo or os.environ['GITHUB_REPOSITORY']}/{path}",
        method=method,
        data=raw if raw is not None else None if data is None else json.dumps(data).encode(),
        headers={
            "Authorization": f"Bearer {os.environ['GITHUB_TOKEN']}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
            "Content-Type": "application/json" if raw is None else "application/zip",
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=30 if raw is None else 120) as answer:
            body = answer.read()
    except urllib.error.HTTPError as error:
        if error.code in (404, 410):
            return None
        raise
    return json.loads(body) if body else {}


def pages(path):
    sign = "&" if "?" in path else "?"
    for page in range(1, 1000):
        got = api("GET", f"{path}{sign}per_page=100&page={page}") or []
        yield from got
        if len(got) < 100:
            return


# ---- the logs --------------------------------------------------------------------------------------------------------------------

def keep_logs(file, now):
    """Attaches a zip to this month's release and gives its address. The comments are the only other copy, so GitHub's own hash of what
    arrived must be the file's."""
    data = file.read_bytes()
    digest = "sha256:" + hashlib.sha256(data).hexdigest()
    tag = LOGS_TAG + now.strftime("%Y-%m")
    note = "The logs of the reports. A file goes after 90 days."
    release = api("GET", f"releases/tags/{tag}") or api("POST", "releases", {"tag_name": tag, "name": tag, "body": note})
    have = next((a for a in pages(f"releases/{release['id']}/assets") if a["name"] == file.name), None)
    if have and have.get("digest") != digest:
        api("DELETE", f"releases/assets/{have['id']}")  # a run that broke off left it
        have = None
    if not have:
        have = api("POST", f"{release['upload_url'].split('{')[0]}?name={file.name}", raw=data)
    if not have or have.get("state") != "uploaded" or have.get("digest") != digest:
        raise RuntimeError("the logs did not arrive whole")
    return have["browser_download_url"]


def prune(now):
    for release in list(pages("releases")):
        if not release["tag_name"].startswith(LOGS_TAG):
            continue
        for asset in list(pages(f"releases/{release['id']}/assets")):
            if now - moment(asset["created_at"]) > KEEP:
                api("DELETE", f"releases/assets/{asset['id']}")


# ---- reading a report -----------------------------------------------------------------------------------------------------------

def one_object(text):
    try:
        value = json.loads(text or "")
    except (ValueError, RecursionError) as error:
        raise Bad("not JSON") from error
    if not isinstance(value, dict) or value.get("v") != 1:
        raise Bad("not a report")
    return value


def whole(value, low, high):
    if type(value) is not int or not low <= value <= high:
        raise Bad("a number is out of range")
    return value


def shaped(value, pattern):
    if not isinstance(value, str) or not pattern.fullmatch(value):
        raise Bad("a field has the wrong shape")
    return value


def read_head(body):
    """The report's own fields, checked."""
    raw = one_object(body)
    text = raw.get("text")
    if not isinstance(text, str) or len(text) > TEXT_MAX:
        raise Bad("the text is missing or too long")
    return {
        "id": shaped(raw.get("id"), HEX32),
        "kind": "crash" if raw.get("kind") == "crash" else "problem",
        "from": "the game" if raw.get("from") == "game" else "the launcher",
        "mode": {"coop": "Co-op", "single": "Single player"}.get(raw.get("mode") if isinstance(raw.get("mode"), str) else "", "Unknown"),
        "text": text,
        "launcher": shaped(raw.get("launcher"), VERSION),
        "parts": whole(raw.get("parts"), 1, PARTS_MAX),
        "size": whole(raw.get("size"), 1, ZIP_MAX),
        "sha256": shaped(raw.get("sha256"), HEX64),
    }


def read_part(body):
    """(report id, number, bytes) of a comment with a piece of the zip."""
    raw = one_object(body)
    data = raw.get("data")
    if not isinstance(data, str) or len(data) > PART_MAX * 4 // 3 + 4:
        raise Bad("a piece is missing or too long")
    try:
        piece = base64.b64decode(data, validate=True)
    except (binascii.Error, ValueError) as error:
        raise Bad("a piece is not base64") from error
    return shaped(raw.get("id"), HEX32), whole(raw.get("part"), 1, PARTS_MAX), piece


def pieces_of(head, comments):
    """number -> bytes of the pieces that arrived, and every comment that is a piece."""
    pieces, theirs = {}, []
    for comment in comments:
        try:
            report, number, piece = read_part(comment.get("body"))
        except Bad:
            continue
        theirs.append(comment["id"])
        if report == head["id"]:
            pieces.setdefault(number, piece)
    return pieces, theirs


def unpack(data):
    """name -> bytes of the zip's files. Read in memory, with limits on names, count and the size that comes out."""
    files, left = {}, UNPACKED_MAX
    try:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            entries = archive.infolist()
            if len(entries) > FILES_MAX:
                raise Bad("too many files")
            for entry in entries:
                if not NAMES.fullmatch(entry.filename) or entry.filename in files or entry.flag_bits & 1:
                    raise Bad("a file that does not belong in a report")
                if entry.compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
                    raise Bad("a file is packed in another way")
                with archive.open(entry) as source:
                    content = source.read(left + 1)
                left -= len(content)
                if left < 0:
                    raise Bad("the logs are too large")
                files[entry.filename] = content
    except (zipfile.BadZipFile, zlib.error, EOFError, OSError, ValueError, NotImplementedError, RuntimeError) as error:
        raise Bad("the zip does not read") from error
    picture = files.get("screenshot.jpg")
    if picture is not None and not picture.startswith(b"\xff\xd8"):
        del files["screenshot.jpg"]
    return files


def pack(files):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, content in files.items():
            archive.writestr(zipfile.ZipInfo(name), content, zipfile.ZIP_DEFLATED)
    return out.getvalue()


# ---- what the logs say ----------------------------------------------------------------------------------------------------------

LINE = re.compile(r"\[\s*[\d.]+ ([EWIDT]) [^\]]*\] (.*)")
CODE = re.compile(r"HOST EXCEPTION (0x[0-9A-Fa-f]{8})")
GUEST = re.compile(r"^guest call stack \(innermost first\): (f_[0-9a-f_ ]+)", re.M)
GLUE = re.compile(r"f_(?:7500634240|77[0-9a-f]{8})")   # on nearly every stack: says nothing about a crash
NO_MODS = "code 0x10a co-op mods"
REFUSED = re.compile(r"world: terminal: refused: (.{1,200})")
FRAME = re.compile(r"^  (?:in )?([A-Za-z0-9_.-]{1,40}\+0x[0-9a-f]{1,12})(?: \((f_[0-9a-f]{6,12}))?", re.M)
WHY = re.compile(r"why unchanged quest=(\w{1,40})")
AREA = re.compile(r"\b(?:stage|area)[ =](\d{1,4})\b")


def text_of(files, name):
    return files.get(name, b"").decode("utf-8", "replace")


def main_log(files, mode):
    names = ["logs/coop-client.log", "logs/pkp.log"] if mode == "Co-op" else ["logs/pkp.log", "logs/coop-client.log"]
    return next((text_of(files, n) for n in names if n in files), "")


def signature(files, mode):
    """The same crash has the same signature: the exception and the game's innermost functions. Their names stay the same between releases
    and systems, an address does not, so addresses count only where there is no name. None without a crash report."""
    names = [f"logs/{p}_crash.txt" for p in (("recompia-world", "pkp") if mode == "Co-op" else ("pkp", "recompia-world"))]
    name = next((n for n in names if n in files), None)
    if not name:
        return None
    text = text_of(files, name)
    code = CODE.search(text)
    guest = GUEST.search(text)
    frames = FRAME.findall(text.split("guest call stack")[0])
    places = [f for f in guest.group(1).split() if not GLUE.fullmatch(f)] if guest else []
    places = (places or [f for _, f in frames if f] or [at for at, _ in frames])[:5]
    if not code or not places:
        return None
    kind = code.group(1).upper().replace("0X", "0x")
    return {"key": hashlib.sha256("\n".join([kind, *places]).encode()).hexdigest()[:16], "what": f"{kind} in {places[0]}"}


def refusal(files):
    """Why the server did not let the player in, when the last co-op start ended that way."""
    found = REFUSED.findall(text_of(files, "logs/coop-client.log"))
    return found[-1].strip() if found else ""


def unique(values, most):
    return list(dict.fromkeys(values))[:most]


def context(files, mode):
    log = main_log(files, mode)
    server = text_of(files, "logs/coop-server.log")
    errors = [f"{m.group(1)} {m.group(2)}"[:240] for m in map(LINE.match, log.splitlines()) if m and m.group(1) == "E"]
    areas = AREA.findall(log)
    return {
        "system": text_of(files, "system.txt")[:1500],
        "errors": unique(reversed(errors), 12)[::-1],
        "area": areas[-1] if areas else "",
        "quests": unique(reversed(WHY.findall(server)), 10),
        "refusal": refusal(files),
    }


# ---- writing the issue ----------------------------------------------------------------------------------------------------------

def fenced(text):
    """Text shown as it is: a fence longer than any run of backticks in it, and no control characters."""
    text = "".join(c for c in text if c in "\n\t" or c.isprintable())
    fence = "`" * max(3, 1 + max((len(run) for run in re.findall("`+", text)), default=0))
    return f"{fence}text\n{text}\n{fence}"


def title_of(head, sign):
    """The player's line as a title. A title is plain text, but mentions and markup go too, since titles are quoted elsewhere."""
    if sum(len(c.encode()) for c in head["text"] if c.isalpha()) < 3:  # "q" or "1" says nothing, two Chinese letters can
        return f"Crash: {sign['what']}" if sign else "Report without a description"
    words = " ".join(re.sub(r"[^\w\s.,;:!?'()+-]", " ", head["text"]).split())
    short = words if len(words) <= 80 else words[:79].rstrip() + "…"
    return f"Crash: {short}" if sign else short


def first_line(state):
    return f"{MARK} {json.dumps(state)} -->"


def issue_body(number, head, facts, sign, old, logs, missing):
    state = {"id": head["id"], "count": 1, **({"signature": sign["key"]} if sign else {})}
    rows = [
        first_line(state),
        "**What the player wrote**",
        "",
        fenced(head["text"] or "(nothing)"),
        "",
        f"- Report number: {number}",
        f"- Sent from: {head['from']}, launcher {head['launcher']}",
        f"- Playing: {head['mode']}",
    ]
    if facts["area"]:
        rows.append(f"- Area: {facts['area']}")
    if facts["quests"]:
        rows.append("- Quests that did not go on: " + ", ".join(f"`{q}`" for q in facts["quests"]))
    if sign:
        rows.append(f"- Crash: `{sign['what']}`")
    if old:
        rows.append(f"- A crash file is in the logs, maybe from an earlier start: `{old['what']}`")
    if facts["refusal"]:
        rows += ["- The last co-op start was refused by the server:", "", fenced(facts["refusal"]), ""]
    rows.append(f"- Logs: {logs}")
    if missing:
        rows.append(f"- Pieces of the logs that never arrived: {missing}")
    if facts["system"]:
        rows += ["", "**System**", "", fenced(facts["system"].strip())]
    if facts["errors"]:
        rows += ["", "**Last errors in the log**", "", fenced("\n".join(facts["errors"]))]
    return "\n".join(rows)


def state_of(issue):
    """What this script wrote into an issue's first line; None for any other issue."""
    first = (issue.get("body") or "").split("\n", 1)[0]
    match = re.fullmatch(re.escape(MARK) + r" (\{.*\}) -->\s*", first)
    try:
        state = json.loads(match.group(1)) if match else None
    except (ValueError, RecursionError):
        return None
    return state if is_state(state) else None


def is_state(state):
    """Anyone with the launcher's token can write such a line too: only the shapes written here are taken."""
    if not isinstance(state, dict) or not isinstance(state.get("id"), str) or not HEX32.fullmatch(state["id"]):
        return False
    sign = state.get("signature")
    if sign is not None and not (isinstance(sign, str) and re.fullmatch(r"[0-9a-f]{16}", sign)):
        return False
    return all(type(state.get(key, 1)) is int and 0 < state.get(key, 1) < 10**9 for key in ("count", "duplicate_of", "issue"))


# ---- the two steps --------------------------------------------------------------------------------------------------------------

def is_raw(issue):
    return "pull_request" not in issue and issue.get("title") == TITLE and state_of(issue) is None


def moment(text):
    return datetime.datetime.fromisoformat(text.replace("Z", "+00:00"))


def is_late(issue, now):
    return now - moment(issue["created_at"]) > GIVE_UP


def gather(issue, head, patience):
    """The pieces that are there, after waiting for the rest while they may still be on their way."""
    until = time.monotonic() + patience
    while True:
        pieces, theirs = pieces_of(head, pages(f"issues/{issue['number']}/comments"))
        if len(pieces) >= head["parts"] or time.monotonic() >= until:
            return pieces, theirs
        time.sleep(5)


def plan_one(issue, folder, now, patience):
    number = issue["number"]
    try:
        head = read_head(issue.get("body"))
    except Bad as error:
        return {"number": number, "bad": str(error)}
    pieces, theirs = gather(issue, head, patience)
    missing = head["parts"] - len([n for n in pieces if n <= head["parts"]])
    if missing and not is_late(issue, now):
        return None  # a later run looks again
    files = {}
    if not missing:
        data = b"".join(pieces[n] for n in range(1, head["parts"] + 1))
        try:
            if len(data) != head["size"] or hashlib.sha256(data).hexdigest() != head["sha256"]:
                raise Bad("the pieces do not fit together")
            files = unpack(data)
        except Bad as error:
            return {"number": number, "bad": str(error), "comments": theirs}
        (folder / f"report-{number}.zip").write_bytes(pack(files))
    sign = signature(files, head["mode"])
    crash = head["kind"] == "crash"
    return {
        "number": number,
        "head": head,
        "facts": context(files, head["mode"]),
        "sign": sign if crash else None,
        "old": None if crash else sign,  # the crash file may be from any earlier start
        "missing": missing,
        "comments": theirs,
    }


def prepare(folder, patience=PATIENCE):
    folder.mkdir(parents=True, exist_ok=True)
    now = datetime.datetime.now(datetime.timezone.utc)
    raw = sorted((i for i in pages("issues?state=open&sort=created&direction=desc") if is_raw(i)), key=lambda i: i["number"])
    plan = []
    until = time.monotonic() + patience  # one wait for all: many unfinished reports must not use up the run
    for issue in raw:
        try:
            step = plan_one(issue, folder, now, max(0, until - time.monotonic()))
        except Exception as error:  # one report must not stop the others
            print(f"#{issue['number']}: not read, {type(error).__name__}")
            continue
        if step:
            plan.append(step)
    (folder.parent / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    print(f"{len(raw)} raw reports, {len(plan)} to write")


def drop(comments):
    for comment in comments:
        api("DELETE", f"issues/comments/{comment}")


def count_up(first, state, number):
    """One more of a crash that has an issue."""
    state["count"] = int(state.get("count", 1)) + 1
    line, _, rest = first["body"].partition("\n")
    rest = re.sub(r"\n\*\*Reported \d+ times\*\*$", "", rest)
    body = f"{first_line(state)}\n{rest}\n**Reported {state['count']} times**"
    first["body"] = body
    api("PATCH", f"issues/{first['number']}", {"body": body})
    api("POST", f"issues/{first['number']}/comments", {"body": f"The same crash again: #{number}"})


def finish(folder):
    plan = json.loads((folder.parent / "plan.json").read_text(encoding="utf-8"))
    if not plan:
        return
    known, ids = {}, {}
    for issue in pages("issues?state=all&sort=created&direction=desc"):
        state = state_of(issue)
        if not state:
            continue
        ids.setdefault(state.get("id"), issue["number"])
        if state.get("signature") and "duplicate_of" not in state:
            have = known.get(state["signature"])
            if not have or (have["state"] != "open" and issue["state"] == "open"):
                known[state["signature"]] = issue
    failed = 0
    for step in plan:
        try:
            write_one(step, folder, known, ids)
        except Exception as error:  # one report must not stop the others
            failed += 1
            print(f"#{step['number']}: not written, {type(error).__name__}")
    if failed:
        raise SystemExit(f"{failed} reports not written")


def settled(body, note, **more):
    """The body of a report that is closed now: what became of it stands first."""
    line, _, rest = body.partition("\n")
    return f"{first_line(state_of({'body': body}) | more)}\n**{note}**\n\n{rest}"


def write_one(step, folder, known, ids):
    number = step["number"]
    if "bad" in step:
        api("PATCH", f"issues/{number}", {"title": "Not a report", "body": "This was not one of the launcher's reports.", "state": "closed", "state_reason": "not_planned"})
        drop(step.get("comments", []))
        print(f"#{number}: closed, {step['bad']}")
        return
    head, sign, facts = step["head"], step["sign"], step["facts"]
    logs = "not here"
    if not step["missing"]:
        now = datetime.datetime.now(datetime.timezone.utc)
        file = folder / f"report-{number}.zip"
        logs = f"[{file.name}]({keep_logs(file, now)}), until {now + KEEP:%Y-%m-%d}"
    twin = ids.get(head["id"])
    have = known.get(sign["key"]) if sign else None
    home = state_of(have).get("issue") if have else None
    kind = "crash" if sign else "problem"
    body = issue_body(number, head, facts, sign, step["old"], logs, step["missing"])
    change = {"title": title_of(head, sign), "body": body, "labels": [kind, WAITS]}
    closed = {"state": "closed", "state_reason": "not_planned", "labels": [kind, "duplicate"]}
    count = False
    if twin and twin != number:
        # the launcher sent it twice because the first answer got lost
        change |= closed | {"body": settled(body, f"The same report as #{twin}.", duplicate_of=twin)}
    elif home:
        issue = api("GET", f"issues/{home}", repo=tracker())
        if issue and issue["state"] == "open":
            note = f"The same crash as #{have['number']}. It is in {tracker()}#{home}."
            change |= closed | {"body": settled(body, note, duplicate_of=have["number"], issue=home)}
        else:
            change["body"] += f"\n\nThis crash was reported before in #{have['number']}. Its issue {tracker()}#{home} is closed."
    elif have and have["state"] == "open":
        change |= closed | {"body": settled(body, f"The same crash as #{have['number']}.", duplicate_of=have["number"])}
        count = True
    elif have:
        change["body"] += f"\n\nThis crash was reported before in #{have['number']}, which is closed."
    elif head["mode"] == "Co-op" and NO_MODS in facts["refusal"]:
        change |= closed | {"body": settled(body, "Not a bug: the server runs no shared mods and the player had one on."), "labels": [kind, "not filed"]}
    written = api("PATCH", f"issues/{number}", change)
    if not written:
        return
    if count:
        count_up(have, state_of(have), number)
    elif sign and "state" not in change:
        known[sign["key"]] = {"number": number, "state": "open", "body": change["body"]}
    ids.setdefault(head["id"], number)
    drop(step["comments"])
    print(f"#{number}: written")


def settle(number, how, what):
    """A person's decision about a report. Closing by hand works too, but then the next report of the same crash finds no issue."""
    report = api("GET", f"issues/{number}")
    state = state_of(report) if report else None
    if not state:
        raise SystemExit(f"#{number} is no written report")
    if report["state"] != "open":
        raise SystemExit(f"#{number} is closed already")
    labels = [label["name"] for label in report["labels"] if label["name"] != WAITS]
    if how == "issue":
        issue = api("GET", f"issues/{int(what)}", repo=tracker())
        if not issue or "pull_request" in issue:
            raise SystemExit(f"{tracker()}#{what} is no issue")
        body = settled(report["body"], f"In {tracker()}#{int(what)}.", issue=int(what))
        change = {"body": body, "labels": [*labels, "filed"], "state_reason": "completed"}
    elif how == "closed" and what.strip():
        change = {"body": settled(report["body"], f"Not filed: {what.strip()}"), "labels": [*labels, "not filed"], "state_reason": "not_planned"}
    else:
        raise SystemExit(__doc__)
    api("PATCH", f"issues/{number}", change | {"state": "closed"})
    print(f"#{number}: settled")


def sweep():
    """Deletes pieces that arrived after their report was written: logs stay nowhere but in the releases."""
    since = (datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(days=3)).strftime("%Y-%m-%dT%H:%M:%SZ")
    done = {}
    for comment in list(pages(f"issues/comments?since={since}")):
        try:
            read_part(comment.get("body"))
        except Bad:
            continue
        number = int(comment["issue_url"].rsplit("/", 1)[1])
        if number not in done:
            issue = api("GET", f"issues/{number}")
            done[number] = issue is not None and not (is_raw(issue) and issue["state"] == "open")
        if done[number]:
            drop([comment["id"]])


def main():
    if len(sys.argv) == 5 and sys.argv[1] == "settle":
        settle(int(sys.argv[2]), sys.argv[3], sys.argv[4])
        return
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    step, folder = sys.argv[1], pathlib.Path(sys.argv[2])
    if step == "prepare":
        prepare(folder)
    elif step == "finish":
        try:
            finish(folder)
        finally:
            sweep()
            prune(datetime.datetime.now(datetime.timezone.utc))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
