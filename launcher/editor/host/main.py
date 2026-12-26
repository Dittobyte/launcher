# SPDX-License-Identifier: GPL-3.0-or-later
"""Pokopia Editor (github.com/cycalo/Pokopia-Editor, GPL-3.0) inside the launcher's Save Editor page.

Its own interface runs here without a window (Qt's "offscreen" platform). stage.py sends what it draws to the launcher and gives it
the page's mouse and keyboard. Nothing of the editor is changed: this file only tells it where its settings and the game files are.
Its data is in the program's own folder (build.py); the game's names and pictures are added there the first time.

    editor --save DIR --state DIR --romfs DIR [--language CODE] [--scale N]

  state   settings and 3D models, kept over editor versions

stdout: messages to the launcher (wire.py). stdin: one JSON message per line; its end closes the editor.
"""
import argparse
import json
import os
import sys
import traceback


def settings_for(state, romfs, language, version):
    """The editor's settings file, with what the launcher decides filled in. Everything else is the player's."""
    path = os.path.join(state, 'settings.json')
    try:
        with open(path, encoding='utf-8') as f:
            s = json.load(f)
        if not isinstance(s, dict):
            raise ValueError
    except (OSError, ValueError):
        s = {'sidebar_compact': True, 'whats_new_seen': version}
    s['check_updates'] = False      # it comes with the launcher
    s['romfs'] = romfs
    if language and s.get('launcher_language') != language:   # until the player picks another one in the editor
        s['launcher_language'] = s['language'] = language
    s.pop('qt_geometry', None)
    with open(path, 'w', encoding='utf-8') as f:
        json.dump(s, f, indent=1)
    return path


def import_editor(state):
    """The editor's window class. Imported as if from source: the packaged one makes a settings folder of its own."""
    os.environ['POKOPIA_MODELS'] = os.path.join(state, 'models')
    frozen = sys.__dict__.pop('frozen', None)
    try:
        import gui.app as ga
    finally:
        if frozen is not None:
            sys.frozen = frozen
    return ga


def main():
    p = argparse.ArgumentParser()
    for name in ('save', 'state', 'romfs'):
        p.add_argument('--' + name, required=True)
    p.add_argument('--language', default='')
    p.add_argument('--scale', type=float, default=1.0)
    p.add_argument('--data-only', action='store_true', help='make the game data and stop')
    a = p.parse_args()

    from wire import Wire
    wire = Wire()
    try:
        return run(a, wire)
    except Exception as e:
        traceback.print_exc()
        wire.message(t='failed', text=str(e) or type(e).__name__)
        return 1


def run(a, wire):
    resources = sys._MEIPASS
    a.save, a.state, a.romfs = map(os.path.abspath, (a.save, a.state, a.romfs))
    os.makedirs(a.state, exist_ok=True)
    import gamedata
    gamedata.ensure(resources, a.romfs, lambda done, total: wire.message(t='prepare', done=done, total=total))
    if a.data_only:
        return 0
    wire.message(t='starting')

    # one screen, larger than the page ever is: Qt keeps dialogs and menus on it, stage.py inside the page
    screen = os.path.join(a.state, 'screen.json')
    with open(screen, 'w', encoding='utf-8') as f:
        json.dump({'synchronousWindowSystemEvents': True, 'windowFrameMargins': False,
                   'screens': [{'name': 'page', 'x': 0, 'y': 0, 'width': 8192, 'height': 8192, 'logicalDpi': 96, 'logicalBaseDpi': 96, 'dpr': 1}]}, f)
    os.chdir(a.state)       # the platform's options are split at ":", so no drive letter in the name
    os.environ['QT_QPA_PLATFORM'] = 'offscreen:configfile=screen.json'
    if a.scale > 0 and abs(a.scale - 1) > 0.01:
        os.environ['QT_SCALE_FACTOR'] = f'{min(4, max(0.5, a.scale)):.3f}'
    if sys.platform == 'win32':     # the offscreen platform knows no system fonts by itself
        os.environ.setdefault('QT_QPA_FONTDIR', os.path.join(os.environ.get('WINDIR', r'C:\Windows'), 'Fonts'))

    from PySide6.QtCore import Qt
    from PySide6.QtWidgets import QApplication
    QApplication.setHighDpiScaleFactorRoundingPolicy(Qt.HighDpiScaleFactorRoundingPolicy.PassThrough)
    qa = QApplication(sys.argv[:1])
    qa.setApplicationName('Pokopia Editor')

    from version import VERSION_STR
    settings = settings_for(a.state, a.romfs, a.language, VERSION_STR)
    import gui.theme as theme
    if sys.platform == 'win32':     # the variable Segoe fonts are not found by name there
        theme.UI_FONT = theme.DISPLAY_FONT = 'Segoe UI'
    import rhi_widget
    rhi_widget.install()
    ga = import_editor(a.state)
    ga.SETTINGS = settings
    import gui.pages.bag as bag
    bag.HERE = os.path.join(os.path.expanduser('~'), 'Documents')    # presets: not in the program's folder, which an update replaces

    from stage import Stage
    win = ga.App(a.save)
    if not win.save:
        raise RuntimeError('The editor could not read this save.')
    stage = Stage(qa, win, wire)
    code = stage.exec()
    # in this order while the application still exists, as the editor's own main() does
    import gc
    import shiboken6
    win.shutdown()
    shiboken6.delete(win)
    del win, stage
    gc.collect()
    return code


if __name__ == '__main__':
    sys.exit(main())
