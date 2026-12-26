# SPDX-License-Identifier: GPL-3.0-or-later
"""3D without a window. Qt's QRhiWidget refuses to draw on the offscreen platform, so the editor gets this class in its place
(`install`): the same functions for what is derived from it, drawn into a texture that is read back and painted like a picture."""
import ctypes
import os
import subprocess
import sys

import shiboken6
from PySide6 import QtGui, QtWidgets
from PySide6.QtCore import QRect, QSize
from PySide6.QtGui import QImage, QPainter, QRhi, QRhiCommandBuffer, QRhiRenderBuffer, QRhiTexture

_graphics = None
snapshot = False        # stage.py takes a picture of the window: the last frame is painted again, no new one is drawn


class Graphics:
    """The one graphics device of the program."""

    def __init__(self):
        self.rhi, self.keep = None, None
        if sys.platform.startswith('linux') and not self.works():
            self.begin_frame = None
            print('3D: not available (the graphics driver failed)')
            return
        for impl, params, flags in self.choices():
            try:
                self.rhi = QRhi.create(impl, params, flags) if flags is not None else QRhi.create(impl, params)
            except Exception as e:
                print('3D:', e)
            if self.rhi:
                break
        self.begin_frame = self.find() if self.rhi else None
        if not self.begin_frame:
            self.rhi = None
        print('3D:', self.rhi.backendName() if self.rhi else 'not available')

    @staticmethod
    def works():
        """Qt ends the whole program when the driver cannot start (GLX), so another process of this one tries it first (main.py --3d)."""
        me = [sys.executable] if getattr(sys, 'frozen', False) else [sys.executable, os.path.join(os.path.dirname(__file__), 'main.py')]
        try:
            return subprocess.run([*me, '--3d'], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, timeout=30).returncode == 0
        except (OSError, subprocess.TimeoutExpired) as e:
            print('3D:', e)
            return False

    def choices(self):
        I = QRhi.Implementation
        if sys.platform == 'win32':
            yield I.D3D11, QtGui.QRhiD3D11InitParams(), None
            yield I.D3D11, QtGui.QRhiD3D11InitParams(), QRhi.Flag.PreferSoftwareRenderer
        elif sys.platform == 'darwin':
            yield I.Metal, QtGui.QRhiMetalInitParams(), None
        else:
            p = QtGui.QRhiGles2InitParams()
            self.keep = p.fallbackSurface = QtGui.QRhiGles2InitParams.newFallbackSurface()
            yield I.OpenGLES2, p, None

    @staticmethod
    def find():
        """QRhi::beginOffscreenFrame. PySide has it too, but keeps the command buffer it returns to itself."""
        if sys.platform == 'win32':
            lib = ctypes.CDLL('Qt6Gui.dll')     # loaded already
            name = '?beginOffscreenFrame@QRhi@@QEAA?AW4FrameOpResult@1@PEAPEAVQRhiCommandBuffer@@V?$QFlags@W4BeginFrameFlag@QRhi@@@@@Z'
        else:
            lib = ctypes.CDLL(QtGui.__file__)   # finds what the module itself is linked with
            name = '_ZN4QRhi19beginOffscreenFrameEPP17QRhiCommandBuffer6QFlagsINS_14BeginFrameFlagEE'
        try:
            f = getattr(lib, name)
        except AttributeError as e:
            print('3D:', e)
            return None
        f.argtypes, f.restype = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p), ctypes.c_int], ctypes.c_int
        return f

    def begin(self):
        """The command buffer of a new frame, or None."""
        cb = ctypes.c_void_p()
        if self.begin_frame(shiboken6.getCppPointer(self.rhi)[0], ctypes.byref(cb), 0) != 0 or not cb.value:
            return None
        return shiboken6.wrapInstance(cb.value, QRhiCommandBuffer)


def graphics():
    global _graphics
    if _graphics is None:
        _graphics = Graphics()
    return _graphics


class QRhiWidget(QtWidgets.QWidget):
    """What the editor uses of Qt's class of this name. Own names start with off_: the derived class has many of its own."""
    Api = QtWidgets.QRhiWidget.Api

    def __init__(self, parent=None):
        super().__init__(parent)
        self.off_samples, self.off_target, self.off_parts, self.off_frame, self.off_told = 1, None, (), None, False

    # -- for the derived class
    def initialize(self, cb):
        pass

    def render(self, cb, *a):
        pass

    def releaseResources(self):
        pass

    def rhi(self):
        return graphics().rhi

    def renderTarget(self):
        return self.off_target

    def sampleCount(self):
        return self.off_samples

    def setSampleCount(self, n):
        rhi = graphics().rhi
        self.off_samples = max([c for c in rhi.supportedSampleCounts() if c <= n] or [1]) if rhi else 1

    # -- drawing
    def off_prepare(self, size):
        """The textures of a frame of this size. True: they are new."""
        if self.off_target and self.off_parts[0].pixelSize() == size:
            return False
        rhi, T = self.rhi(), QRhiTexture
        picture = rhi.newTexture(T.Format.RGBA8, size, 1, T.Flag.RenderTarget | T.Flag.UsedAsTransferSource)
        depth = rhi.newRenderBuffer(QRhiRenderBuffer.Type.DepthStencil, size, self.off_samples)
        parts = [picture, depth]
        if self.off_samples > 1:
            smooth = rhi.newRenderBuffer(QRhiRenderBuffer.Type.Color, size, self.off_samples)
            parts.append(smooth)
            color = QtGui.QRhiColorAttachment(smooth)
            color.setResolveTexture(picture)
        else:
            color = QtGui.QRhiColorAttachment(picture)
        for p in parts:
            if not p.create():
                raise RuntimeError('no memory for the 3D picture')
        desc = QtGui.QRhiTextureRenderTargetDescription(color)
        desc.setDepthStencilBuffer(depth)
        target = rhi.newTextureRenderTarget(desc)
        passes = target.newCompatibleRenderPassDescriptor()
        target.setRenderPassDescriptor(passes)
        if not target.create():
            raise RuntimeError('the 3D picture could not be made')
        self.off_target, self.off_parts = target, (*parts, passes, desc)
        return True

    def grabFramebuffer(self):
        g = graphics()
        r = self.devicePixelRatioF()
        size = QSize(round(self.width() * r), round(self.height() * r))
        if g.rhi is None:
            if not self.off_told:      # the derived class shows that there is no 3D
                self.off_told = True
                self.initialize(None)
            return QImage()
        if size.isEmpty():
            return QImage()
        new = self.off_prepare(size)
        cb = g.begin()
        if cb is None:
            return QImage()
        result = QtGui.QRhiReadbackResult()
        try:
            if new:
                self.initialize(cb)
            self.render(cb)
            batch = g.rhi.nextResourceUpdateBatch()
            batch.readBackTexture(QtGui.QRhiReadbackDescription(self.off_parts[0]), result)
            cb.resourceUpdate(batch)
        finally:
            g.rhi.endOffscreenFrame()
        data = bytes(result.data.data())
        if len(data) < size.width() * size.height() * 4:
            return QImage()
        im = QImage(data, size.width(), size.height(), size.width() * 4, QImage.Format_RGBA8888_Premultiplied)
        im = im.flipped() if g.rhi.isYUpInFramebuffer() else im.copy()
        im.setDevicePixelRatio(r)
        return im

    def paintEvent(self, e):
        if not (snapshot and self.off_frame):
            im = self.grabFramebuffer()
            self.off_frame = None if im.isNull() else im
        if self.off_frame:
            QPainter(self).drawImage(QRect(0, 0, self.width(), self.height()), self.off_frame)


def install():
    QtWidgets.QRhiWidget = QRhiWidget
