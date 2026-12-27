# SPDX-License-Identifier: GPL-3.0-or-later
"""Builds the launcher's save editor: Pokopia Editor (github.com/cycalo/Pokopia-Editor, GPL-3.0) at the release in PIN, with host/ as
its program (host/main.py). A release with pages of its own (launcher/backend and launcher/web in its source) is packed with those
instead, without Qt. Runs on the platform it builds for (.github/workflows/release.yml).

    python build.py OUT_DIR [--source CLONE]       needs git and the packages in requirements.txt

Writes OUT_DIR/editor.tar.gz, one folder `editor` with the program, and in its `lib` the editor's data; OUT_DIR/editor.json, its release and version; and
OUT_DIR/source.tar.gz, the source all of it was built from.

The game's own pictures and names are left out: the player's PC makes them from the player's game files (host/gamedata.py). A data file
this script does not know stops the build, so a new release never brings game content in unseen.
"""
import argparse
import ast
import glob
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = 'https://github.com/cycalo/Pokopia-Editor'

# data/: what goes into the package as it is: tables of numbers, the authors' own notes and translations, fonts and shaders
KEEP = {'accessories.json', 'blocks.bin', 'buildings.json', 'habitat_groups.json', 'habitat_pokemon.json', 'habitat_recipes.json',
        'item_category.bin', 'item_group.bin', 'item_menuicon.bin', 'item_notes.json', 'item_paint.bin', 'item_tag.bin',
        'map_gimmicks.bin', 'map_parts.bin', 'object_models.json', 'quest_names.json', 'villager_portrait.bin',
        'fonts', 'shaders'}
KEEP_PATTERN = re.compile(r'catalog_[a-z]+\.bin|new_in_[0-9.]+\.json')
# lists of the game's names, made again from the game files; empty here
NAMES = {'dex.txt', 'habitat.txt', 'item.txt', 'photoframe.txt', 'photoop.txt', 'reaction.txt', 'villager.txt'}
# a few words no tool of the editor reads from the game files
SHORT = {'area.txt', 'photofilter.txt', 'skill.txt'}
ICONS = {'items', 'reactions', 'skills', 'villagers', 'wardrobe'}
TOOLS = ('extract_names', 'extract_catalog_tables', 'extract_quest_table', 'extract_wardrobe_icons', 'extract_language_names',
         'extract_icons', 'extract_item_tags', 'rom_tables')
# not packed on Linux: what a graphics driver shares with the program
PAGES = 1    # the kind of pages the launcher shows (src-tauri/src/editor_app.rs, UI)
SYSTEMS = ('libstdc++', 'libgcc_s', 'libX11', 'libX11-xcb', 'libxcb-*', 'libXext', 'libXfixes', 'libgbm', 'libdrm', 'libexpat')


def fail(text):
    sys.exit(f'::error::{text}')


def run(*cmd, **kw):
    print('+', *cmd, flush=True)
    subprocess.run(cmd, check=True, **kw)


def lines(path):
    with open(path, encoding='utf-8') as f:
        return f.read().replace('\r', '').split('\n')


def write(path, text):
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)


def source(clone, tag, commit, into):
    if not clone:
        run('git', '-c', 'core.autocrlf=false', '-c', 'advice.detachedHead=false', 'clone', '-q', '--depth', '1', '--branch', tag, REPO, into)
        clone = into
    have = subprocess.run(['git', '-C', clone, 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()
    if have != commit:
        fail(f'{tag} is {have}, but PIN says {commit}: the tag was moved')
    return clone


def resident_seeds(data):
    """villager.txt with only the residents whose name is not that of their Pokédex entry ("DJ Rotom", "Combee (Bottom)")."""
    names, dex = lines(f'{data}/villager.txt'), lines(f'{data}/dex.txt')
    with open(f'{data}/catalog_residents.bin', 'rb') as f:
        raw = f.read()
    residents = struct.unpack(f'<{len(raw) // 2}H', raw)
    usual = {(r, dex[slot]) for slot, r in enumerate(residents) if slot < len(dex) and dex[slot]}
    return '\n'.join('' if (i, n) in usual else n for i, n in enumerate(names))


def pictures(icons):
    """{sprite of the game: [picture files]} for the pictures this release has. The items' files are named after their sprite; for
    the others sprites.json has the names, and extract_icons.py those of the residents it adds."""
    with open(f'{HERE}/sprites.json', encoding='utf-8') as f:
        known = json.load(f)
    out, unknown = {}, []
    for kind in sorted(ICONS - {'wardrobe'}):
        for f in sorted(os.listdir(f'{icons}/{kind}')):
            n = int(re.search(r'\d+', f)[0])
            sprite = f'item_{n:04}' if kind == 'items' else known[kind].get(str(n))
            if sprite:
                out.setdefault(sprite, []).append(f'{kind}/{f}')
            else:
                unknown.append(f'{kind}/{f}')
    if unknown:
        print(f'::warning::no sprite known for {", ".join(unknown)}: add them to editor/sprites.json')
    return out


def has_pages(src):
    return os.path.isfile(f'{src}/launcher/backend/main.py') and os.path.isfile(f'{src}/launcher/web/editor.js')


def resources(src, into):
    data, new = f'{src}/data', f'{into}/data'
    os.makedirs(new)     # where every module of the editor looks for its data
    icon = f'{HERE}/../src-tauri/icons'
    for f in sorted(os.listdir(data)):
        if f in ('shaders', 'fonts') and has_pages(src):
            continue        # its pages have their own, and the launcher's font
        if f in KEEP or KEEP_PATTERN.fullmatch(f):
            (shutil.copytree if os.path.isdir(f'{data}/{f}') else shutil.copy)(f'{data}/{f}', f'{new}/{f}')
        elif f in SHORT:
            if sum(map(bool, lines(f'{data}/{f}'))) > 40:
                fail(f'data/{f} is no short list any more')
            shutil.copy(f'{data}/{f}', new)
        elif f in NAMES:
            # item 0 is the editor's own word for an empty slot
            write(f'{new}/{f}', resident_seeds(data) if f == 'villager.txt' else lines(f'{data}/{f}')[0] if f == 'item.txt' else '')
        elif f == 'quests.json':    # what the quests do; their titles are the game's
            with open(f'{data}/{f}', encoding='utf-8') as fh:
                quests = json.load(fh)
            write(f'{new}/{f}', json.dumps({k: {a: b for a, b in q.items() if a != 'title'} for k, q in quests.items()}))
        elif f == 'app.png':
            shutil.copy(f'{icon}/128x128.png', f'{new}/{f}')
        elif f == 'app.ico':
            shutil.copy(f'{icon}/icon.ico', f'{new}/{f}')
        elif f == 'lang':
            for g in os.listdir(f'{data}/lang'):
                if g.endswith('.json'):
                    os.makedirs(f'{new}/lang', exist_ok=True)
                    shutil.copy(f'{data}/lang/{g}', f'{new}/lang/{g}')
                elif g != 'names':
                    fail(f'data/lang/{g} is new: decide in build.py whether it is the game\'s')
        elif f == 'icons':
            if new_kinds := set(os.listdir(f'{data}/icons')) - ICONS:
                fail(f'data/icons/{new_kinds} is new: decide in build.py how it is made')
            write(f'{into}/pictures.json', json.dumps(pictures(f'{data}/icons')))
        else:
            fail(f'data/{f} is new: decide in build.py whether it is the game\'s')
    shutil.copytree(f'{src}/tools', f'{into}/tools', ignore=lambda d, names: [n for n in names if not n.endswith('.py')])
    for t in TOOLS:
        if not os.path.isfile(f'{into}/tools/{t}.py'):
            fail(f'tools/{t}.py is gone: host/gamedata.py needs it')
    functions = {n.name for n in ast.parse(open(f'{src}/tools/extract_icons.py', encoding='utf-8').read()).body if isinstance(n, ast.FunctionDef)}
    if missing := {'index', 'load', 'sprites', 'g1t_pages'} - functions:
        # some are imported from the tools beside it
        text = open(f'{src}/tools/extract_icons.py', encoding='utf-8').read()
        if gone := [m for m in missing if not re.search(rf'\b{m}\b', text)]:
            fail(f'tools/extract_icons.py has no {gone} any more: host/gamedata.py needs them')
    if has_pages(src):
        shutil.copytree(f'{src}/launcher/web', f'{into}/../web')
    else:
        shutil.copytree(f'{src}/mods', f'{into}/mods')
    for f in ('LICENSE', 'CREDITS.md'):
        shutil.copy(f'{src}/{f}', into)


def modules(src):
    """Every module of the editor, and what its tools import: they are run from their files, so PyInstaller does not see them."""
    own = [f[:-3] for f in os.listdir(src) if f.startswith('pokopia_') and f.endswith('.py') and f not in ('pokopia_gui.py', 'pokopia_cli.py')] + ['version']
    for d, _, files in os.walk(f'{src}/gui'):
        pkg = os.path.relpath(d, src).replace(os.sep, '.')
        own += [f'{pkg}.{f[:-3]}' for f in files if f.endswith('.py') and f != '__init__.py']
    used, tools = set(), {f[:-3] for f in os.listdir(f'{src}/tools') if f.endswith('.py')}
    for t in TOOLS:
        for n in ast.walk(ast.parse(open(f'{src}/tools/{t}.py', encoding='utf-8').read())):
            if isinstance(n, ast.Import):
                used |= {a.name for a in n.names}
            elif isinstance(n, ast.ImportFrom) and n.module:
                used.add(n.module)
    used = sorted(u for u in used if u.split('.')[0] not in tools)
    return used if has_pages(src) else own + used      # its program names what it needs itself


def program(src, work):
    args = [sys.executable, '-m', 'PyInstaller', '--noconfirm', '--onedir', '--console', '--name', 'editor', '--contents-directory', 'lib',
            '--distpath', f'{work}/dist', '--workpath', f'{work}/build', '--specpath', work, '--paths', src]
    if has_pages(src):
        # host/ comes last: of it only gamedata.py is wanted, and the two have a wire.py each
        main = f'{src}/launcher/backend/main.py'
        args += ['--paths', f'{src}/launcher/backend', '--paths', f'{HERE}/host', '--hidden-import', 'gamedata',
                 '--exclude-module', 'PySide6', '--exclude-module', 'shiboken6']
    else:
        main = f'{HERE}/host/main.py'
        args += ['--paths', f'{HERE}/host']
        for m in ('PySide6.QtTest', 'gamedata', 'stage', 'rhi_widget', 'wire'):
            args += ['--hidden-import', m]
    if sys.platform == 'win32':
        args += ['--icon', f'{HERE}/../src-tauri/icons/icon.ico']
    for m in modules(src):
        args += ['--hidden-import', m]
    for m in ('tkinter', 'unittest', 'pydoc', 'test', 'numpy', 'PySide6.QtQml', 'PySide6.QtQuick'):
        args += ['--exclude-module', m]
    run(*args, main)
    app = f'{work}/dist/editor'
    # The player's graphics driver is newer than the system this is built on and loads into the same program: it must find its own
    # libraries, not older ones from here.
    for name in SYSTEMS if sys.platform.startswith('linux') else ():
        for f in glob.glob(f'{app}/lib/{name}.so*'):
            os.remove(f)
    return app


def licences(into, qt):
    """The licence texts of what PyInstaller packed, from the installed packages."""
    from importlib import metadata
    os.makedirs(into)
    for dist in (('PySide6-Essentials', 'shiboken6') if qt else ()) + ('pillow', 'pyinstaller'):
        d, found = metadata.distribution(dist), 0
        for f in d.files or ():
            if re.search(r'(^|/)(LICENSE|LICENCE|COPYING)[^/]*$', str(f), re.I) and os.path.isfile(f.locate()):
                shutil.copy(f.locate(), f'{into}/{dist}-{found}-{os.path.basename(str(f))}')
                found += 1
        write(f'{into}/{dist}.txt', f'{dist} {d.version}\n{d.metadata.get("License") or d.metadata.get("License-Expression") or ""}\n')
    for p in (os.path.join(sys.base_prefix, 'LICENSE.txt'), os.path.join(os.path.dirname(os.__file__), 'LICENSE.txt')):
        if os.path.isfile(p):
            shutil.copy(p, f'{into}/Python-LICENSE.txt')
            break
    for name in ('LGPL-3.0', 'GPL-3.0') if qt else ():
        text = next(f for f in (f'{HERE}/../licenses/LICENSE.AppImage-libraries.{name}.txt', f'{HERE}/../../LICENSE') if os.path.isfile(f))
        shutil.copy(text, f'{into}/Qt-{name}.txt')
    write(f'{into}/SOURCES.txt', 'Pokopia Editor and its host: Pokopia-Editor-source-<release>.tar.gz on the launcher\'s release page.\n' + (
          'Qt and PySide6 (LGPL-3.0), unchanged: https://download.qt.io/official_releases/QtForPython/\n'
          'The Qt libraries are the separate files in lib/PySide6 and can be replaced by other builds of the same version.\n' if qt else ''))


def without_game_content(folder, names):
    here = os.path.basename(folder)
    return [n for n in names if n in ('.git', 'docs', '__pycache__') or (here == 'data' and (n == 'icons' or n in NAMES))
            or (here == 'lang' and n == 'names')]


def pack(path, folder, name):
    def owner(t):
        t.uid = t.gid = 0
        t.uname = t.gname = ''
        return t
    with tarfile.open(path, 'w:gz', compresslevel=9) as t:
        t.add(folder, name, filter=owner)
    print(f'{path}: {os.path.getsize(path) / 1e6:.1f} MB')


def main():
    p = argparse.ArgumentParser()
    p.add_argument('out')
    p.add_argument('--source')
    a = p.parse_args()
    tag, commit = open(f'{HERE}/PIN').read().split()
    os.makedirs(a.out, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as work:
        src = source(a.source and os.path.abspath(a.source), tag, commit, f'{work}/src')
        app = program(src, work)
        resources(src, f'{app}/lib')
        licences(f'{app}/licenses', not has_pages(src))
        run(f'{app}/editor', '--check', timeout=120)
        pages = has_pages(src)
        pack(f'{a.out}/editor.tar.gz', app, 'editor')
        s = f'{work}/source'
        shutil.copytree(src, f'{s}/Pokopia-Editor', ignore=without_game_content)
        shutil.copytree(HERE, f'{s}/launcher-editor', ignore=shutil.ignore_patterns('__pycache__'))
        pack(f'{a.out}/source.tar.gz', s, f'save-editor-source-{tag}')
    with open(f'{a.out}/editor.tar.gz', 'rb') as f:
        build = hashlib.file_digest(f, 'sha256').hexdigest()[:12]     # the launcher unpacks another build into another folder
    write(f'{a.out}/editor.json', json.dumps({'tag': tag, 'build': build, **({'ui': PAGES} if pages else {})}) + '\n')


if __name__ == '__main__':
    main()
