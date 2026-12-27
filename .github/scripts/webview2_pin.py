#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Renews launcher/webview2.json, the WebView2 a Windows launcher may download for itself, from Microsoft's download page.

    webview2_pin.py     writes the file when Microsoft offers a newer version, or no longer offers the pinned one
"""
import hashlib
import json
import re
import urllib.request

PIN = 'launcher/webview2.json'
PAGE = 'https://developer.microsoft.com/en-us/microsoft-edge/webview2/'
LINK = re.compile(r'https://msedge\.sf\.dl\.delivery\.mp\.microsoft\.com/filestreamingservice/files/[0-9a-f-]{36}/'
                  r'Microsoft\.WebView2\.FixedVersionRuntime\.(\d+\.\d+\.\d+\.\d+)\.x64\.cab')


def number(version):
    return tuple(map(int, version.split('.')))


def newest(page):
    """(version, address) of the newest x64 package the page links, or None."""
    found = [(m[1], m[0]) for m in LINK.finditer(page.replace('\\u002F', '/').replace('\\/', '/'))]
    return max(found, key=lambda f: number(f[0]), default=None)


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'Mozilla/5.0'}), timeout=60)


def main():
    with open(PIN, encoding='utf-8') as f:
        have = json.load(f)
    with get(PAGE) as r:
        found = newest(r.read().decode('utf-8'))
    if not found:
        raise SystemExit('::error::no WebView2 package found on ' + PAGE)
    version, url = found
    if number(version) <= number(have['version']):
        with get(have['url']) as r:      # still there?
            if int(r.headers['Content-Length']) != have['size']:
                raise SystemExit('::error::the pinned WebView2 package has another size now')
        print(have['version'], 'is the newest')
        return
    size, sha = 0, hashlib.sha256()
    with get(url) as r:
        while chunk := r.read(1 << 20):
            size += len(chunk)
            sha.update(chunk)
        if size != int(r.headers['Content-Length']):
            raise SystemExit('::error::the download was cut off')
    with open(PIN, 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'version': version, 'url': url, 'size': size, 'sha256': sha.hexdigest()}, f, indent=2)
        f.write('\n')
    print(have['version'], '->', version)


if __name__ == '__main__':
    main()
