#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""The steps of editor-update.yml that need more than a line of shell.

    editor_update.py look     is there a newer release of Pokopia Editor? Writes tag and pin ("<tag> <commit>") to GITHUB_OUTPUT
    editor_update.py write    puts $PIN into launcher/editor/PIN and a section into CHANGELOG.md, and prints the launcher's new version
"""
import json
import os
import re
import subprocess
import sys

REPO = 'cycalo/Pokopia-Editor'
PIN = 'launcher/editor/PIN'
LOG = 'CHANGELOG.md'
FULL = re.compile(r'v(\d+)\.(\d+)\.(\d+)')      # "v1.14.0-mods" holds only mods


def number(tag):
    m = FULL.fullmatch(tag)
    return tuple(map(int, m.groups())) if m else None


def newest(releases):
    """The newest finished release of the editor itself, or None."""
    tags = [r['tag_name'] for r in releases if not r['draft'] and not r['prerelease'] and number(r['tag_name'])]
    return max(tags, key=number, default=None)


def with_section(log, tag):
    """(the changelog with a section for the next patch version, that version). What waits under "Unreleased" goes out with it."""
    log = log.replace('\r\n', '\n')
    last = max(tuple(map(int, v)) for v in re.findall(r'^## (\d+)\.(\d+)\.(\d+)$', log, re.M))
    version = f'{last[0]}.{last[1]}.{last[2] + 1}'
    line = f'- **Save Editor:** updated to [Pokopia Editor {tag[1:]}](https://github.com/{REPO}/releases/tag/{tag}).\n'
    at = re.search(r'^## ', log, re.M).start()
    head = '## Unreleased\n'
    if log.startswith(head, at):
        rest = log[at + len(head):].lstrip('\n')
        return f'{log[:at]}## {version}\n\n{line}{"" if rest.startswith("- ") else chr(10)}{rest}', version
    return f'{log[:at]}## {version}\n\n{line}\n{log[at:]}', version


def gh(path):
    return json.loads(subprocess.run(['gh', 'api', path], check=True, capture_output=True, encoding='utf-8').stdout)


def look():
    have = open(PIN).read().split()[0]
    tag = newest(gh(f'repos/{REPO}/releases?per_page=50'))
    if not tag or number(tag) <= number(have):
        print(f'{have} is the newest')
        return
    title = f'Pokopia Editor {tag} could not be taken over'
    if any(i['title'] == title for i in gh(f'repos/{os.environ["GITHUB_REPOSITORY"]}/issues?state=open&per_page=100')):
        print(f'{tag}: waits for the open issue "{title}"')
        return
    commit = gh(f'repos/{REPO}/commits/{tag}')['sha']
    print(f'{have} -> {tag} ({commit})')
    with open(os.environ['GITHUB_OUTPUT'], 'a') as f:
        f.write(f'tag={tag}\npin={tag} {commit}\n')


def write():
    pin = os.environ['PIN']
    if not re.fullmatch(r'v\d+\.\d+\.\d+ [0-9a-f]{40}', pin):
        sys.exit(f'not a pin: {pin}')
    with open(LOG, encoding='utf-8') as f:
        log, version = with_section(f.read(), pin.split()[0])
    with open(LOG, 'w', encoding='utf-8', newline='\n') as f:
        f.write(log)
    with open(PIN, 'w', newline='\n') as f:
        f.write(pin + '\n')
    print(version)


if __name__ == '__main__':
    {'look': look, 'write': write}[sys.argv[1]]()
