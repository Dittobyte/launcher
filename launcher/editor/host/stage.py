# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows a Qt window that is on no screen in the launcher's page: sends the parts of its picture that changed, and gives it the
page's mouse, wheel, keyboard and clipboard. Dialogs, menus and tooltips are windows of their own to Qt; they are drawn into the
same picture, in front of the main window.

Messages from the page (one JSON object per line):
  { t: 'size', w, h, dpr }                 the page's area in CSS pixels and the pixels per CSS pixel
  { t: 'ack' }                             the last picture is on the page: the next one may come
  { t: 'mouse', k: move|down|up|dbl, x, y, b, mod }    x and y: 0..1 of the area; b: 0 left, 1 middle, 2 right
  { t: 'wheel', x, y, dx, dy, mod }        in CSS pixels, down and right positive
  { t: 'key', k: down|up, key, text, mod } key: KeyboardEvent.key
  { t: 'text', text }                      text from an input method
  { t: 'paste', text }                     the page's clipboard, pasted
  { t: 'leave' }                           the pointer left the area
  { t: 'refresh' }                         send the whole picture again
  { t: 'close', force }                    close; without force the editor asks when there are unsaved edits
"""
import collections
import json
import os
import sys
import threading
import time

from PySide6.QtCore import QBuffer, QEvent, QObject, QPoint, QPointF, Qt, QTimer, QUrl, Signal, Slot
from PySide6.QtGui import QCursor, QDesktopServices, QImage, QKeyEvent, QMouseEvent, QPainter, QWheelEvent
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication

import rhi_widget

TICK = 16                # ms between two looks at what changed
BLOCKED = 0.06           # s: a message that takes longer waits for the player
BAND = 48                # rows compared at once
PNG_BELOW = 160_000      # pixels: smaller parts are sent without loss
BUTTONS = {0: Qt.LeftButton, 1: Qt.MiddleButton, 2: Qt.RightButton}
MODS = {'c': Qt.ControlModifier, 's': Qt.ShiftModifier, 'a': Qt.AltModifier, 'm': Qt.MetaModifier}
KEYS = {'Enter': Qt.Key_Return, 'Escape': Qt.Key_Escape, 'Tab': Qt.Key_Tab, 'Backspace': Qt.Key_Backspace, 'Delete': Qt.Key_Delete,
        'Insert': Qt.Key_Insert, 'Home': Qt.Key_Home, 'End': Qt.Key_End, 'PageUp': Qt.Key_PageUp, 'PageDown': Qt.Key_PageDown,
        'ArrowLeft': Qt.Key_Left, 'ArrowRight': Qt.Key_Right, 'ArrowUp': Qt.Key_Up, 'ArrowDown': Qt.Key_Down,
        'Shift': Qt.Key_Shift, 'Control': Qt.Key_Control, 'Alt': Qt.Key_Alt, 'ContextMenu': Qt.Key_Menu,
        **{f'F{i}': getattr(Qt, f'Key_F{i}') for i in range(1, 13)}}
CURSORS = {Qt.PointingHandCursor: 'pointer', Qt.IBeamCursor: 'text', Qt.CrossCursor: 'crosshair', Qt.WaitCursor: 'wait',
           Qt.BusyCursor: 'progress', Qt.SizeHorCursor: 'ew-resize', Qt.SizeVerCursor: 'ns-resize', Qt.SizeAllCursor: 'move',
           Qt.SizeFDiagCursor: 'nwse-resize', Qt.SizeBDiagCursor: 'nesw-resize', Qt.OpenHandCursor: 'grab',
           Qt.ClosedHandCursor: 'grabbing', Qt.ForbiddenCursor: 'not-allowed', Qt.SplitHCursor: 'col-resize',
           Qt.SplitVCursor: 'row-resize', Qt.BlankCursor: 'none', Qt.WhatsThisCursor: 'help',
           Qt.DragCopyCursor: 'copy', Qt.DragMoveCursor: 'grabbing', Qt.DragLinkCursor: 'alias'}
CHANGES = {QEvent.UpdateRequest, QEvent.Show, QEvent.Hide, QEvent.Move, QEvent.Resize, QEvent.Expose}


class Links(QObject):
    """Links and folders open with the system's own program; the offscreen platform cannot open anything."""

    @Slot(QUrl)
    def open(self, url):
        from gui.widgets import clean_env
        import subprocess
        target = url.toLocalFile() if url.isLocalFile() else url.toString()
        try:
            if sys.platform == 'win32':
                os.startfile(target)
            else:
                subprocess.Popen(['open' if sys.platform == 'darwin' else 'xdg-open', target], env=clean_env(), start_new_session=True,
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as e:
            print('not opened:', e)


class Stage(QObject):
    line = Signal(str)

    def __init__(self, app, win, wire):
        super().__init__()
        self.app, self.win, self.wire = app, win, wire
        self.tops = []              # visible top-level widgets, the main window first
        self.watched = set()
        self.dirty = True
        self.waiting = False        # a picture is on its way to the page
        self.last = None            # the picture the page has
        self.area = None            # (width, height, pixel ratio) of the page's area
        self.grabbed = None         # the window a mouse button went down in
        self.cursor = self.edited = None
        self.pasting = False
        self.lines = collections.deque()    # messages from the page that wait
        self.since = None           # when the one being handled began
        self.links = Links()
        for scheme in ('http', 'https', 'file'):
            QDesktopServices.setUrlHandler(scheme, self.links, 'open')
        app.clipboard().dataChanged.connect(self.copied)
        app.setQuitOnLastWindowClosed(False)
        win.setMinimumSize(0, 0)
        win.move(0, 0)
        win.show()
        win.activateWindow()
        self.line.connect(self.on_line, Qt.QueuedConnection)
        self.timer = QTimer(self, interval=TICK, timeout=self.tick)

    def exec(self):
        threading.Thread(target=self.read, daemon=True).start()
        self.timer.start()
        self.wire.message(t='ready')
        code = self.app.exec()
        self.timer.stop()
        for scheme in ('http', 'https', 'file'):
            QDesktopServices.unsetUrlHandler(scheme)
        self.wire.message(t='closed')
        return code

    def read(self):
        # os.read, not sys.stdin: a thread waiting inside that one stops Python from ending
        rest = b''
        while data := os.read(0, 65536):
            *lines, rest = (rest + data).split(b'\n')
            for line in lines:
                self.line.emit(line.decode('utf-8', 'replace'))
        self.line.emit('{"t":"close","force":true}')

    # ---------------------------------------------------------------- from the page
    def on_line(self, line):
        self.lines.append(line)
        self.work()

    def work(self):
        """One message after the other. QTest lets Qt handle what waits in the middle of a key or a click, so the next message comes in
        before this one is done: it stays in line. Only when a message opened a dialog, or a drag began, does it not end for long; the
        messages after it are for that dialog and go on."""
        while self.lines and (self.since is None or time.monotonic() - self.since > BLOCKED):
            mine = self.since = time.monotonic()
            try:
                m = json.loads(self.lines.popleft())
                getattr(self, 'on_' + m['t'])(m)
            except (ValueError, KeyError, TypeError, AttributeError) as e:
                print('message not handled:', repr(e))
            if self.since == mine:
                self.since = None

    def on_size(self, m):
        w, h, dpr = max(1, m['w']), max(1, m['h']), min(4.0, max(0.5, m['dpr']))
        self.area = (w, h, dpr)
        self.fit()

    def fit(self):
        """The editor needs more room than a small launcher window has: it is drawn smaller then, never cut off."""
        if not self.area:
            return
        w, h, _ = self.area
        need = self.win.minimumSizeHint()
        scale = min(1.0, w / max(1, need.width()), h / max(1, need.height()))
        self.win.resize(max(need.width(), round(w / scale)), max(need.height(), round(h / scale)))
        self.dirty = True

    def on_ack(self, m):
        self.waiting = False

    def on_refresh(self, m):
        self.last, self.waiting, self.dirty = None, False, True
        self.cursor = self.edited = None

    def point(self, m):
        return QPoint(round(m['x'] * self.win.width()), round(m['y'] * self.win.height()))

    def mods(self, m):
        out = Qt.NoModifier
        for c in m.get('mod', ''):
            out |= MODS.get(c, Qt.NoModifier)
        return out

    def window_at(self, g):
        for w in reversed(self.tops):
            if w.isVisible() and w.geometry().contains(g) and not w.testAttribute(Qt.WA_TransparentForMouseEvents) \
                    and w.windowType() != Qt.ToolTip and w.windowHandle():
                return w
        return self.win

    def on_mouse(self, m):
        g = self.point(m)
        top = self.grabbed if self.grabbed in self.tops else self.window_at(g)
        window, at = top.windowHandle(), top.mapFromGlobal(g)
        button, mods, kind = BUTTONS.get(m.get('b', 0), Qt.LeftButton), self.mods(m), m['k']
        QCursor.setPos(g)
        if kind == 'move':
            QTest.mouseMove(window, at)
        elif kind == 'up':
            self.grabbed = None
            QTest.mouseRelease(window, button, mods, at)
        else:
            self.grabbed = top
            if kind == 'dbl':
                self.app.sendEvent(window, QMouseEvent(QEvent.MouseButtonDblClick, QPointF(at), QPointF(g), button, button, mods))
            else:
                QTest.mousePress(window, button, mods, at)

    def on_leave(self, m):
        if self.grabbed is None:
            QTest.mouseMove(self.win.windowHandle(), QPoint(-10, -10))

    def on_wheel(self, m):
        g = self.point(m)
        turn = QPoint(round(-m['dx'] * 1.2), round(-m['dy'] * 1.2))       # 100 CSS pixels are one step of a wheel: 120
        if turn.isNull():
            return
        top = self.window_at(g)
        e = QWheelEvent(QPointF(top.mapFromGlobal(g)), QPointF(g), QPoint(), turn, QApplication.mouseButtons(), self.mods(m),
                        Qt.NoScrollPhase, False)
        self.app.sendEvent(top.windowHandle(), e)

    def on_key(self, m):
        window = self.app.focusWindow() or self.win.windowHandle()
        action = QTest.KeyAction.Press if m['k'] == 'down' else QTest.KeyAction.Release
        key, mods = m['key'], self.mods(m)
        if key in KEYS:
            QTest.keyEvent(action, window, KEYS[key], mods)
        elif len(key) == 1 and ' ' <= key <= '~':
            QTest.keyEvent(action, window, ord(key), mods)
        elif len(key) == 1 and m['k'] == 'down':
            self.type(key)

    def type(self, text):
        window = self.app.focusWindow() or self.win.windowHandle()
        for kind in (QEvent.KeyPress, QEvent.KeyRelease):
            self.app.sendEvent(window, QKeyEvent(kind, 0, Qt.NoModifier, text))

    def on_text(self, m):
        self.type(str(m['text']))

    def on_paste(self, m):
        if m['text']:       # nothing on it: what the editor itself copied stays
            self.pasting = True
            self.app.clipboard().setText(str(m['text']))
            self.pasting = False
        window = self.app.focusWindow() or self.win.windowHandle()
        for action in (QTest.KeyAction.Press, QTest.KeyAction.Release):
            QTest.keyEvent(action, window, Qt.Key_V, Qt.ControlModifier)

    def on_close(self, m):
        if m.get('force') or self.win.close():
            self.app.quit()

    # ---------------------------------------------------------------- to the page
    def copied(self):
        if not self.pasting and (text := self.app.clipboard().text()):
            self.wire.message(t='clip', text=text)

    def eventFilter(self, obj, e):
        if e.type() in CHANGES:
            self.dirty = True
        return False

    def watch(self, obj):
        if obj is not None and id(obj) not in self.watched:
            self.watched.add(id(obj))
            obj.installEventFilter(self)
            obj.destroyed.connect(lambda _=None, i=id(obj): self.watched.discard(i))

    def look(self):
        """The windows that are open now, in the order they came."""
        now = [w for w in self.app.topLevelWidgets() if w.isVisible()]
        old = [w for w in self.tops if w in now]
        new = [w for w in now if w not in old and w is not self.win]
        room = self.win.geometry()
        for w in new:
            self.watch(w)
            self.watch(w.windowHandle())
            f = w.geometry()
            w.move(max(room.x(), min(f.x(), room.right() - f.width())), max(room.y(), min(f.y(), room.bottom() - f.height())))
        tops = ([self.win] if self.win in now else []) + [w for w in old if w is not self.win] + new
        if tops != self.tops:
            self.tops, self.dirty = tops, True
            self.watch(self.win)
            self.watch(self.win.windowHandle())

    def tick(self):
        self.work()
        self.look()
        if not self.win.isVisible():
            self.app.quit()
            return
        self.tell()
        if self.dirty and not self.waiting and self.area:
            self.dirty = False
            self.send()

    def tell(self):
        edited = bool(self.win.save and self.win.save.edited)
        if edited != self.edited:
            self.edited = edited
            self.wire.message(t='edited', edited=edited)
        c = self.app.overrideCursor()
        under = self.app.widgetAt(QCursor.pos())
        shape = (c or (under or self.win).cursor()).shape()
        if shape != self.cursor:
            self.cursor = shape
            self.wire.message(t='cursor', css=CURSORS.get(shape, 'default'))

    def paint(self):
        w, h, dpr = self.area
        im = QImage(max(1, round(w * dpr)), max(1, round(h * dpr)), QImage.Format_RGB32)
        im.fill(Qt.black)
        p = QPainter(im)
        p.setRenderHints(QPainter.SmoothPixmapTransform)
        p.scale(im.width() / self.win.width(), im.height() / self.win.height())
        for top in self.tops:
            at = top.mapToGlobal(QPoint(0, 0)) - self.win.mapToGlobal(QPoint(0, 0))
            rhi_widget.snapshot = True
            picture = top.grab()
            rhi_widget.snapshot = False
            p.drawPixmap(at, picture)    # not render(p): it draws the map over what lies in front of it
        p.end()
        return im

    def send(self):
        im = self.paint()
        w, h, step = im.width(), im.height(), im.bytesPerLine()
        parts = [(0, h)]
        if self.last is not None and self.last.size() == im.size():
            a, b = im.constBits(), self.last.constBits()
            parts = []
            for y in range(0, h, BAND):
                end = min(h, y + BAND)
                if a[y * step:end * step] != b[y * step:end * step]:
                    if parts and parts[-1][1] == y:
                        parts[-1] = (parts[-1][0], end)
                    else:
                        parts.append((y, end))
        self.last = im
        if not parts:
            return
        self.waiting = True
        for y, end in parts:
            part = im if end - y == h else im.copy(0, y, w, end - y)
            buf = QBuffer()
            buf.open(QBuffer.WriteOnly)
            if w * (end - y) <= PNG_BELOW:
                part.save(buf, 'PNG', 80)
            else:
                part.save(buf, 'JPG', 93)
            self.wire.picture(0, y, w, end - y, w, h, bytes(buf.data()))
        self.wire.message(t='shown')
