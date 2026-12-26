# SPDX-License-Identifier: GPL-3.0-or-later
"""The game's names and pictures, made from the player's own game files: the launcher ships none of them (build.py leaves them out).

The editor's own tools (tools/ in `resources`, the program's own folder) read the names, quest titles and wardrobe pictures. Item, resident,
emote and move pictures are read here with the functions of its extract_icons.py: pictures.json, written by build.py, says
which picture file is which sprite of the game.
"""
import json
import os
import runpy
import struct
import sys

STAMP = 'gamedata.json'
LANGUAGES = ('ja', 'fr', 'it', 'de', 'es', 'zh-Hant', 'ko', 'zh-Hans')
FORMAT = 1


def fingerprint(romfs):
    """Which game files these are: another game version or folder makes the data again."""
    out = [FORMAT, os.path.normcase(os.path.abspath(romfs))]
    for n in ('LI_C0_R.IDX', 'LD_C0_R.BIN'):
        try:
            out.append(os.path.getsize(os.path.join(romfs, n)))
        except OSError:
            raise RuntimeError('The game files are not complete. Choose them again on the Set up page.') from None
    return out


def ready(resources, romfs):
    try:
        with open(os.path.join(resources, STAMP), encoding='utf-8') as f:
            return json.load(f) == fingerprint(romfs)
    except (OSError, ValueError):
        return False


def _tool(resources, name, *args):
    """Runs one of the editor's tools; they exit with a text when something is wrong."""
    argv, path = sys.argv, list(sys.path)
    sys.argv = [name, *args]
    try:
        runpy.run_path(os.path.join(resources, 'tools', name + '.py'), run_name='__main__')
    except SystemExit as e:
        if e.code not in (None, 0):
            raise RuntimeError(f'{name}: {str(e.code)[:200]}') from None
    finally:
        sys.argv, sys.path[:] = argv, path


def _pictures(resources, romfs):
    tools = os.path.join(resources, 'tools')
    sys.path.insert(0, tools)
    try:
        import extract_icons as x
    finally:
        sys.path.remove(tools)
    with open(os.path.join(resources, 'pictures.json'), encoding='utf-8') as f:
        want = json.load(f)     # {sprite: [picture files]}
    icons = os.path.join(resources, 'data', 'icons')
    entries, files = x.index(romfs)
    done = set()
    for key, e in entries.items():
        if key[0] != x.TYPE_ATLAS:
            continue
        hits = [(n, page, uv) for n, page, uv in x.sprites(x.load(e)) if n in want and n not in done]
        if not hits:
            continue
        order = files[e[0]]
        texture = next((k for k in reversed(order[:order.index(key)]) if k[0] == x.TYPE_TEXTURE), None)
        pages = x.g1t_pages(x.load(entries[texture])) if texture else []
        for n, page, (u0, v0, u1, v1) in hits:
            if page >= len(pages) or pages[page] is None:
                continue
            w, h = pages[page].size
            im = pages[page].crop((round(u0 * w), round(v0 * h), round(u1 * w), round(v1 * h))).convert('RGBA')
            for name in want[n]:
                path = os.path.join(icons, name)
                os.makedirs(os.path.dirname(path), exist_ok=True)
                im.save(path)
            done.add(n)
    print(f'{len(done)} of {len(want)} sprites found')
    if len(done) < len(want) // 2:
        raise RuntimeError('The pictures could not be read from the game files.')


def _menu_icons(resources):
    """Items whose picture is not in this version of the game show the editor's own tile."""
    path = os.path.join(resources, 'data', 'item_menuicon.bin')
    with open(path, 'rb') as f:
        raw = f.read()
    n = len(raw) // 2
    rows = struct.unpack(f'<{n}H', raw[:n * 2])
    have = os.path.join(resources, 'data', 'icons', 'items', 'item_%04d.png')
    with open(path, 'wb') as f:
        f.write(struct.pack(f'<{n}H', *(r if r and os.path.isfile(have % r) else 0 for r in rows)))


def ensure(resources, romfs, progress):
    """Makes what is missing. `progress(done, total)` is called before every step."""
    stamp = fingerprint(romfs)
    if ready(resources, romfs):
        return
    os.makedirs(os.path.join(resources, 'data', 'icons', 'wardrobe'), exist_ok=True)
    os.makedirs(os.path.join(resources, 'data', 'lang', 'names'), exist_ok=True)
    steps = [lambda: _tool(resources, 'extract_names', romfs),
             lambda: _tool(resources, 'extract_catalog_tables', romfs),
             lambda: _tool(resources, 'extract_quest_table', romfs),
             lambda: _pictures(resources, romfs),
             lambda: _menu_icons(resources),
             lambda: _tool(resources, 'extract_wardrobe_icons', romfs),
             lambda: _tool(resources, 'extract_language_names', romfs, *LANGUAGES)]
    for i, step in enumerate(steps):
        progress(i, len(steps))
        step()
    progress(len(steps), len(steps))
    with open(os.path.join(resources, STAMP), 'w', encoding='utf-8') as f:
        json.dump(stamp, f)
