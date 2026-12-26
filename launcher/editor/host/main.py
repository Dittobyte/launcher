# SPDX-License-Identifier: GPL-3.0-or-later
"""Pokopia Editor (github.com/cycalo/Pokopia-Editor, GPL-3.0) inside the launcher's Save Editor page.

Its own interface runs here without a window (Qt's "offscreen" platform). stage.py sends what it draws to the launcher and gives it
the page's mouse and keyboard. Nothing of the editor is changed: this file only tells it where its settings and the game files are.
Its data is in the program's own folder (build.py); the game's names and pictures are added there the first time.

    editor --save DIR --state DIR --romfs DIR [--language CODE] [--scale N]
    editor --check          every part of it loads here (build.py): the window without a save, a picture of it, and 3D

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


def try_3d():
    """Only starts OpenGL, for rhi_widget.Graphics.works."""
    from PySide6.QtGui import QGuiApplication, QRhi, QRhiGles2InitParams
    os.environ['QT_QPA_PLATFORM'] = 'offscreen'
    app = QGuiApplication(sys.argv[:1])
    p = QRhiGles2InitParams()
    surface = p.fallbackSurface = QRhiGles2InitParams.newFallbackSurface()
    ok = QRhi.create(QRhi.Implementation.OpenGLES2, p) is not None
    os._exit(0 if app and surface and ok else 1)


def main():
    if sys.argv[1:] == ['--3d']:
        try_3d()
    p = argparse.ArgumentParser()
    for name in ('save', 'state', 'romfs'):
        p.add_argument('--' + name, default='')
    p.add_argument('--language', default='')
    p.add_argument('--scale', type=float, default=1.0)
    p.add_argument('--data-only', action='store_true', help='make the game data and stop')
    p.add_argument('--check', action='store_true')
    a = p.parse_args()
    if a.check:
        import tempfile
        a.state = tempfile.mkdtemp(prefix='save-editor-check-')
    elif not (a.save and a.state and a.romfs):
        p.error('--save, --state and --romfs are needed')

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
    a.save, a.state, a.romfs = (p and os.path.abspath(p) for p in (a.save, a.state, a.romfs))
    os.makedirs(a.state, exist_ok=True)
    import gamedata
    if not a.check:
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
    win = ga.App(a.save or None)
    if a.check:
        return check(win, rhi_widget)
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


def check(win, rhi_widget):
    from PySide6.QtGui import QColor, QRhiDepthStencilClearValue
    from PySide6.QtWidgets import QApplication
    import gui.view3d       # noqa: F401  the part that needs 3D

    class Green(rhi_widget.QRhiWidget):
        def render(self, cb, *a):
            cb.beginPass(self.renderTarget(), QColor(0, 255, 0), QRhiDepthStencilClearValue(1, 0))
            cb.endPass()
    win.show()
    for _ in range(20):
        QApplication.processEvents()
    im = win.grab().toImage()
    colours = {im.pixel(x, y) for x in range(0, im.width(), 7) for y in range(0, im.height(), 7)}
    ok = len(colours) > 20
    print(f'{im.width()}x{im.height()}, {len(colours)} colours')
    green = Green()
    green.resize(64, 64)
    if rhi_widget.graphics().rhi:       # says which 3D it found; without one the map stays 2D
        drawn = green.grabFramebuffer()
        if drawn.isNull() or drawn.pixelColor(32, 32).name() != '#00ff00':
            print('3D draws nothing')
            ok = False
    elif not sys.platform.startswith('linux') or os.environ.get('DISPLAY'):
        print('no 3D here, where there should be')
        ok = False
    sys.stderr.flush()
    os._exit(0 if ok else 1)


if __name__ == '__main__':
    sys.exit(main())
